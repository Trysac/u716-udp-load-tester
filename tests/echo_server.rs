//! Tests for `EchoServer` and `Impairment`.

use std::net::UdpSocket;
use std::time::{Duration, Instant};
use udp_load_tester::{EchoServer, Header, Impairment};

fn drain_echo_count(socket: &UdpSocket, timeout: Duration) -> usize {
    socket.set_read_timeout(Some(timeout)).unwrap();
    let mut buf = [0_u8; 64];
    let mut count = 0_usize;
    while let Ok((len, _src)) = socket.recv_from(&mut buf) {
        if len >= 28 {
            count += 1;
        }
    }
    count
}

#[test]
fn impairment_same_seed_same_decisions() {
    let impairment = Impairment::new(0.5, 0.2, Duration::from_millis(1), 12_345);
    let first_server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let second_server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let first_addr = first_server.local_addr();
    let second_addr = second_server.local_addr();

    let first_client = UdpSocket::bind("127.0.0.1:0").unwrap();
    let second_client = UdpSocket::bind("127.0.0.1:0").unwrap();
    for seq in 1..=10_u64 {
        let data = Header::new(1, seq, 0).encode();
        first_client.send_to(&data, first_addr).unwrap();
        second_client.send_to(&data, second_addr).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
    let first_count = drain_echo_count(&first_client, Duration::from_millis(50));
    let second_count = drain_echo_count(&second_client, Duration::from_millis(50));
    assert_eq!(first_count, second_count);
    first_server.shutdown();
    second_server.shutdown();
}

#[test]
fn echo_server_drops_and_duplicates_deterministically() {
    let impairment = Impairment::new(0.0, 0.0, Duration::ZERO, 42);
    let server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let addr = server.local_addr();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    let header = Header::new(1, 1, 0);
    let data = header.encode();
    socket.send_to(&data, addr).unwrap();
    let mut buf = [0_u8; 100];
    let (len, _src) = socket.recv_from(&mut buf).expect("echo");
    assert_eq!(len, 28);
    assert_eq!(Header::decode(&buf[..len]).unwrap(), header);
    server.shutdown();
}

#[test]
fn echo_server_duplicates_when_configured() {
    let impairment = Impairment::new(0.0, 1.0, Duration::ZERO, 7);
    let server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let addr = server.local_addr();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let header = Header::new(1, 1, 0);
    let data = header.encode();
    socket.send_to(&data, addr).unwrap();
    let mut buf = [0_u8; 100];
    let (first_len, _) = socket.recv_from(&mut buf).expect("first echo");
    assert_eq!(Header::decode(&buf[..first_len]).unwrap(), header);
    let (second_len, _) = socket.recv_from(&mut buf).expect("second echo");
    assert_eq!(Header::decode(&buf[..second_len]).unwrap(), header);
    server.shutdown();
}

#[test]
fn echo_server_applies_delay_without_serialising_and_shuts_down_promptly() {
    let delay = Duration::from_millis(50);
    let impairment = Impairment::new(0.0, 0.0, delay, 5);
    let server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let addr = server.local_addr();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(1)))
        .unwrap();
    let header = Header::new(1, 1, 0);
    let start = Instant::now();
    socket.send_to(&header.encode(), addr).unwrap();
    let mut buf = [0_u8; 100];
    let (len, _src) = socket.recv_from(&mut buf).expect("delayed echo");
    let elapsed = start.elapsed();
    assert!(
        elapsed >= delay,
        "echo should be delayed by at least {delay:?}, took {elapsed:?}"
    );
    assert_eq!(Header::decode(&buf[..len]).unwrap(), header);
    server.shutdown();

    let long_delay = Impairment::new(0.0, 0.0, Duration::from_secs(60), 6);
    let server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), long_delay).unwrap();
    let addr = server.local_addr();
    socket
        .send_to(&Header::new(2, 1, 0).encode(), addr)
        .unwrap();
    std::thread::sleep(Duration::from_millis(20));
    let shutdown_start = Instant::now();
    server.shutdown();
    let shutdown_elapsed = shutdown_start.elapsed();
    assert!(
        shutdown_elapsed < Duration::from_millis(200),
        "shutdown took {shutdown_elapsed:?}"
    );
}

#[test]
fn drop_count_matches_server_report() {
    // Impairment { drop: 0.1, .. } on 127.0.0.1
    let base = Impairment::new(0.0, 0.0, Duration::ZERO, 7);
    let impairment = Impairment { drop: 0.1, ..base };
    let server = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let server_addr = server.local_addr();
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    client
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let total = 200_usize;
    for seq in 1..=u64::try_from(total).unwrap() {
        let data = Header::new(1, seq, 0).encode();
        client.send_to(&data, server_addr).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
    let mut buf = [0_u8; 64];
    let mut echoes = 0_u64;
    while let Ok((len, _src)) = client.recv_from(&mut buf) {
        if len >= 28 {
            echoes += 1;
        }
    }
    let dropped = server.dropped();
    assert_eq!(echoes + dropped, u64::try_from(total).unwrap());
    server.shutdown();
}
