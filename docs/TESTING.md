# Testing

## Running

```sh
cargo test                                                # unit, integration, property and doc tests
cargo llvm-cov                                            # the same with a coverage summary
cargo run --locked --manifest-path scripts/check/Cargo.toml   # every gate, as CI and the factory run it
```

## Policy

- Tests use loopback addresses only and no external services.
- Integration tests in `tests/` exercise the public API. They assert returned values and errors, including `TargetError::NotAllowed`, `TargetError::RateTooHigh`, `HeaderError::TooShort`, and `HeaderError::BadMagic`.
- Property tests use `proptest!` in `tests/api.rs` for `Profile::constant` `sends_due` against a simple simulation.
- CLI tests spawn the built executable via `env!("CARGO_BIN_EXE_trysac-udp-load-tester")` and assert exit codes and output.
- Tests are deterministic; no wall-clock dependence beyond durations used by the code under test.

## Tiers

The test suite is in `src/` (unit tests) and `tests/` (integration tests); `cargo test` runs both.

## Layout

- `src/cli.rs`: unit tests for `cli::run` and `parse_listen_addr`; covers `run` against `EchoServer`, target/rate errors, loss-limit exit code 1, the `echo` command address printing and echoing, seconds validation, argument errors, and usage/unknown command.
- `src/util.rs`: unit tests for numeric conversion edge cases (`u64_to_f64`, `u128_to_f64`, `floor_to_u64`, `ceil_to_u64`).
- `tests/api.rs`: integration tests for `Profile`, `Header`, `Tracker`, `Target`, `TargetError`, and `HeaderError`; includes the `proptest!` property for `Profile::constant`.
- `tests/cli.rs`: integration tests that spawn the binary and check `run` exit codes (0 and 1) and output.
- `tests/echo_server.rs`: integration tests for `EchoServer` and `Impairment`.
- `tests/jitter.rs`: integration tests for the RFC 3550 `Jitter` estimator.
- `tests/report.rs`: integration tests for `RttHistogram` and `Report`.
- `tests/tracker.rs`: integration tests for `Tracker` counters and loss timeout.
