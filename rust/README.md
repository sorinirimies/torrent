# torrent-rs

Independent native Rust BitTorrent library. This first milestone implements the BEP 3 handshake: exact encoding and incremental decoding, without allocations or a Blood runtime. Peer frames, metainfo, discovery, storage, and transfers are not implemented in Rust yet.

```text
cargo test --manifest-path rust/Cargo.toml --locked
```

From the repository root, `just check-rust` runs the Rust-only quality gate. `just parity` also runs the independent Blood implementation against the same committed handshake fixture. The crate is unpublished. See the [roadmap](../ROADMAP.md) for both implementations and the shared media-read contract.
