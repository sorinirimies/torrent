#![no_main]
//! Frame decoding must be total and round-trip every accepted message.
use libfuzzer_sys::fuzz_target;
use torrent_rs::peer_wire::{Decode, decode, encode};

fuzz_target!(|data: &[u8]| {
    let input = &data[..data.len().min(200_000)];
    if let Decode::Ready { message, consumed } = decode(input, 131_072) {
        assert!(consumed >= 4 && consumed <= input.len());
        let encoded = encode(&message, 131_072).expect("accepted message re-encodes");
        assert_eq!(encoded, input[..consumed]);
        assert!(decode(&input[..consumed - 1], 131_072) != Decode::Ready { message, consumed });
    }
});
