# UDP load tester architecture

Status: accepted (generated, pending human review)

## Context

Need a utility to generate UDP load and measure delivery quality. Must be safe, deterministic, and testable. Out of scope: spoofing, multicast, amplification, unauthorized targets.

## Decision

Implement as a Rust library with a thin CLI. Use pure functions for rate profiles, a deterministic PRNG for impairments, and a histogram for RTT percentiles. Target validation restricts to loopback/private unless authorized.

## Consequences

Positive: deterministic tests, safe defaults. Negative: no external dependencies beyond serde_json, so jitter estimator is left as future work; histogram approximation may introduce small error in percentiles (bounded <1%).
