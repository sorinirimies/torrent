//! Verified piece mapping and failure precedence.

use torrent_rs::bencode::Limits;
use torrent_rs::metainfo::parse;
use torrent_rs::storage::{Error, Segment, verified_segments};

const META: &[u8] = b"d4:infod5:filesld6:lengthi2e4:pathl1:aeed6:lengthi0e4:pathl1:beed6:lengthi4e4:pathl1:ceee4:name4:root12:piece lengthi4e6:pieces40:\x81\xfe\x8b\xfe\x87\x57\x6c\x3e\xcb\x22\x42\x6f\x8e\x57\x84\x73\x82\x91\x7a\xcf\xf8\x22\x05\x14\x71\x95\x7b\x7b\xbe\xbb\x8a\xb0\x88\xfe\x9b\xd6\xd1\x4f\x42\x61ee";

#[test]
fn verified_piece_spans_files_and_skips_empty_file() -> Result<(), Box<dyn std::error::Error>> {
    let meta = parse(META, Limits::default())?;
    assert_eq!(
        verified_segments(&meta, 0, b"abcd")?,
        [
            Segment {
                file_index: 0,
                file_offset: 0,
                piece_offset: 0,
                length: 2
            },
            Segment {
                file_index: 2,
                file_offset: 0,
                piece_offset: 2,
                length: 2
            },
        ]
    );
    assert_eq!(
        verified_segments(&meta, 1, b"ef")?,
        [Segment {
            file_index: 2,
            file_offset: 2,
            piece_offset: 0,
            length: 2
        },]
    );
    Ok(())
}

#[test]
fn failure_never_produces_segments() -> Result<(), Box<dyn std::error::Error>> {
    let mut meta = parse(META, Limits::default())?;
    assert_eq!(
        verified_segments(&meta, 0, b"xbcd"),
        Err(Error::HashMismatch)
    );
    assert_eq!(verified_segments(&meta, 1, b"e"), Err(Error::WrongLength));
    assert_eq!(verified_segments(&meta, 2, b""), Err(Error::NoSuchPiece));
    meta.files[2].offset = u64::MAX;
    assert_eq!(
        verified_segments(&meta, 0, b"abcd"),
        Err(Error::InvalidLayout)
    );
    Ok(())
}
