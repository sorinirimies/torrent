# Torrent roadmap

`torrent-rs` and `torrent-blood` are independent native implementations. Neither loads, shells out to, or falls back to the other. Match observable semantics, not syntax: Rust uses `Result`, borrowing and owned types; Blood uses typed failures and explicit service providers.

## Shared API contract

- **Metadata:** parse metainfo and magnets, report supported torrent version, identities, file layout, and tracker tiers. Preserve exact info bytes for hashing.
- **Session:** add, pause, resume, remove, and inspect a torrent; expose state changes, bounded progress updates, and typed failures. Accept caller policy for discovery, destinations, rates, peer limits, and shutdown.
- **Storage:** read and write only verified pieces; expose per-file progress, durable resume, and an explicit distinction between missing, verified, and corrupt data. Never derive an unchecked destination from metainfo.
- **Media reads:** open a selected file by index, request a byte range, and prioritize pieces covering it. Support seek/cancel, backpressure, and buffering. Never serve unverified bytes or report unavailable ranges as EOF. Humbra is the consuming media platform. Keep its application adapter outside both protocol libraries.
- **Discovery:** common tracker, DHT, PEX and magnet policy; honor private torrent restrictions. Callers can disable or replace outbound networking.

For each operation, define byte units, limits, state transitions, expected errors, and cancellation semantics before exposing it in both languages. Use shared versioned fixtures with independently authored expected values. Test each implementation's native results; passing a fixture through one library to the other does not count as parity.

## Milestones and evidence

| Milestone | Rust | Blood |
| --- | --- | --- |
| BEP 3 handshake | Shared exact-wire and incremental fixture | Shared exact-wire and incremental fixture on Linux |
| Bencode, v1 metainfo, peer frames | Shared valid and malformed fixtures; native tests | Shared valid and malformed fixtures; native tests on Linux |
| Compact tracker codecs | Not implemented | Implemented; native tests |
| Direct v1 download and upload, UDP tracker announce | Not implemented | In-memory direct transfer and UDP tracker loopback tested |
| Swarm scheduler, safe disk storage, durable resume | Not implemented | Sequential verified-prefix failover only; no filesystem adapter |
| Media byte ranges, seek priorities, cancellation | Not implemented | Not implemented |
| HTTP(S) tracker transport, DHT, PEX, magnet metadata exchange | Not implemented | HTTP tracker codecs and magnet parsing only |
| v2 and hybrid operations | Not implemented | v2 magnet topic parsing only |
| Verified piece assembly and file-range mapping | Implemented; native tests | Implemented; native tests |
| Parser hardening | LibFuzzer targets executed 20,000 inputs each; 4,096 deterministic cases; Kani and Verus harnesses written but never run; audit/deny configs unexecuted | 4,096 native seeds, 4,096 VM fuzz candidates, full ASan suite, and a model-vs-codec cross-check on Linux |
| Verification | Kani codec harnesses and Verus arithmetic model; require separate tools | Sampled scheduler and layout model checks against production code; no formal proof |
| Specification models | Not started | `model.blood` + `model_proof_tests.blood`: piece scheduler, framing, piece layout cross-checked at 4,096 seeds. `pkg/verify` blocked (mirror unavailable) |

## Release gates for app integration

1. Extend codec parity to compact tracker responses, announce messages, and magnet URIs. Add shared boundary/error cases as each codec lands.
2. Verify v1 download and seeding both ways against at least one independent client in an isolated local network. Include fragmented messages, peer loss, corrupt pieces, and tracker failures.
3. Verify filesystem containment, existing-file behavior, durable resume, and arbitrary-offset reads across file and piece boundaries. Test seeking and read cancellation under load.
4. Add discovery/extension coverage and verify v2/hybrid transfers against independent clients. Run parser fuzzing, portability and performance gates separately for both implementations.

Nothing in the current repository should be treated as a production-safe streaming backend. Blood compiler/runtime limitations are tracked separately from protocol feature gaps.
