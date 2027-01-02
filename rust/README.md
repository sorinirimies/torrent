# torrent-rs

Independent native Rust BitTorrent library. Supports bounded canonical bencode, v1 metainfo (including exact info hashes and path validation), and BEP 3 handshakes and peer frames. Decoders return typed outcomes; Rust peer frames borrow variable-length bytes. Discovery, storage, and transfers are not implemented in Rust yet.

```text
cargo test --manifest-path rust/Cargo.toml --locked
```

From the repository root, `just check-rust` runs the Rust-only quality gate. `just parity` also runs the independent Blood implementation against the same committed handshake, frame, bencode, and metainfo fixtures. `just coverage-rust` reports source-line, region, and function coverage using LLVM tools compatible with `rustc`; artifacts stay under `rust/target/coverage/`. The Rust gate includes 4,096 deterministic bencode and frame parser cases. This is not coverage-guided fuzzing; cargo-fuzz, Kani, and dependency security gates are not set up. The crate is unpublished. See the [roadmap](../ROADMAP.md) for both implementations and the shared media-read contract.
