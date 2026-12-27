# Project record

## Objective

Sends UDP traffic with rate profiles and measures loss, reordering, duplicates and round-trip percentiles against an echo server.

## Scope

In scope:

- Library API: `Profile`, `Header`, `Tracker`, `EchoServer`, `Impairment`, `Target`, `Report`, `RttHistogram`, `Jitter`, `TargetError`, `HeaderError`, and `cli::run`.
- CLI subcommands `run` and `echo`; JSON report with schema version 1.
- Deterministic impairments (drop, duplicate, delay) with a seeded PRNG.
- Target validation for loopback/private addresses and a 1,000,000 packets per second rate limit.
- Tests using loopback addresses only; no external services or network access in tests.
- Dependencies: `serde_json` for JSON output and `proptest` as a dev-dependency.

Out of scope:

- Spoofed source addresses.
- Multicast.
- Amplification of any kind.
- Testing hosts without authorization.
- External services or network access in tests.

## Timeline

| Date | Event                                                 |
| ---- | ----------------------------------------------------- |
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric                  | Value               |
| ----------------------- | ------------------- |
| Tokens (input / output) | 4965923 / 266531    |
| Hours (human)           | pending measurement |
| Cost (USD)              | 0.3214              |
