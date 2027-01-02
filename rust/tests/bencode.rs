//! Canonical bencode contract shared with `torrent-blood`.
//!
//! Expectations here are authored from the BEP 3 specification and the fixture
//! bytes, not from either decoder's output.

use torrent_rs::bencode::{self, Error, Kind, Limits, Node};

const VALID: &[u8] = include_bytes!("../../fixtures/bep3/v1/bencode/valid.bencode");

fn fixture(name: &str) -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../fixtures/bep3/v1/bencode/");
    std::fs::read(format!("{root}{name}")).expect("fixture is committed")
}

fn payload<'a>(input: &'a [u8], node: &Node) -> &'a [u8] {
    &input[node.payload_start..node.payload_end]
}

#[test]
fn valid_fixture_yields_the_expected_preorder_arena() {
    let doc = bencode::parse(VALID, Limits::default()).expect("fixture is canonical");
    let kinds: Vec<Kind> = doc.nodes().iter().map(|node| node.kind).collect();
    assert_eq!(
        kinds,
        vec![
            Kind::Dictionary,
            Kind::Bytes,
            Kind::Integer,
            Kind::Bytes,
            Kind::List,
            Kind::Integer,
            Kind::Bytes,
            Kind::List,
            Kind::Bytes,
            Kind::Bytes,
            Kind::Bytes,
        ]
    );
    let root = *doc.root().expect("parse always produces a root");
    assert_eq!(
        (
            root.start,
            root.end,
            root.payload_start,
            root.payload_end,
            root.next
        ),
        (0, 37, 1, 36, 11)
    );
    assert_eq!(doc.nodes()[2].integer, -12);
    assert_eq!(doc.nodes()[5].integer, 0);
    assert_eq!(payload(VALID, &doc.nodes()[6]), b"xyz");
    assert!(payload(VALID, &doc.nodes()[8]).is_empty());
    assert_eq!(payload(VALID, &doc.nodes()[10]), b"\xff\x00\x01\x7f\x80");
    assert_eq!(payload(VALID, &doc.nodes()[9]), b"c");
}

#[test]
fn valid_fixture_container_encoders_reproduce_the_input() {
    let doc = bencode::parse(VALID, Limits::default()).expect("fixture is canonical");
    let root = *doc.root().expect("root");
    let entries = &VALID[root.payload_start..root.payload_end];
    assert_eq!(
        bencode::encode_dictionary(entries, Limits::default()).expect("canonical entries"),
        VALID
    );
    let inner = doc.nodes()[7];
    assert_eq!(
        bencode::encode_list(
            &VALID[inner.payload_start..inner.payload_end],
            Limits::default()
        )
        .expect("canonical child"),
        b"l0:e"
    );
    let mut encoded = Vec::new();
    bencode::encode_integer(&mut encoded, -12);
    bencode::encode_bytes(&mut encoded, b"xyz");
    assert_eq!(encoded, b"i-12e3:xyz");
}

#[test]
fn invalid_fixtures_report_the_expected_error_category() {
    let limits = Limits::default();
    let cases: [(&str, Error); 6] = [
        (
            "noncanonical-lead-zero.bencode",
            Error::NonCanonical { at: 1 },
        ),
        (
            "noncanonical-neg-zero.bencode",
            Error::NonCanonical { at: 2 },
        ),
        (
            "noncanonical-key-order.bencode",
            Error::NonCanonical { at: 6 },
        ),
        ("overflow.bencode", Error::Overflow { at: 19 }),
        ("trailing.bencode", Error::Trailing { at: 3 }),
        ("truncated-string.bencode", Error::Invalid { at: 2 }),
    ];
    for (name, expected) in cases {
        let bytes = fixture(name);
        assert_eq!(
            bencode::parse(&bytes, limits).err(),
            Some(expected),
            "{name}"
        );
    }
}

#[test]
fn limits_apply_before_any_allocation() {
    let zero_nodes = Limits {
        max_nodes: 0,
        ..Limits::default()
    };
    assert_eq!(
        bencode::parse(VALID, zero_nodes).err(),
        Some(Error::Limit { at: 0 })
    );
    let one_byte = Limits {
        max_bytes: 1,
        ..Limits::default()
    };
    assert_eq!(
        bencode::parse(VALID, one_byte).err(),
        Some(Error::Limit { at: 0 })
    );
    let short_strings = Limits {
        max_string: 3,
        ..Limits::default()
    };
    assert_eq!(
        bencode::parse(VALID, short_strings).err(),
        Some(Error::Limit { at: 29 })
    );
}

#[test]
fn empty_list_and_deep_inputs_are_bounded() {
    assert_eq!(
        bencode::parse(b"", Limits::default()).err(),
        Some(Error::Invalid { at: 0 })
    );
    let deep = Limits {
        max_depth: 2,
        ..Limits::default()
    };
    assert!(bencode::parse(b"ll3:abcee", Limits::default()).is_ok());
    assert_eq!(
        bencode::parse(b"llleee", deep).err(),
        Some(Error::Limit { at: 2 })
    );
    assert!(
        bencode::parse(
            b"llleee",
            Limits {
                max_depth: 3,
                ..Limits::default()
            }
        )
        .is_ok()
    );
    assert_eq!(
        bencode::parse(b"leX", Limits::default()).err(),
        Some(Error::Trailing { at: 2 })
    );
    assert_eq!(
        bencode::parse(b"d1:ae", Limits::default()).err(),
        Some(Error::Invalid { at: 4 })
    );
}
