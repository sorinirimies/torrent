//! Shared BEP 3 wire fixtures and independent message round trips.
use torrent_rs::peer_wire::{BlockRequest, Decode, Error, Message, decode, encode};

#[test]
fn shared_stream_and_unknown_id() -> Result<(), Error> {
    let stream = include_bytes!("../../fixtures/bep3/v1/frames/stream.bin");
    assert_eq!(
        decode(stream, 12),
        Decode::Ready {
            message: Message::KeepAlive,
            consumed: 4
        }
    );
    assert_eq!(
        decode(&stream[4..], 12),
        Decode::Ready {
            message: Message::Unchoke,
            consumed: 5
        }
    );
    let piece = Message::Piece {
        index: 2,
        begin: 4,
        block: b"abc",
    };
    assert_eq!(
        decode(&stream[9..], 12),
        Decode::Ready {
            message: piece.clone(),
            consumed: 16
        }
    );
    assert_eq!(encode(&piece, 12)?, &stream[9..]);
    assert_eq!(decode(&stream[9..13], 11), Decode::Invalid(Error::TooLarge));
    let unknown = include_bytes!("../../fixtures/bep3/v1/frames/unknown.bin");
    assert_eq!(
        decode(unknown, 12),
        Decode::Invalid(Error::Unknown { id: 255 })
    );
    Ok(())
}

#[test]
fn remaining_messages_round_trip_at_exact_limit() -> Result<(), Error> {
    let req = BlockRequest {
        index: 0x01020304,
        begin: 16384,
        length: 16384,
    };
    for (msg, body) in [
        (Message::Choke, 1),
        (Message::Interested, 1),
        (Message::NotInterested, 1),
        (Message::Have { index: u32::MAX }, 5),
        (Message::Bitfield(b"\x80"), 2),
        (Message::Request(req), 13),
        (Message::Cancel(req), 13),
    ] {
        let encoded = encode(&msg, body)?;
        for len in 0..encoded.len() {
            assert_eq!(decode(&encoded[..len], body), Decode::NeedMore);
        }
        assert_eq!(
            decode(&encoded, body),
            Decode::Ready {
                message: msg.clone(),
                consumed: encoded.len()
            }
        );
        assert_eq!(encode(&msg, body - 1), Err(Error::TooLarge));
    }
    assert_eq!(
        decode(b"\0\0\0\x02\x00", 13),
        Decode::Invalid(Error::InvalidLength)
    );
    Ok(())
}
