---
name: torrent
description: Implement or review native BitTorrent in torrent-rs and torrent-blood, shared protocol contracts and fixtures, swarm or storage behavior, and verified media reads for the Humbra media platform.
---

1. Read [ROADMAP.md](../../ROADMAP.md). Name the operation, applicable BEP, and observable contract (limits, byte units, errors, state and cancellation). Check the matrix before claiming parity.
2. Implement each side independently. Use Rust borrowing, `Result`, and typed public errors under `rust/`; use typed failures, narrow service providers, and compiler guides at the Blood package root. Keep adapters outside protocol logic. Shared authored bytes and expected outcomes are allowed; cross-runtime fallback is not.
3. Add boundary tests to each implementation. For formats and state machines, add a versioned shared fixture or update the contract, and verify both sides against the authored expectations. For filesystem and network behavior, use disposable roots and local fixtures; never reuse the user's client profile or torrent data.
4. Run `just check-all` and, for shared fixtures, `just parity`. For parser changes run `just fuzz-blood` and `just asan-blood` on Linux. Keep replay tokens from failures; deterministic Rust seed sweeps are not coverage-guided fuzzing. Record toolchains, passed cases, unsupported targets and any single-language feature gap. Update both READMEs or their common roadmap. Commit locally; push and release only when requested.
