#![no_main]
//! A handshake is reported Ready only for a full 68-byte prefix match.
use libfuzzer_sys::fuzz_target;
use torrent_rs::handshake::{Decode, WIRE_LEN, decode, encode};

fuzz_target!(|data: &[u8]| {
    match decode(data) {
        Decode::Ready(handshake) => {
            assert!(data.len() >= WIRE_LEN);
            assert_eq!(&encode(handshake)[..], &data[..WIRE_LEN]);
        }
        Decode::NeedMore => assert!(data.len() < WIRE_LEN),
        Decode::InvalidProtocol => {}
    }
});
