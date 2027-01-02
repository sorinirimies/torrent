#![no_main]
//! Metainfo parsing must reject unsafe paths and keep file lengths consistent.
use libfuzzer_sys::fuzz_target;
use torrent_rs::bencode::Limits;
use torrent_rs::metainfo::{self, Error};

fuzz_target!(|data: &[u8]| {
    let input = &data[..data.len().min(1_048_576)];
    if let Ok(meta) = metainfo::parse(input, Limits::default()) {
        let sum: u64 = meta.files.iter().map(|file| file.length).sum();
        assert_eq!(sum, meta.total_length);
        assert_eq!(meta.info_hash.len(), 20);
        assert!(meta.info_span.end <= input.len());
        for file in &meta.files {
            assert!(!file.path.is_empty());
            for component in &file.path {
                assert!(metainfo::safe_component(component.as_bytes()));
            }
        }
    }
    assert!(matches!(
        metainfo::parse(b"d4:infoe", Limits::default()),
        Err(Error::Missing { .. })
            | Err(Error::Type { .. })
            | Err(Error::Invalid { .. })
            | Err(Error::Bencode(_))
    ));
});
