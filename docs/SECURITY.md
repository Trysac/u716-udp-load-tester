# Security

## Threat Model

This tool is designed for authorized load testing of UDP services. The main threats and the code's actual defenses are:

**Defended:**

- Accidental testing of non-loopback/private targets: `Target::new` accepts IPv4 loopback/private and IPv6 loopback/unique-local/link-local; other addresses return `TargetError::NotAllowed`. The CLI accepts `--authorized` to bypass this check.
- Rates above 1,000,000 packets per second: `Target::check_rate` returns `TargetError::RateTooHigh`; the CLI calls it for `run`.
- Invalid or foreign datagrams are ignored by the tracker: `Header::decode` requires at least 28 bytes and magic `ULT1`; datagrams with a different `run_id` are ignored in `Session::record`.
- The echo server returns the received payload unchanged; it does not enlarge payloads. Duplication is only the configured `Impairment::duplicate` probability.
- Reports contain only counters and RTT percentiles; no payloads or target addresses are included in `Report::to_json`.

**Not defended:**

- Authorization is self-asserted: `--authorized` or `Target::new_authorized` lets any address through, including public, multicast, or broadcast addresses subject to kernel routing/socket permissions.
- The echo server reflects datagrams to any source address and can therefore be used as a reflector; it has no source-address allowlist and no rate limit. Duplication can produce up to two replies per received datagram.
- `EchoServer` queues delayed replies in memory without a bound; a large delay and high rate can grow the queue.
- `Tracker` keeps in-memory sets/maps for the whole run; memory grows with the sequence range.
- There is no encryption, authentication, or integrity protection; any datagram with magic `ULT1`, the current `run_id`, and a valid sequence can affect tracker counts and RTT samples.
- The library `Profile` does not enforce the rate limit itself; only the CLI `run` command calls `Target::check_rate`.
- No defense against malicious local processes, kernel-level spoofing, or compromised hosts.

Limits from the code:

- `MAX_RATE = 1_000_000` packets per second (checked by CLI `run`).
- CLI `--seconds`: finite number in `(0, 86400]`.
- Tracker loss timeout in CLI: 1 second.
- EchoServer maximum read poll interval: 50 ms.
- Header size: 28 bytes.
- RTT histogram range: 1 ns to 3600 s, base 1.005.

## Mitigations

- Target validation: by default only loopback and private addresses are allowed. Non-private addresses require the explicit `--authorized` flag, indicating the user has authorization.
- No source address spoofing: the kernel chooses the source address; the tool only calls `UdpSocket::send_to`.
- No multicast or broadcast sending by default: such addresses are rejected by `Target::new` unless `--authorized` is used.
- No payload amplification: the echo server returns exactly what it receives, except for the configured duplicate probability.
- Reports contain only metrics, no packet payloads or addresses (except target in CLI output, not in JSON).
- The deterministic PRNG seed is configurable but not secret; no cryptographic use.

## Recommendations

- Run only against infrastructure you control.
- Use the `--max-loss` threshold to fail tests automatically.
- Review reports before sharing; they contain performance numbers that may be sensitive.
- Do not expose the echo server to untrusted networks.
