#![no_main]
//! Canonical bencode must never panic, trap, or return a node escaping the input.
use libfuzzer_sys::fuzz_target;
use torrent_rs::bencode::{Limits, parse};

fuzz_target!(|data: &[u8]| {
    let limits = Limits {
        max_bytes: 65_536,
        max_nodes: 4_096,
        max_depth: 32,
        max_string: 65_536,
    };
    if let Ok(doc) = parse(data, limits) {
        let nodes = doc.nodes();
        assert!(!nodes.is_empty() && nodes.len() <= 4_096);
        assert_eq!(nodes[0].start, 0);
        assert_eq!(nodes[0].end, data.len());
        for (i, node) in nodes.iter().enumerate() {
            assert!(node.start <= node.payload_start);
            assert!(node.payload_start <= node.payload_end);
            assert!(node.payload_end <= node.end && node.end <= data.len());
            assert!(node.next > i && node.next <= nodes.len());
        }
    }
});
