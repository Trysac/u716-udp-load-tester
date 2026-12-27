//! Test the command line interface.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;
use udp_load_tester::{EchoServer, Impairment};

const BIN: &str = env!("CARGO_BIN_EXE_trysac-udp-load-tester");
const RUN_COMMAND: &str =
    "trysac-udp-load-tester run --target 127.0.0.1:9000 --rate 1000 --seconds 5 --max-loss 1%";
const ECHO_COMMAND: &str = "trysac-udp-load-tester echo --listen 127.0.0.1:0";

fn command_args(command_line: &str) -> Vec<&str> {
    command_line.split_whitespace().skip(1).collect()
}

#[test]
fn run_command_exits_zero_when_no_limit_breach() {
    let impairment = Impairment::new(0.0, 0.0, Duration::ZERO, 0);
    let echo = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let target = echo.local_addr().to_string();
    let output = Command::new(BIN)
        .args([
            "run",
            "--target",
            target.as_str(),
            "--rate",
            "100",
            "--seconds",
            "1",
            "--max-loss",
            "100",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run binary");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"schema\":1"));
    echo.shutdown();
}

#[test]
fn run_command_exits_one_when_loss_exceeds_limit() {
    let impairment = Impairment::new(0.5, 0.0, Duration::ZERO, 0);
    let echo = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let target = echo.local_addr().to_string();
    let output = Command::new(BIN)
        .args([
            "run",
            "--target",
            target.as_str(),
            "--rate",
            "100",
            "--seconds",
            "2",
            "--max-loss",
            "10",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run binary");
    assert_eq!(output.status.code(), Some(1));
    echo.shutdown();
}

#[test]
fn documented_run_command_exits_one_when_limit_breached() {
    let impairment = Impairment::new(0.6, 0.0, Duration::ZERO, 3);
    let echo = EchoServer::bind("127.0.0.1:0".parse().unwrap(), impairment).unwrap();
    let target = echo.local_addr().to_string();
    let mut args = command_args(RUN_COMMAND);
    let target_pos = args.iter().position(|arg| *arg == "--target").unwrap() + 1;
    args[target_pos] = target.as_str();
    let seconds_pos = args.iter().position(|arg| *arg == "--seconds").unwrap() + 1;
    args[seconds_pos] = "1";
    let output = Command::new(BIN)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run binary");
    assert_eq!(output.status.code(), Some(1));
    echo.shutdown();
}

#[test]
fn echo_command_prints_real_address() {
    let mut child = Command::new(BIN)
        .args(command_args(ECHO_COMMAND))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start echo");

    let stdout = child.stdout.as_mut().expect("stdout");
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read address");
    let addr: std::net::SocketAddr = line.trim().parse().expect("valid address");
    assert_eq!(addr.ip(), "127.0.0.1".parse::<std::net::IpAddr>().unwrap());
    child.kill().expect("kill");
    child.wait().expect("wait");
}
