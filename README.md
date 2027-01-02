# Torrent

Two independent native implementations: [**`torrent-blood`**](blood/README.md) under `blood/`, and [**`torrent-rs`**](rust/README.md) under `rust/`. Both implement canonical bencode, v1 metainfo, and BEP 3 handshakes and peer frames. Blood also implements live UDP trackers and bounded v1 transfers; Rust networking is not yet at parity. See the [shared API and Humbra integration roadmap](ROADMAP.md).

Both libraries target the same protocol and media-read contracts. Neither depends on the other at runtime. Both are in development; neither is ready to back production streaming in Humbra.

## Layout

- `rust/`: standalone Cargo workspace for `torrent-rs`.
- `blood/`: standalone Blood package `torrent` (namespaces `torrent.*`).
- `fixtures/`: authored fixtures shared by both test suites.

## Verify

From the repository root, using Nushell and Just:

```sh
just check-rust   # Rust only: formatting, Clippy, tests, docs
just check-blood  # Blood only: check, lint, dev/release/guard tests
just check-all    # Both independent gates, in parallel
just coverage-rust # Rust line, region, and function coverage using LLVM tools
just parity       # Shared protocol fixtures, native Blood on Linux
just fuzz-blood   # Native seed sweep and replayable VM parser fuzzing
just asan-blood   # Full native Blood ASan suite on Linux
just model-blood  # Sampled native scheduler and layout model checks
just fuzz-rust    # LibFuzzer targets under rust/fuzz (direct binaries, or cargo-fuzz)
just kani-rust    # Bounded Kani proofs
just verus-rust   # Verus piece-layout specification
just audit-rust   # cargo-audit and cargo-deny for the library and fuzz locks
```

Blood is pre-alpha; compiler and standard library APIs may change. See the [project skill](.agents/skills/torrent/SKILL.md) for parity and release rules.
