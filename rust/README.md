# torrent-rs

Independent native Rust BitTorrent library. This first milestone implements the BEP 3 handshake: exact encoding and incremental decoding, without allocations or a Blood runtime. Peer frames, metainfo, discovery, storage, and transfers are not implemented in Rust yet.

```text
cargo test --manifest-path rust/Cargo.toml --locked
```

The Rust crate is currently unpublished. See the repository README for the separate `torrent-blood` implementation.
