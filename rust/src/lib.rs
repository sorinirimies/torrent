//! Native Rust BitTorrent protocol primitives.
#![no_std]

extern crate alloc;

/// Bounded canonical bencode, with raw byte spans back into the input.
pub mod bencode;

pub mod metainfo;

/// BEP 3 peer-wire frames after the handshake.
pub mod peer_wire;

pub mod piece;

pub mod storage;

/// BEP 3 peer handshakes, kept separate from frame traffic.
pub mod handshake {
    const PREFIX: &[u8] = b"\x13BitTorrent protocol";

    /// Length of a complete peer handshake, in bytes.
    pub const WIRE_LEN: usize = 68;

    /// Fields exchanged before any peer-wire frames.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub struct Handshake {
        /// Extension capability bits, preserved verbatim.
        pub reserved: [u8; 8],
        /// SHA-1 digest of the original bencoded v1 info dictionary.
        pub info_hash: [u8; 20],
        /// Opaque identifier of the sending peer.
        pub peer_id: [u8; 20],
    }

    /// Result of inspecting the start of a peer stream.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub enum Decode {
        /// Keep the bytes and retry when more arrive.
        NeedMore,
        /// Input does not begin with the BitTorrent protocol identifier.
        InvalidProtocol,
        /// One handshake was decoded; exactly [`WIRE_LEN`] bytes were consumed.
        Ready(Handshake),
    }

    /// Decodes one handshake without consuming any following messages.
    #[must_use]
    pub fn decode(input: &[u8]) -> Decode {
        let prefix_len = input.len().min(PREFIX.len());
        if input[..prefix_len] != PREFIX[..prefix_len] {
            return Decode::InvalidProtocol;
        }
        let Some(wire) = input.first_chunk::<WIRE_LEN>() else {
            return Decode::NeedMore;
        };
        let mut handshake = Handshake {
            reserved: [0; 8],
            info_hash: [0; 20],
            peer_id: [0; 20],
        };
        handshake.reserved.copy_from_slice(&wire[20..28]);
        handshake.info_hash.copy_from_slice(&wire[28..48]);
        handshake.peer_id.copy_from_slice(&wire[48..68]);
        Decode::Ready(handshake)
    }

    /// Encodes exactly one standard handshake.
    #[must_use]
    pub fn encode(handshake: Handshake) -> [u8; WIRE_LEN] {
        let mut out = [0; WIRE_LEN];
        out[..20].copy_from_slice(PREFIX);
        out[20..28].copy_from_slice(&handshake.reserved);
        out[28..48].copy_from_slice(&handshake.info_hash);
        out[48..].copy_from_slice(&handshake.peer_id);
        out
    }
}

#[cfg(kani)]
mod kani_proofs;
