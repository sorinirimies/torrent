//! Map verified v1 pieces to caller-owned storage without opening files.

use alloc::vec::Vec;
use sha1::{Digest, Sha1};

use crate::metainfo::{Metainfo, PIECE_HASH_LEN};

/// A rejected piece or inconsistent metainfo layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Piece hashes, size, or file offsets do not cover the declared payload.
    InvalidLayout,
    /// The requested piece index is outside the torrent.
    NoSuchPiece,
    /// The bytes do not have the declared piece length.
    WrongLength,
    /// The bytes do not match the declared v1 digest.
    HashMismatch,
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::InvalidLayout => "inconsistent torrent storage layout",
            Self::NoSuchPiece => "piece index outside torrent",
            Self::WrongLength => "wrong piece length",
            Self::HashMismatch => "piece hash mismatch",
        })
    }
}

impl core::error::Error for Error {}

/// A nonempty range of verified bytes mapped to one file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Segment {
    /// Index into the original metainfo file list.
    pub file_index: usize,
    /// Byte offset within that file.
    pub file_offset: u64,
    /// Byte offset within the verified piece.
    pub piece_offset: u64,
    /// Number of bytes in the range.
    pub length: u64,
}

/// Verify a piece and map it to disjoint, ordered file ranges.
/// The caller must apply the ranges to these same bytes and confine its file I/O.
///
/// # Errors
/// Returns an error if metadata is inconsistent, the piece is absent, or its
/// length or hash does not match. No filesystem I/O occurs.
pub fn verified_segments(meta: &Metainfo, index: u64, data: &[u8]) -> Result<Vec<Segment>, Error> {
    let size = meta.piece_length;
    let total = meta.total_length;
    if size == 0 || !meta.pieces.len().is_multiple_of(PIECE_HASH_LEN) {
        return Err(Error::InvalidLayout);
    }
    let count = total.div_ceil(size);
    if count != meta.piece_count() {
        return Err(Error::InvalidLayout);
    }
    if index >= count {
        return Err(Error::NoSuchPiece);
    }
    let start = index * size;
    let length = (total - start).min(size);
    if u64::try_from(data.len()) != Ok(length) {
        return Err(Error::WrongLength);
    }
    let end = start + length;
    let mut offset = 0;
    let mut out = Vec::new();
    for (file_index, file) in meta.files.iter().enumerate() {
        if file.offset != offset || file.length > total - offset {
            return Err(Error::InvalidLayout);
        }
        let file_end = offset + file.length;
        let lo = offset.max(start);
        let hi = file_end.min(end);
        if lo < hi {
            out.push(Segment {
                file_index,
                file_offset: lo - offset,
                piece_offset: lo - start,
                length: hi - lo,
            });
        }
        offset = file_end;
    }
    if offset != total {
        return Err(Error::InvalidLayout);
    }
    let expected = meta.piece_hash(index).ok_or(Error::InvalidLayout)?;
    let actual: [u8; PIECE_HASH_LEN] = Sha1::digest(data).into();
    if actual != expected {
        return Err(Error::HashMismatch);
    }
    Ok(out)
}
