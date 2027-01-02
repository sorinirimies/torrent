# Rust formal verification

Executable harnesses for the two tools that can check Rust here.

| Lane | Command | Status |
| --- | --- | --- |
| Kani | `just verify-rust-kani` | Harnesses written; `cargo kani` is not installed on this machine, so they have not been executed. |
| Verus | `just verify-rust-verus` | Specification written; the Verus toolchain is not installed, so it has not been executed. |

`tests/kani_proofs.rs` is compiled by `cargo kani` only: every item is behind
`#![cfg(kani)]`, so `cargo test` still passes with zero cases there. The harnesses
use the public bencode and peer-wire APIs and bound their inputs with concrete
limits and unwind bounds.

`verification/verus/piece_layout.rs` is a Verus specification of the piece-count
and last-piece arithmetic. It is intentionally independent of the crate: both
implementations state the same relation in comments, and both test suites check
it against the executable code. A proof does not cover the allocator, the
network, or the codecs.

Install before relying on either lane:

```sh
cargo install --locked kani-verifier   # Kani
# Verus: see https://github.com/verus-lang/verus (pinned toolchain)
```
