//! BEP 3 metainfo checks against the shared, independently authored fixtures.
//!
//! The fixtures are the same bytes `torrent-blood` parses; expected values here
//! were computed outside both implementations (`sha1sum` for the info hash).

use torrent_rs::bencode::Limits;
use torrent_rs::metainfo::{Error, Metainfo, parse, safe_component};

const SINGLE: &[u8] = include_bytes!("../../fixtures/bep3/v1/metainfo/single.torrent");
const MULTI: &[u8] = include_bytes!("../../fixtures/bep3/v1/metainfo/multi.torrent");
const UNSAFE_PATH: &[u8] = include_bytes!("../../fixtures/bep3/v1/metainfo/unsafe-path.torrent");
const CONFLICT: &[u8] = include_bytes!("../../fixtures/bep3/v1/metainfo/conflict.torrent");

fn parsed(input: &[u8]) -> Metainfo {
    match parse(input, Limits::default()) {
        Ok(meta) => meta,
        Err(err) => panic!("fixture should parse: {err}"),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn single_file_matches_shared_fixture_and_hashes_original_info_bytes() {
    let meta = parsed(SINGLE);
    assert_eq!(meta.name, "x");
    assert_eq!(meta.announce.as_deref(), Some("http://tracker"));
    assert_eq!(meta.total_length, 5);
    assert_eq!(meta.piece_length, 4);
    assert_eq!(meta.pieces.len(), 40);
    assert!(!meta.multi_file);
    assert_eq!(meta.files.len(), 1);
    assert_eq!(meta.files[0].path, ["x"]);
    assert_eq!(meta.files[0].length, 5);
    assert_eq!(meta.files[0].offset, 0);
    assert_eq!(
        meta.info_span.slice(SINGLE),
        b"d6:lengthi5e4:name1:x12:piece lengthi4e6:pieces40:0000000000000000000000000000000000000000e"
    );
    // Independent expectation: `sha1sum` of the span above.
    assert_eq!(
        hex(&meta.info_hash),
        "c7eb41841a5d616e3669ea89607ee55ab1f5d7ae"
    );
}

#[test]
fn multi_file_offsets_and_paths_come_from_the_fixture() {
    let meta = parsed(MULTI);
    assert!(meta.multi_file);
    assert_eq!(meta.total_length, 3);
    assert_eq!(meta.files.len(), 2);
    assert_eq!(meta.files[0].path, ["a"]);
    assert_eq!(meta.files[0].offset, 0);
    assert_eq!(meta.files[1].offset, 2);
    assert_eq!(meta.files[1].path, ["dir", "b"]);
    assert!(meta.announce.is_none());
}

#[test]
fn piece_bounds_derive_from_one_piece_table() {
    let meta = parsed(SINGLE);
    assert_eq!(meta.piece_count(), 2);
    assert_eq!(meta.piece_len(0), Some(4));
    assert_eq!(meta.piece_len(1), Some(1));
    assert_eq!(meta.piece_len(2), None);
    // The fixture's piece table is the ASCII text `0`, not raw zero bytes.
    assert_eq!(meta.piece_hash(0), Some([b'0'; 20]));
    assert_eq!(meta.piece_hash(2), None);

    let empty = parse(
        b"d4:infod6:lengthi0e4:name1:x12:piece lengthi4e6:pieces0:ee",
        Limits::default(),
    );
    let empty = empty.expect("an empty file is a valid v1 torrent");
    assert_eq!(empty.piece_count(), 0);
    assert_eq!(empty.total_length, 0);
    assert_eq!(empty.piece_len(0), None);
}

#[test]
fn unsafe_and_conflicting_paths_are_rejected_before_any_io() {
    assert_eq!(
        parse(UNSAFE_PATH, Limits::default()).expect_err("unsafe fixture must be rejected"),
        Error::UnsafePath { at: 35 }
    );
    assert_eq!(
        parse(CONFLICT, Limits::default()).expect_err("conflicting fixture must be rejected"),
        Error::Conflict { at: 40 }
    );
    // A single-file torrent takes its name as the only path component.
    assert_eq!(
        parse(
            b"d4:infod6:lengthi1e4:name2:..12:piece lengthi4e6:pieces20:00000000000000000000ee",
            Limits::default()
        )
        .expect_err("`..` name must be rejected"),
        Error::UnsafePath { at: 25 }
    );
}

#[test]
fn structural_variants_are_distinguished() {
    let cases: &[(&[u8], Error)] = &[
        (b"d4:infod4:name1:xee", Error::Missing { at: 7 }),
        (
            b"d4:infod4:namei1e12:piece lengthi4e6:pieces0:ee",
            Error::Type { at: 14 },
        ),
        (
            b"d4:infod6:lengthi0e4:name1:x12:piece lengthi0e6:pieces0:ee",
            Error::Invalid { at: 7 },
        ),
        (
            b"d4:infod6:lengthi5e4:name1:x12:piece lengthi4e6:pieces0:ee",
            Error::Invalid { at: 54 },
        ),
        (
            b"d4:infod5:filesle6:lengthi1e4:name1:x12:piece lengthi4e6:pieces20:00000000000000000000ee",
            Error::Invalid { at: 7 },
        ),
        (
            b"d4:infod5:filesle4:name1:x12:piece lengthi4e6:pieces0:ee",
            Error::Invalid { at: 15 },
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(
            parse(input, Limits::default()).expect_err("case must be rejected"),
            *expected
        );
    }
}

#[test]
fn bencode_limits_surface_as_the_bencode_variant() {
    let tight = Limits {
        max_string: 4,
        ..Limits::default()
    };
    assert!(matches!(
        parse(SINGLE, tight).expect_err("short string limit must be exceeded"),
        Error::Bencode(_)
    ));
    let shallow = Limits {
        max_depth: 1,
        ..Limits::default()
    };
    assert!(matches!(
        parse(SINGLE, shallow).expect_err("depth limit must be exceeded"),
        Error::Bencode(_)
    ));
}

#[test]
fn component_screening_rejects_device_names_and_separators() {
    for bad in [
        &b""[..],
        b".hidden.",
        b"trailing ",
        b"a/b",
        b"C:\\x",
        b"con",
        b"CON.txt",
        b"Lpt9.tar",
        b"nul",
        b"a\0b",
        b"\xff",
    ] {
        assert!(!safe_component(bad), "{bad:?} must be rejected");
    }
    for good in [
        &b"a"[..],
        b"con2",
        b"console",
        b"com0",
        b"readme.md",
        "é".as_bytes(),
    ] {
        assert!(safe_component(good), "{good:?} must be accepted");
    }
}
