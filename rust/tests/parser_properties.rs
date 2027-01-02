//! Bounded deterministic parser properties, also exercised by the Blood lane.

use torrent_rs::{bencode, peer_wire};

#[test]
fn seeded_parsers_preserve_bounds_and_frame_bytes() {
    for seed in 0..4096_u32 {
        let mut state = seed;
        let data: Vec<_> = (0..seed % 97)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state.to_le_bytes()[0]
            })
            .collect();
        let limits = bencode::Limits {
            max_bytes: 96,
            max_nodes: 32,
            max_depth: 8,
            max_string: 48,
        };
        if let Ok(doc) = bencode::parse(&data, limits) {
            let nodes = doc.nodes();
            assert!((1..=32).contains(&nodes.len()), "seed {seed}");
            assert_eq!(nodes[0].end, data.len(), "seed {seed}");
            for (i, node) in nodes.iter().enumerate() {
                assert!(node.start <= node.payload_start, "seed {seed}");
                assert!(node.payload_start <= node.payload_end, "seed {seed}");
                assert!(
                    node.payload_end <= node.end && node.end <= data.len(),
                    "seed {seed}"
                );
                assert!((i + 1..=nodes.len()).contains(&node.next), "seed {seed}");
            }
        }
        let mut frame = (seed % 97).to_be_bytes().to_vec();
        frame.extend_from_slice(&data);
        if let peer_wire::Decode::Ready { message, consumed } = peer_wire::decode(&frame, 96) {
            assert_eq!(consumed, frame.len(), "seed {seed}");
            assert_eq!(
                peer_wire::encode(&message, 96),
                Ok(frame.clone()),
                "seed {seed}"
            );
        }
    }
}
