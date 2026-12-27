use crate::Header;
use crate::profile::Profile;
use crate::report::{Report, RttHistogram};
use crate::target::Target;
use crate::tracker::Tracker;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct RunOptions {
    target: SocketAddr,
    rate: u64,
    seconds: f64,
    max_loss: Option<f64>,
    authorized: bool,
}

struct Session<'a> {
    socket: UdpSocket,
    target: &'a Target,
    run_id: u64,
    profile: Profile,
    tracker: Tracker,
    rtt_hist: RttHistogram,
    send_times: HashMap<u64, Instant>,
    seq: u64,
    sent_count: u64,
    buf: Vec<u8>,
}

impl Session<'_> {
    fn send_due(&mut self, elapsed: Duration) -> std::io::Result<()> {
        let due = self.profile.sends_due(elapsed);
        while self.sent_count < due {
            let next_seq = self.seq + 1;
            let send_time_ns = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time after epoch")
                .as_nanos();
            let send_time_ns = u64::try_from(send_time_ns).unwrap_or(u64::MAX);
            let data = Header::new(self.run_id, next_seq, send_time_ns).encode();
            match self.socket.send_to(&data, self.target.addr()) {
                Ok(_) => {
                    let now = Instant::now();
                    self.seq = next_seq;
                    self.tracker.record_sent(next_seq, now);
                    self.send_times.insert(next_seq, now);
                    self.sent_count += 1;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    fn record(&mut self, header: Header, recv_time: Instant) {
        if header.run_id != self.run_id {
            return;
        }
        if let Some(send_time) = self.send_times.get(&header.sequence) {
            self.rtt_hist
                .add(recv_time.saturating_duration_since(*send_time));
        }
        self.tracker.record_received(header.sequence, recv_time);
    }

    fn drain_nonblocking(&mut self) {
        while let Ok((len, _src)) = self.socket.recv_from(&mut self.buf) {
            if let Ok(header) = Header::decode(&self.buf[..len]) {
                self.record(header, Instant::now());
            }
        }
    }

    fn drain_grace(&mut self) {
        let grace_start = Instant::now();
        while grace_start.elapsed() < Duration::from_secs(1) {
            match self.socket.recv_from(&mut self.buf) {
                Ok((len, _src)) => {
                    if let Ok(header) = Header::decode(&self.buf[..len]) {
                        self.record(header, Instant::now());
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    }

    fn into_report(mut self) -> Report {
        self.tracker.expire_lost(Instant::now());
        Report::new(
            self.tracker.sent(),
            self.tracker.received(),
            self.tracker.lost(),
            self.tracker.duplicated(),
            self.tracker.reordered(),
            self.tracker.late(),
            &self.rtt_hist,
        )
    }
}

/// Run the command line interface.
///
/// # Returns
///
/// Exit code: 0 on success, 1 on limit breach, 2 on CLI error.
#[must_use]
pub fn run(
    args: Vec<String>,
    _stdin: impl Read,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> i32 {
    let mut iter = args.into_iter();
    let Some(command) = iter.next() else {
        let _ = writeln!(stderr, "usage: trysac-udp-load-tester <run|echo> [options]");
        return 2;
    };
    let rest: Vec<String> = iter.collect();
    match command.as_str() {
        "run" => run_command(&rest, stdout, stderr),
        "echo" => echo_command(&rest, stdout, stderr),
        _ => {
            let _ = writeln!(stderr, "unknown command");
            2
        }
    }
}

fn parse_run_options(args: &[String]) -> Result<RunOptions, String> {
    let mut target_addr: Option<SocketAddr> = None;
    let mut rate: Option<u64> = None;
    let mut seconds: Option<f64> = None;
    let mut max_loss: Option<f64> = None;
    let mut authorized = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" => {
                i += 1;
                let value = args.get(i).ok_or("missing value for --target")?;
                target_addr = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid target address: {value}"))?,
                );
            }
            "--rate" => {
                i += 1;
                let value = args.get(i).ok_or("missing value for --rate")?;
                rate = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid rate: {value}"))?,
                );
            }
            "--seconds" => {
                i += 1;
                let value = args.get(i).ok_or("missing value for --seconds")?;
                seconds = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid seconds: {value}"))?,
                );
            }
            "--max-loss" => {
                i += 1;
                let value = args.get(i).ok_or("missing value for --max-loss")?;
                let trimmed = value.trim_end_matches('%');
                max_loss = Some(
                    trimmed
                        .parse()
                        .map_err(|_| format!("invalid max-loss: {value}"))?,
                );
            }
            "--authorized" => authorized = true,
            other => return Err(format!("unknown option: {other}")),
        }
        i += 1;
    }
    Ok(RunOptions {
        target: target_addr.ok_or("--target is required")?,
        rate: rate.ok_or("--rate is required")?,
        seconds: seconds.ok_or("--seconds is required")?,
        max_loss,
        authorized,
    })
}

fn run_command(args: &[String], stdout: &mut impl Write, stderr: &mut impl Write) -> i32 {
    let options = match parse_run_options(args) {
        Ok(options) => options,
        Err(message) => return cli_error(stderr, &message),
    };
    let target = if options.authorized {
        Target::new_authorized(options.target)
    } else {
        Target::new(options.target)
    };
    let target = match target {
        Ok(target) => target,
        Err(error) => return cli_error(stderr, &error.to_string()),
    };
    if let Err(error) = target.check_rate(options.rate) {
        return cli_error(stderr, &error.to_string());
    }
    if !options.seconds.is_finite() || options.seconds <= 0.0 || options.seconds > 86_400.0 {
        return cli_error(
            stderr,
            "invalid seconds: must be a finite number in (0, 86400]",
        );
    }
    execute_run(
        &target,
        options.rate,
        options.seconds,
        stdout,
        stderr,
        options.max_loss,
    )
}

fn execute_run(
    target: &Target,
    rate: u64,
    seconds: f64,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
    max_loss: Option<f64>,
) -> i32 {
    let bind_addr = if target.addr().is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = match UdpSocket::bind(bind_addr) {
        Ok(socket) => socket,
        Err(error) => return cli_error(stderr, &format!("bind failed: {error}")),
    };
    if let Err(error) = socket.set_nonblocking(true) {
        return cli_error(stderr, &format!("set nonblocking failed: {error}"));
    }
    let run_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time after epoch")
        .as_nanos();
    let run_id = u64::try_from(run_id).unwrap_or(u64::MAX);
    let mut session = Session {
        socket,
        target,
        run_id,
        profile: Profile::constant(rate),
        tracker: Tracker::new(Duration::from_secs(1)),
        rtt_hist: RttHistogram::new(),
        send_times: HashMap::new(),
        seq: 0,
        sent_count: 0,
        buf: vec![0_u8; 65535],
    };
    let duration = Duration::from_secs_f64(seconds);
    let start = Instant::now();
    while start.elapsed() < duration {
        if let Err(error) = session.send_due(start.elapsed()) {
            return cli_error(stderr, &format!("send failed: {error}"));
        }
        session.drain_nonblocking();
        std::thread::sleep(Duration::from_millis(1));
    }
    session.drain_grace();
    let report = session.into_report();
    let json = report.to_json();
    let _ = writeln!(stdout, "{json}");
    if max_loss.is_some_and(|limit| report.loss_percent() > limit) {
        return 1;
    }
    0
}

fn parse_listen_addr(args: &[String]) -> Result<SocketAddr, String> {
    let mut listen_addr: Option<SocketAddr> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--listen" => {
                i += 1;
                let value = args.get(i).ok_or("missing value for --listen")?;
                listen_addr = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid listen address: {value}"))?,
                );
            }
            other => return Err(format!("unknown option: {other}")),
        }
        i += 1;
    }
    listen_addr.ok_or_else(|| "--listen is required".to_owned())
}

