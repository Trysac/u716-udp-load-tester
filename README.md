# UDP Load Tester

A utility for sending UDP traffic with configurable rate profiles and measuring loss, reordering, duplicates, and round-trip latency percentiles. It includes an echo server that can introduce network impairments for testing.

> **Important**: You must only test targets that you own or have explicit written authorization to test. Unauthorized load testing is illegal in many jurisdictions. See [docs/SECURITY.md](docs/SECURITY.md) for the threat model.

## Features

- Rate profiles (`Profile`): constant, linear ramp, burst, and steps; `sends_due(elapsed)` returns the cumulative count as a pure function.
- Datagram header (`Header`): 28 bytes with magic `ULT1`, `run_id`, `sequence`, and `send_time` (big-endian).
- Tracker (`Tracker`): counts sent, received, lost, duplicated, reordered, and late datagrams; loss is counted only after `loss_timeout`.
- Round-trip time histogram (`RttHistogram`): p50, p90, p99, and max with a logarithmic histogram (base 1.005, 1 ns to 3600 s).
- Jitter (`Jitter`): RFC 3550 interarrival estimator `J += (|D| - J) / 16`.
- Echo server (`EchoServer`): deterministic drop, duplicate, and delay impairments with a seeded xorshift64* PRNG.
- Target validation (`Target`): loopback and private addresses by default; `--authorized` / `new_authorized` allows any address; rate limit 1,000,000 packets per second.
- JSON report (`Report::to_json`): schema version 1 with counters, `loss_percent`, and RTT percentiles in microseconds.
- CLI (`cli::run`): `run` and `echo` subcommands.

The CLI `run` command uses `Profile::constant(rate)`; ramp, burst, steps, and `Jitter` are available through the library API.

## Installation

The package is not yet published; build from the repository:

```bash
git clone <repository-url>
cd u716-udp-load-tester
cargo build --release
```

The crate and the CLI binary are `trysac-udp-load-tester` (library `udp_load_tester`).

## Usage

Library example (10 lines):

```rust
use std::time::{Duration, Instant};
use udp_load_tester::{Header, Profile, Tracker};
fn main() {
    assert_eq!(Profile::constant(1000).sends_due(Duration::from_secs(1)), 1000);
    let h = Header::new(1, 1, 0);
    assert_eq!(Header::decode(&h.encode()).unwrap(), h);
    let mut t = Tracker::new(Duration::from_secs(1));
    t.record_sent(1, Instant::now());
    assert_eq!(t.sent(), 1);
}
```

### Echo server

Start an echo server on a given address:

```bash
trysac-udp-load-tester echo --listen 127.0.0.1:9000
```

This prints the actual bound address (useful when using port `0`).

### Load test

Run a load test against an echo server:

```bash
trysac-udp-load-tester run --target 127.0.0.1:9000 --rate 1000 --seconds 5 --max-loss 1%
```

If the measured loss exceeds `max-loss`, the command exits with code 1.

For non-loopback/private targets, pass `--authorized`:

```bash
trysac-udp-load-tester run --target 192.0.2.10:9000 --rate 1000 --seconds 5 --authorized
```

The maximum allowed rate is 1,000,000 packets per second. `--seconds` must be a finite number in `(0, 86400]`. `--max-loss` accepts a number, optionally suffixed with `%`. Exit codes: 0 success, 1 loss limit breach, 2 CLI error.

## Public API

- `Profile::{constant, ramp, burst, steps}` and `Profile::sends_due(Duration) -> u64`. `ramp` panics if duration is zero; `burst` panics if interval is zero.
- `Header::new(run_id, sequence, send_time)`, `Header::encode() -> [u8; 28]`, `Header::decode(&[u8]) -> Result<Header, HeaderError>`. `decode` accepts slices of at least 28 bytes and ignores trailing bytes. Errors: `HeaderError::TooShort`, `HeaderError::BadMagic`.
- `Tracker::new(loss_timeout)`, `record_sent(seq, now)`, `record_received(seq, now)`, `expire_lost(now)`, and getters `sent`, `received`, `duplicated`, `reordered`, `late`, `lost`.
- `EchoServer::bind(addr, Impairment) -> io::Result<EchoServer>`, `local_addr()`, `dropped()`, `shutdown()`. `Impairment::new(drop, duplicate, delay, seed)` panics unless `drop` and `duplicate` are in `0..=1` and their sum is `<= 1`.
- `Target::new(addr) -> Result<Target, TargetError>`, `Target::new_authorized(addr) -> Result<Target, TargetError>`, `i_am_authorized(bool)`, `is_authorized()`, `addr()`, `check_rate(rate) -> Result<(), TargetError>`. Errors: `TargetError::NotAllowed`, `TargetError::RateTooHigh { rate, max_rate }`. Rate limit is `MAX_RATE = 1_000_000` packets per second.
- `RttHistogram::new()`, `add(Duration)`, `percentile(f64)`, `max()`, `total()`.
- `Report::new(sent, received, lost, duplicated, reordered, late, &RttHistogram)`, `loss_percent()`, `to_json() -> String`. JSON fields: `schema` (1), `sent`, `received`, `lost`, `duplicated`, `reordered`, `late`, `loss_percent`, `rtt_p50_us`, `rtt_p90_us`, `rtt_p99_us`, `rtt_max_us`.
- `Jitter::new()`, `update(f64)`, `value() -> f64`.
- `cli::run(args, stdin, stdout, stderr) -> i32`.

## How to verify

Run all tests and checks:

```bash
cargo fetch --locked
cargo run --locked --manifest-path scripts/check/Cargo.toml
```

This runs formatting, clippy, tests with coverage, security scans, and documentation checks.

## License

MIT
