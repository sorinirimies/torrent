//! Piece-layout relation shared with the Verus specification and Blood model.

use torrent_rs::bencode::{self, Limits};
use torrent_rs::metainfo;

/// Builds a single-file metainfo with `pieces` zero hashes and a chosen length.
fn metainfo_with(total: u64, piece_length: u64, hashes: u32) -> Vec<u8> {
    let mut info = vec![b'd'];
    bencode::encode_bytes(&mut info, b"length");
    bencode::encode_integer(&mut info, i64::try_from(total).expect("bounded"));
    bencode::encode_bytes(&mut info, b"name");
    bencode::encode_bytes(&mut info, b"x");
    bencode::encode_bytes(&mut info, b"piece length");
    bencode::encode_integer(&mut info, i64::try_from(piece_length).expect("bounded"));
    bencode::encode_bytes(&mut info, b"pieces");
    bencode::encode_bytes(&mut info, &vec![0u8; 20 * hashes as usize]);
    info.push(b'e');
    let mut out = vec![b'd'];
    bencode::encode_bytes(&mut out, b"info");
    out.extend_from_slice(&info);
    out.push(b'e');
    out
}

#[test]
fn piece_count_and_lengths_match_the_model() {
    let cases = [
        (0u64, 16384u64, 0u32),
        (1, 16384, 1),
        (16383, 16384, 1),
        (16384, 16384, 1),
        (16385, 16384, 2),
        (32768, 16384, 2),
        (4096, 4, 1024),
        (67108864, 67108864, 1),
    ];
    for (total, piece_length, hashes) in cases {
        let raw = metainfo_with(total, piece_length, hashes);
        let meta = metainfo::parse(&raw, Limits::default()).expect("authored metainfo parses");
        assert_eq!(meta.total_length, total);
        assert_eq!(meta.piece_count(), u64::from(hashes));
        // The relation proved in verification/verus/piece_layout.rs.
        let model = if total == 0 {
            0
        } else {
            (total - 1) / piece_length + 1
        };
        assert_eq!(meta.piece_count(), model, "total {total}");
        for index in 0..meta.piece_count() {
            let start = index * piece_length;
            let expected = piece_length.min(total - start);
            assert_eq!(meta.piece_len(index), Some(expected), "index {index}");
            assert!(expected > 0 && expected <= piece_length, "index {index}");
        }
        assert_eq!(meta.piece_len(meta.piece_count()), None);
    }
}

#[test]
fn last_piece_is_the_remainder_unless_even() {
    for total in 1..2048u64 {
        let piece_length = 16 + total % 97;
        let hashes = u32::try_from(total.div_ceil(piece_length)).expect("bounded");
        let raw = metainfo_with(total, piece_length, hashes);
        let meta = metainfo::parse(&raw, Limits::default()).expect("bounded metainfo parses");
        let last = meta.piece_len(meta.piece_count() - 1).expect("in range");
        let expected = if total % piece_length == 0 {
            piece_length
        } else {
            total % piece_length
        };
        assert_eq!(last, expected, "total {total}");
        // Offsets tile the payload without gaps or overlap.
        assert_eq!(
            (0..meta.piece_count())
                .map(|i| meta.piece_len(i).expect("in range"))
                .sum::<u64>(),
            total
        );
    }
}
