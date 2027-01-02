//! Bounded Kani proofs for the two parsers that consume untrusted bytes.
//!
//! Compiled only under `cfg(kani)`, so ordinary builds are unaffected. Run from
//! `rust/` with `cargo kani --harness <name>`. These are bounded proofs over the
//! stated input sizes: they cover the modeled buffers, not the whole program.

use crate::{bencode, peer_wire};

fn bounded_bytes() -> alloc::vec::Vec<u8> {
    let len: usize = kani::any();
    kani::assume(len <= 8);
    let mut data = alloc::vec::Vec::with_capacity(len);
    for _ in 0..len {
        data.push(kani::any());
    }
    data
}

/// Frame decoding never panics and never reports more bytes than it was given.
#[kani::proof]
#[kani::unwind(12)]
fn decode_frame_stays_in_bounds() {
    let data = bounded_bytes();
    let max: u32 = kani::any();
    kani::assume(max <= 64);
    if let peer_wire::Decode::Ready { consumed, .. } = peer_wire::decode(&data, max) {
        assert!(consumed <= data.len());
        assert!(consumed >= 4);
    }
}

/// Accepted bencode always nests within its configured limits and stays inside
/// the input buffer.
#[kani::proof]
#[kani::unwind(12)]
fn bencode_accepted_input_within_limits() {
    let data = bounded_bytes();
    let limits = bencode::Limits {
        max_bytes: 8,
        max_nodes: 4,
        max_depth: 3,
        max_string: 8,
    };
    if let Ok(doc) = bencode::parse(&data, limits) {
        let nodes = doc.nodes();
        assert!(!nodes.is_empty());
        assert!(nodes.len() <= limits.max_nodes);
        assert_eq!(nodes[0].end, data.len());
        for node in nodes {
            assert!(node.end <= data.len());
            assert!(node.payload_start <= node.payload_end);
            assert!(node.payload_end <= node.end);
        }
    }
}
