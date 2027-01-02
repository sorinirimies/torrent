//! BEP 3 wire-format checks for the native Rust codec.

use torrent_rs::handshake::{Decode, Handshake, WIRE_LEN, decode, encode};

const WIRE: &[u8; WIRE_LEN] =
    b"\x13BitTorrent protocol\0\0\0\0\0\x10\0\x01abcdefghijklmnopqrst-TR0001-123456789012";
const EXPECTED: Handshake = Handshake {
    reserved: [0, 0, 0, 0, 0, 16, 0, 1],
    info_hash: *b"abcdefghijklmnopqrst",
    peer_id: *b"-TR0001-123456789012",
};

#[test]
fn exact_wire_encoding_and_incremental_prefixes() {
    assert_eq!(&encode(EXPECTED), WIRE);
    for length in 0..WIRE_LEN {
        assert_eq!(decode(&WIRE[..length]), Decode::NeedMore);
    }
    assert_eq!(decode(WIRE), Decode::Ready(EXPECTED));
}

#[test]
fn malformed_identifier_is_rejected_and_trailing_frame_is_not_consumed() {
    assert_eq!(decode(b"\x12"), Decode::InvalidProtocol);
    assert_eq!(decode(b"\x13BitX"), Decode::InvalidProtocol);
    let mut packet = [0; WIRE_LEN + 4];
    packet[..WIRE_LEN].copy_from_slice(WIRE);
    assert_eq!(decode(&packet), Decode::Ready(EXPECTED));
}
