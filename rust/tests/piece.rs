//! Parity tests for the piece/block assembler, mirroring `blood/piece_tests.blood`.

use torrent_rs::piece::{BLOCK_BYTES, MAX_PIECE_BYTES, Piece, Request, Submit, Verification};

const ABC_HASH: [u8; 20] = [
    0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50, 0xc2, 0x6c,
    0x9c, 0xd0, 0xd8, 0x9d,
];

fn piece(length: u64, expected: [u8; 20]) -> Piece {
    Piece::new(length, expected).expect("valid piece length")
}

#[test]
fn rejects_invalid_lengths_before_allocation() {
    assert!(Piece::new(0, ABC_HASH).is_none());
    assert!(Piece::new(MAX_PIECE_BYTES + 1, ABC_HASH).is_none());
    assert!(Piece::new(u64::MAX, ABC_HASH).is_none());
    assert!(Piece::new(MAX_PIECE_BYTES, ABC_HASH).is_some());
}

#[test]
fn verifies_known_sha1_and_exposes_only_verified_bytes() {
    let mut p = piece(3, ABC_HASH);
    assert_eq!(p.verified_copy(), None);
    assert_eq!(p.verify(), Verification::Incomplete);
    assert_eq!(
        p.next_request(),
        Some(Request {
            offset: 0,
            length: 3
        })
    );
    assert_eq!(p.submit(0, b"abc"), Submit::Accepted);
    assert_eq!(p.verified_copy(), None);
    assert_eq!(p.verify(), Verification::Verified);
    assert_eq!(p.verify(), Verification::Verified);
    assert!(p.is_verified());
    assert_eq!(p.verified_copy().as_deref(), Some(&b"abc"[..]));
    assert_eq!(p.submit(0, b"xyz"), Submit::AlreadyVerified);
    assert_eq!(p.next_request(), None);
}

#[test]
fn rejects_unsolicited_and_malformed_data_without_losing_reservation() {
    let mut p = piece(3, ABC_HASH);
    assert_eq!(p.submit(0, b"abc"), Submit::NotRequested);
    assert_eq!(
        p.next_request(),
        Some(Request {
            offset: 0,
            length: 3
        })
    );
    assert_eq!(p.submit(1, b"abc"), Submit::InvalidRange);
    assert_eq!(p.submit(0, b"ab"), Submit::InvalidRange);
    assert_eq!(p.submit(0, b"abcd"), Submit::InvalidRange);
    assert_eq!(p.submit(BLOCK_BYTES, b"abc"), Submit::InvalidRange);
    assert_eq!(p.submit(u64::MAX, b"abc"), Submit::InvalidRange);
    assert_eq!(p.submit(0, b"abc"), Submit::Accepted);
    assert_eq!(p.verify(), Verification::Verified);
}

#[test]
fn cancellation_releases_only_outstanding_blocks() {
    let mut p = piece(3, ABC_HASH);
    let request = p.next_request().expect("available block");
    assert!(!p.cancel(Request {
        offset: 0,
        length: 2
    }));
    assert!(!p.cancel(Request {
        offset: 1,
        length: 3
    }));
    assert!(p.cancel(request));
    assert!(!p.cancel(request));
    assert_eq!(p.submit(0, b"abc"), Submit::NotRequested);
    assert_eq!(p.next_request(), Some(request));
    assert_eq!(p.submit(request.offset, b"abc"), Submit::Accepted);
    assert!(!p.cancel(request));
}

#[test]
fn multi_block_piece_accepts_out_of_order_blocks() {
    let total = BLOCK_BYTES + 3;
    let expected = [0u8; 20];
    let mut p = piece(total, expected);
    assert_eq!(p.block_count(), 2);
    let first = p.next_request().expect("first block");
    let second = p.next_request().expect("second block");
    assert_eq!(
        first,
        Request {
            offset: 0,
            length: BLOCK_BYTES
        }
    );
    assert_eq!(
        second,
        Request {
            offset: BLOCK_BYTES,
            length: 3
        }
    );
    let tail = [7u8, 8, 9];
    assert_eq!(p.submit(second.offset, &tail), Submit::Accepted);
    assert_eq!(p.submit(second.offset, &tail), Submit::AlreadyReceived);
    assert_eq!(p.received_blocks(), 1);
    assert_eq!(p.verify(), Verification::Incomplete);
    let head = vec![1u8; usize::try_from(BLOCK_BYTES).expect("block fits")];
    assert_eq!(p.submit(first.offset, &head), Submit::Accepted);
    assert_eq!(p.received_blocks(), 2);
    assert_eq!(p.verify(), Verification::HashMismatch);
    assert_eq!(p.received_blocks(), 0);
    assert_eq!(p.next_request(), Some(first));
}

#[test]
fn mismatch_resets_every_reservation_and_recovers() {
    let mut p = piece(3, ABC_HASH);
    let request = p.next_request().expect("available block");
    assert_eq!(p.submit(request.offset, b"bad"), Submit::Accepted);
    assert_eq!(p.verify(), Verification::HashMismatch);
    assert_eq!(p.received_blocks(), 0);
    assert_eq!(p.verified_copy(), None);
    let retry = p.next_request().expect("released block");
    assert_eq!(retry, request);
    assert_eq!(p.submit(retry.offset, b"abc"), Submit::Accepted);
    assert_eq!(p.verify(), Verification::Verified);
}

#[test]
fn final_block_length_is_derived_from_the_piece_bounds() {
    let mut p = piece(BLOCK_BYTES * 2 + 1, [0u8; 20]);
    assert_eq!(p.block_count(), 3);
    assert_eq!(
        p.next_request(),
        Some(Request {
            offset: 0,
            length: BLOCK_BYTES
        })
    );
    assert_eq!(
        p.next_request(),
        Some(Request {
            offset: BLOCK_BYTES,
            length: BLOCK_BYTES
        })
    );
    assert_eq!(
        p.next_request(),
        Some(Request {
            offset: BLOCK_BYTES * 2,
            length: 1
        }),
    );
    assert_eq!(p.next_request(), None);
}
