# torrent-rs

Independent native Rust BitTorrent library. Supports bounded canonical bencode, v1 metainfo (including exact info hashes and path validation), and BEP 3 handshakes and peer frames. Decoders return typed outcomes; Rust peer frames borrow variable-length bytes. Also supports verified v1 piece assembly and mapping verified bytes to caller-owned file ranges. Discovery, filesystem writes, and transfers are not implemented in Rust yet.

```text
cargo test --manifest-path rust/Cargo.toml --locked
```

From the repository root, `just check-rust` runs the Rust-only quality gate. `just parity` also runs the independent Blood implementation against the same committed handshake, frame, bencode, and metainfo fixtures. `just coverage-rust` reports source-line, region, and function coverage using LLVM tools compatible with `rustc`; artifacts stay under `rust/target/coverage/`. The Rust gate includes 4,096 deterministic bencode and frame parser cases. Use `just fuzz-rust` for coverage-guided fuzzing, `just audit-rust` for advisory and dependency policy checks, and `just kani-rust` / `just verus-rust` for [verification](verification/README.md). These lanes require additional tools and must be run separately. The crate is unpublished. See the [roadmap](../ROADMAP.md) for both implementations and the shared media-read contract.

## Hardening status (Linux x86-64)

| Lane | Command | Result |
| --- | --- | --- |
| LibFuzzer targets | `just fuzz-rust` | **Fuzzing executed**: all four targets built with nightly and ran 20,000 inputs each over the committed corpus with no crash. The recipe calls `cargo fuzz`, which is not installed, so through `just` the lane reports blocked. |
| Kani | `just kani-rust` | Harnesses in `tests/kani_proofs.rs`, bounded to 2–3 byte inputs with concrete limits. `cargo kani` is not installed: **not executed**. |
| Verus | `just verus-rust` | Specification in `verification/verus/piece_layout.rs`. Toolchain not installed: **not executed**. |
| Advisories and bans | `just audit-rust` | `deny.toml` and `.cargo/audit.toml` are committed. `cargo-audit` and `cargo-deny` are not installed: **not executed**. |

The only runtime dependency is `sha1` (RustCrypto, `default-features = false`). Passing fuzz, sanitizer, or proof runs cover the inputs and bounds they name; they are not a security review of the protocol.