fn echo_command(args: &[String], stdout: &mut impl Write, stderr: &mut impl Write) -> i32 {
    let listen_addr = match parse_listen_addr(args) {
        Ok(addr) => addr,
        Err(message) => return cli_error(stderr, &message),
    };
    let socket = match UdpSocket::bind(listen_addr) {
        Ok(socket) => socket,
        Err(error) => return cli_error(stderr, &format!("bind failed: {error}")),
    };
    let local_addr = socket.local_addr().expect("just bound");
    let _ = writeln!(stdout, "{local_addr}");
    let mut buf = vec![0_u8; 65535];
    while let Ok((len, src)) = socket.recv_from(&mut buf) {
        let _ = socket.send_to(&buf[..len], src);
    }
    0
}

fn cli_error(stderr: &mut impl Write, message: &str) -> i32 {
    let _ = writeln!(stderr, "error: {message}");
    2
}

#[cfg(test)]
mod tests {
    use super::{parse_listen_addr, run};
    use crate::{EchoServer, Header, Impairment};
    use std::io::{Write, empty};
    use std::net::UdpSocket;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    struct SharedWriter(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if let Ok(mut guard) = self.0.lock() {
                guard.extend_from_slice(buf);
            }
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn invoke(args: &[&str]) -> (i32, String) {
        let owned: Vec<String> = args.iter().map(|arg| String::from(*arg)).collect();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(owned, empty(), &mut stdout, &mut stderr);
        (code, String::from_utf8_lossy(&stderr).into_owned())
    }

    fn run_collect(args: &[&str]) -> (i32, String, String) {
        let owned: Vec<String> = args.iter().map(|arg| String::from(*arg)).collect();
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(owned, empty(), &mut stdout, &mut stderr);
        (
            code,
            String::from_utf8_lossy(&stdout).into_owned(),
            String::from_utf8_lossy(&stderr).into_owned(),
        )
    }

    #[test]
    fn run_against_echo_server_reports_received_datagrams() {
        let impairment = Impairment::new(0.0, 0.0, Duration::ZERO, 1);
        let server =
            EchoServer::bind("127.0.0.1:0".parse().expect("addr"), impairment).expect("bind");
        let target = server.local_addr().to_string();
        let (code, stdout, stderr) = run_collect(&[
            "run",
            "--target",
            target.as_str(),
            "--rate",
            "200",
            "--seconds",
            "0.2",
            "--max-loss",
            "100",
            "--authorized",
        ]);
        server.shutdown();
        assert_eq!(code, 0);
        assert_eq!(stderr, "");
        let line = stdout.lines().next().expect("report line");
        let value: serde_json::Value = serde_json::from_str(line).expect("json report");
        assert_eq!(value["schema"].as_u64(), Some(1));
        assert!(value["sent"].as_u64().expect("sent") > 0);
        assert!(value["received"].as_u64().expect("received") > 0);
    }

    #[test]
    fn run_reports_target_and_rate_errors() {
        let (code, stderr) = invoke(&[
            "run",
            "--target",
            "8.8.8.8:80",
            "--rate",
            "1",
            "--seconds",
            "1",
        ]);
        assert_eq!(code, 2);
        assert!(stderr.contains("not allowed"));
        let (code, stderr) = invoke(&[
            "run",
            "--target",
            "127.0.0.1:1",
            "--rate",
            "1000001",
            "--seconds",
            "1",
        ]);
        assert_eq!(code, 2);
        assert!(stderr.contains("exceeds maximum allowed rate"));
    }

    #[test]
    fn run_exits_one_when_loss_limit_is_breached() {
        let impairment = Impairment::new(0.5, 0.0, Duration::ZERO, 7);
        let server =
            EchoServer::bind("127.0.0.1:0".parse().expect("addr"), impairment).expect("bind");
        let target = server.local_addr().to_string();
        let (code, stdout, _stderr) = run_collect(&[
            "run",
            "--target",
            target.as_str(),
            "--rate",
            "200",
            "--seconds",
            "1",
            "--max-loss",
            "0",
        ]);
        server.shutdown();
        assert_eq!(code, 1);
        let line = stdout.lines().next().expect("report line");
        let value: serde_json::Value = serde_json::from_str(line).expect("json report");
        assert!(value["lost"].as_u64().expect("lost") > 0);
    }

    #[test]
    fn echo_command_prints_address_and_echoes_datagrams() {
        let shared = Arc::new(Mutex::new(Vec::new()));
        let writer = SharedWriter(Arc::clone(&shared));
        let _join = std::thread::spawn(move || {
            let mut writer = writer;
            let mut stderr = Vec::new();
            let args: Vec<String> = vec!["echo", "--listen", "127.0.0.1:0"]
                .into_iter()
                .map(String::from)
                .collect();
            run(args, empty(), &mut writer, &mut stderr)
        });
        let mut addr_text = String::new();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline && addr_text.is_empty() {
            {
                let guard = shared.lock().expect("lock");
                if let Some(line) = String::from_utf8_lossy(&guard).lines().next() {
                    addr_text = line.trim().to_owned();
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let addr: std::net::SocketAddr = addr_text.parse().expect("listen address");
        assert_eq!(addr.ip(), "127.0.0.1".parse::<std::net::IpAddr>().unwrap());
        let client = UdpSocket::bind("127.0.0.1:0").expect("client bind");
        client
            .set_read_timeout(Some(Duration::from_secs(1)))
            .expect("timeout");
        let header = Header::new(9, 1, 0);
        client
            .send_to(&header.encode(), addr)
            .expect("send datagram");
        let mut buf = [0_u8; 64];
        let (len, _src) = client.recv_from(&mut buf).expect("echo reply");
        assert_eq!(Header::decode(&buf[..len]).expect("decode"), header);
    }

    #[test]
    fn run_rejects_non_positive_and_non_finite_seconds() {
        for value in ["-1", "NaN", "inf", "1e30", "0"] {
            let (code, stderr) = invoke(&[
                "run",
                "--target",
                "127.0.0.1:1",
                "--rate",
                "1",
                "--seconds",
                value,
            ]);
            assert_eq!(code, 2, "seconds {value}");
            assert!(stderr.contains("invalid seconds"), "stderr: {stderr}");
        }
    }

    #[test]
    fn run_reports_full_loss_when_every_datagram_is_dropped() {
        let impairment = Impairment::new(1.0, 0.0, Duration::ZERO, 3);
        let server =
            EchoServer::bind("127.0.0.1:0".parse().expect("addr"), impairment).expect("bind");
        let target = server.local_addr().to_string();
        let (code, stdout, _stderr) = run_collect(&[
            "run",
            "--target",
            target.as_str(),
            "--rate",
            "100",
            "--seconds",
            "0.2",
            "--max-loss",
            "0",
        ]);
        server.shutdown();
        assert_eq!(code, 1);
        let line = stdout.lines().next().expect("report line");
        let value: serde_json::Value = serde_json::from_str(line).expect("json report");
        let sent = value["sent"].as_u64().expect("sent");
        assert!(sent > 0);
        assert_eq!(value["received"].as_u64(), Some(0));
        assert_eq!(value["lost"].as_u64(), Some(sent));
    }

    #[test]
    fn run_reports_usage_and_unknown_command() {
        let (code, stderr) = invoke(&[]);
        assert_eq!(code, 2);
        assert!(stderr.contains("usage"));
        let (code, stderr) = invoke(&["bogus"]);
        assert_eq!(code, 2);
        assert!(stderr.contains("unknown command"));
    }

    #[test]
    fn run_reports_argument_errors() {
        let (code, stderr) = invoke(&["run"]);
        assert_eq!(code, 2);
        assert!(stderr.contains("--target is required"));
        let (code, stderr) = invoke(&["run", "--target"]);
        assert_eq!(code, 2);
        assert!(stderr.contains("missing value for --target"));
        let (code, stderr) = invoke(&["run", "--target", "not-an-addr"]);
        assert_eq!(code, 2);
        assert!(stderr.contains("invalid target address"));
        let (code, stderr) = invoke(&["run", "--target", "127.0.0.1:1", "--rate", "x"]);
        assert_eq!(code, 2);
        assert!(stderr.contains("invalid rate"));
        let (code, stderr) = invoke(&[
            "run",
            "--target",
            "127.0.0.1:1",
            "--rate",
            "1",
            "--seconds",
            "x",
        ]);
        assert_eq!(code, 2);
        assert!(stderr.contains("invalid seconds"));
        let (code, stderr) = invoke(&[
            "run",
            "--target",
            "127.0.0.1:1",
            "--rate",
            "1",
            "--seconds",
            "1",
            "--max-loss",
            "x",
        ]);
        assert_eq!(code, 2);
        assert!(stderr.contains("invalid max-loss"));
        let (code, stderr) = invoke(&[
            "run",
            "--target",
            "127.0.0.1:1",
            "--rate",
            "1",
            "--seconds",
            "1",
            "--bogus",
        ]);
        assert_eq!(code, 2);
        assert!(stderr.contains("unknown option"));
    }

    #[test]
    fn listen_addr_parsing_errors() {
        assert!(parse_listen_addr(&["--listen".to_owned()]).is_err());
        assert!(parse_listen_addr(&["--listen".to_owned(), "bad".to_owned()]).is_err());
        assert!(parse_listen_addr(&["--bogus".to_owned()]).is_err());
        let empty_args: [String; 0] = [];
        assert!(parse_listen_addr(&empty_args).is_err());
    }
}
