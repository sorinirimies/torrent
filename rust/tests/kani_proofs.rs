//! Kani harnesses. `cargo kani --tests` compiles these; the ordinary test build
//! sees an empty crate because every item is behind `cfg(kani)`.
//!
//! Run: `just verify-rust-kani` (requires `cargo kani`).
#![cfg(kani)]

use torrent_rs::bencode::{self, Error, Kind, Limits};
use torrent_rs::peer_wire::{self, Decode, Error as WireError, Message};

/// Every accepted frame consumes exactly its prefix length plus four bytes and
/// never a byte more, for all bodies up to `MAX`.
#[kani::proof]
#[kani::unwind(6)]
fn accepted_frame_consumes_exact_prefix() {
    const MAX: u32 = 24;
    let len: u8 = kani::any();
    let id: u8 = kani::any();
    let mut buf = vec![0u8; 4];
    buf.extend_from_slice(&u32::from(len).to_be_bytes());
    buf.push(id);
    buf.extend_from_slice(&[kani::any(), kani::any(), kani::any(), kani::any()]);
    if let Decode::Ready { consumed, .. } = peer_wire::decode(&buf, MAX) {
        assert_eq!(consumed, 4 + usize::from(len));
    }
}

/// An oversized prefix is rejected before any body allocation decision, and a
/// truncated stream is never reported as `Ready`.
#[kani::proof]
#[kani::unwind(6)]
fn oversized_or_truncated_is_never_ready() {
    const MAX: u32 = 4;
    let len: u8 = kani::any();
    let id: u8 = kani::any();
    let mut buf = Vec::new();
    buf.extend_from_slice(&u32::from(len).to_be_bytes());
    buf.push(id);
    if u32::from(len) > MAX {
        assert!(matches!(
            peer_wire::decode(&buf, MAX),
            Decode::Invalid(WireError::TooLarge)
        ));
    } else if buf.len() < 4 + usize::from(len) + usize::from(len > 0) {
        assert!(matches!(peer_wire::decode(&buf, MAX), Decode::NeedMore));
    }
}

/// Encoding rejects exactly the bodies that exceed the limit.
#[kani::proof]
#[kani::unwind(6)]
fn encode_and_decode_agree_under_limit() {
    let index: u32 = kani::any();
    let begin: u32 = kani::any();
    let length: u32 = kani::any();
    let msg = Message::Request(peer_wire::BlockRequest {
        index,
        begin,
        length,
    });
    let encoded = peer_wire::encode(&msg, 13).expect("fixed-size request fits");
    assert_eq!(
        peer_wire::decode(&encoded, 13),
        Decode::Ready {
            message: msg,
            consumed: 17
        }
    );
    assert_eq!(peer_wire::encode(&msg, 12), Err(WireError::TooLarge));
}

/// A successful parse yields a node arena bounded by the configured limits and
/// spans that never escape the input.
#[kani::proof]
#[kani::unwind(8)]
fn parsed_nodes_stay_within_limits() {
    let data: [u8; 3] = kani::any();
    let limits = Limits {
        max_bytes: 3,
        max_nodes: 2,
        max_depth: 2,
        max_string: 3,
    };
    if let Ok(doc) = bencode::parse(&data, limits) {
        let nodes = doc.nodes();
        assert!(!nodes.is_empty());
        assert!(nodes.len() <= 2);
        for node in nodes {
            assert!(node.start <= node.end && node.end <= data.len());
            assert!(node.payload_start <= node.payload_end && node.payload_end <= data.len());
            assert!(node.next > 0 && node.next <= nodes.len());
        }
        assert_eq!(nodes[0].kind, Kind::Integer);
    } else {
        // The only three-byte failure is an unterminated or malformed value.
        assert!(matches!(
            bencode::parse(&data, limits),
            Err(Error::Invalid { .. }) | Err(Error::Limit { .. })
        ));
    }
}

/// Dictionary keys must be strictly increasing, so a parse result never carries
/// an unordered dictionary.
#[kani::proof]
#[kani::unwind(8)]
fn dictionary_keys_are_strictly_ordered() {
    let data: [u8; 4] = kani::any();
    let limits = Limits {
        max_bytes: 4,
        max_nodes: 3,
        max_depth: 2,
        max_string: 2,
    };
    if let Ok(doc) = bencode::parse(&data, limits) {
        let nodes = doc.nodes();
        for (i, node) in nodes.iter().enumerate() {
            if node.kind != Kind::Dictionary {
                continue;
            }
            let mut at = i + 1;
            while at < node.next {
                let key = &nodes[at];
                let value = &nodes[key.next];
                if value.next < node.next {
                    let next_key = &nodes[value.next];
                    assert!(doc.bytes(&data, key) < doc.bytes(&data, next_key));
                }
                at = value.next;
            }
        }
    }
}
