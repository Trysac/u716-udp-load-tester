# Architecture

## Overview

`udp-load-tester` is a Rust library and CLI for UDP load testing. It sends datagrams with a configurable rate profile and measures delivery quality by analyzing echoed datagrams.

## Components

- `Profile` (src/profile.rs): Defines how many datagrams should be sent at any given time. Pure function `sends_due(elapsed)` returns cumulative count.
- `Header` (src/header.rs): Fixed-size 28-byte header with magic `ULT1`, run ID, sequence, send time. Encoded as big-endian.
- `Tracker` (src/tracker.rs): Tracks sent/received counts, duplicates, reordering, late arrivals, and loss (after a timeout). Uses in-memory sets/maps.
- `EchoServer` (src/echo_server.rs): UDP server that echoes datagrams and can apply impairments (drop, duplicate, delay) using a deterministic PRNG seeded by the user.
- `Impairment` (src/impairment.rs): Configuration for impairments.
- `Target` (src/target.rs): Represents a target address with authorization and rate limit checking.
- `Report` (src/report.rs): Aggregates results, computes RTT percentiles using a logarithmic histogram, and serializes to JSON.
- `RttHistogram` (src/report.rs): Histogram with relative error <1% for RTT approximations.
- `cli` (src/cli.rs): Command line interface with `run` and `echo` subcommands.
- `main.rs`: Thin binary wrapper that delegates to `cli::run`.

## Design decisions

- Standard library only for networking, threading, and time; `serde_json` for JSON serialization.
- Deterministic impairments via xorshift64* PRNG.
- Rate profiles are pure functions of elapsed time, enabling testability without sleeping.
- Target validation restricts to loopback/private by default, with explicit override.
- Report JSON is stable (schema version 1) and deterministic for given inputs.

## Testing

Unit tests in each module verify core logic. Integration tests in `tests/` exercise the public API, property tests with `proptest` validate profile, tracker, and histogram properties. CLI tests spawn the built binary and check exit codes and output.

See `docs/TESTING.md` for commands.
