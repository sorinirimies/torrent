//! BEP 3 v1 metainfo, matching `torrent.metainfo` in `torrent-blood`.
//!
//! The parser keeps the exact byte span of the original `info` dictionary so
//! the v1 info hash is computed over the bytes that were actually published,
//! not over a re-encoding. Filesystem creation is deliberately out of scope:
//! [`safe_component`] is a portable first screen, and the caller must still
//! enforce containment plus target-specific symlink and case-folding rules.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use sha1::{Digest, Sha1};

use crate::bencode::{self, Document, Kind, Limits};

/// Number of bytes in a v1 piece hash.
pub const PIECE_HASH_LEN: usize = 20;
/// Upper bound on files in one torrent.
pub const MAX_FILES: usize = 4096;
/// Upper bound on components in one file path.
pub const MAX_PATH_COMPONENTS: usize = 64;
/// Cumulative byte budget for pairwise path comparisons.
pub const PATH_COMPARE_BUDGET: u64 = 67_108_864;

/// Byte range `[start, end)` in the original metainfo input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Span {
    /// First byte, inclusive.
    pub start: usize,
    /// Last byte, exclusive.
    pub end: usize,
}

impl Span {
    /// Returns the covered bytes of `input`, or an empty slice when the span
    /// does not fit the supplied input.
    #[must_use]
    pub fn slice<'a>(&self, input: &'a [u8]) -> &'a [u8] {
        input.get(self.start..self.end).unwrap_or_default()
    }
}

/// One file in the torrent, in metainfo order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct File {
    /// Path relative to the torrent root; single-file torrents hold one component.
    pub path: Vec<String>,
    /// Declared length in bytes.
    pub length: u64,
    /// Offset of this file in the concatenated payload.
    pub offset: u64,
}

/// A parsed v1 torrent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Metainfo {
    /// Torrent name from `info.name`.
    pub name: String,
    /// `announce` when present.
    pub announce: Option<String>,
    /// Nominal piece size; the final piece may be shorter.
    pub piece_length: u64,
    /// Concatenated 20-byte SHA-1 piece hashes.
    pub pieces: Vec<u8>,
    /// Sum of all file lengths.
    pub total_length: u64,
    /// Files in payload order.
    pub files: Vec<File>,
    /// Whether the torrent used a `files` list.
    pub multi_file: bool,
    /// Span of the original `info` dictionary.
    pub info_span: Span,
    /// SHA-1 of `info_span`, the v1 swarm identifier.
    pub info_hash: [u8; PIECE_HASH_LEN],
}

impl Metainfo {
    /// Returns the number of pieces, including a short final piece.
    #[must_use]
    pub fn piece_count(&self) -> u64 {
        self.pieces.len().div_ceil(PIECE_HASH_LEN) as u64
    }

    /// Returns the length of piece `index`, or `None` when out of range.
    #[must_use]
    pub fn piece_len(&self, index: u64) -> Option<u64> {
        if index >= self.piece_count() || self.piece_length == 0 {
            return None;
        }
        let start = index.checked_mul(self.piece_length)?;
        Some(self.piece_length.min(self.total_length.checked_sub(start)?))
    }

    /// Returns the expected 20-byte hash of piece `index`.
    #[must_use]
    pub fn piece_hash(&self, index: u64) -> Option<[u8; PIECE_HASH_LEN]> {
        let at = usize::try_from(index).ok()?.checked_mul(PIECE_HASH_LEN)?;
        let raw = self.pieces.get(at..at + PIECE_HASH_LEN)?;
        let mut hash = [0; PIECE_HASH_LEN];
        hash.copy_from_slice(raw);
        Some(hash)
    }
}

/// Why metainfo was rejected. `at` is a byte offset into the original input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The bencode layer rejected the input.
    Bencode(bencode::Error),
    /// A required key is absent.
    Missing {
        /// Offset of the enclosing dictionary.
        at: usize,
    },
    /// A value has the wrong bencode kind.
    Type {
        /// Offset of the offending value.
        at: usize,
    },
    /// A value is well formed but not valid for v1 torrents.
    Invalid {
        /// Offset of the offending value.
        at: usize,
    },
    /// A path component is unsafe or the path is empty.
    UnsafePath {
        /// Offset of the offending value.
        at: usize,
    },
    /// A declared bound was exceeded.
    Limit {
        /// Offset at which the bound was hit.
        at: usize,
    },
    /// Two file paths collide, or one is a prefix of the other.
    Conflict {
        /// Offset of the later, conflicting entry.
        at: usize,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, at) = match *self {
            Error::Bencode(inner) => return write!(f, "bencode: {inner:?}"),
            Error::Missing { at } => ("missing required key", at),
            Error::Type { at } => ("wrong bencode type", at),
            Error::Invalid { at } => ("invalid torrent field", at),
            Error::UnsafePath { at } => ("unsafe path component", at),
            Error::Limit { at } => ("resource limit exceeded", at),
            Error::Conflict { at } => ("conflicting file path", at),
        };
        write!(f, "{what} at byte {at}")
    }
}

impl core::error::Error for Error {}

/// Restrictive, platform-independent component screening.
///
/// Rejects empty or over-long names, control characters, separators, shell and
/// filesystem metacharacters, trailing dots or spaces, non-UTF-8 bytes, and
/// Windows device names. Passing this check does not authorise creating a file:
/// the caller still enforces containment and target-specific collisions.
#[must_use]
pub fn safe_component(component: &[u8]) -> bool {
    if component.is_empty() || component.len() > 255 {
        return false;
    }
    if matches!(component.last(), Some(b'.' | b' ')) {
        return false;
    }
    for &c in component {
        if c < 32
            || c == 127
            || matches!(
                c,
                b'/' | b'\\' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|'
            )
        {
            return false;
        }
    }
    if core::str::from_utf8(component).is_err() {
        return false;
    }
    let base = component
        .iter()
        .position(|&c| c == b'.')
        .unwrap_or(component.len());
    let reserved = match base {
        3 => matches!(
            &ascii_lower(&component[..3])[..],
            b"con" | b"prn" | b"aux" | b"nul"
        ),
        4 => {
            let head = ascii_lower(&component[..3]);
            matches!(&head[..], b"com" | b"lpt") && matches!(component[3], b'1'..=b'9')
        }
        _ => false,
    };
    !reserved
}

fn ascii_lower(bytes: &[u8]) -> [u8; 3] {
    let mut out = [0; 3];
    for (slot, &c) in out.iter_mut().zip(bytes) {
        *slot = c.to_ascii_lowercase();
    }
    out
}

fn find_key(doc: &Document, input: &[u8], dict: usize, key: &[u8]) -> Option<usize> {
    let mut i = dict.checked_add(1)?;
    let end = doc.node(dict)?.next;
    while i < end {
        let name = doc.node(i)?;
        if name.kind != Kind::Bytes {
            return None;
        }
        let value = i.checked_add(1)?;
        if doc.bytes(input, name) == key {
            return Some(value);
        }
        i = doc.node(value)?.next;
        if i <= value {
            return None;
        }
    }
    None
}

fn required(doc: &Document, input: &[u8], dict: usize, key: &[u8]) -> Result<usize, Error> {
    let start = doc.node(dict).map_or(0, |n| n.start);
    find_key(doc, input, dict, key).ok_or(Error::Missing { at: start })
}

fn number(doc: &Document, index: usize) -> Result<u64, Error> {
    let node = doc.node(index).ok_or(Error::Type { at: index })?;
    if node.kind != Kind::Integer {
        return Err(Error::Type { at: node.start });
    }
    u64::try_from(node.integer).map_err(|_| Error::Invalid { at: node.start })
}

fn text(doc: &Document, input: &[u8], index: usize) -> Result<String, Error> {
    let node = doc.node(index).ok_or(Error::Type { at: index })?;
    if node.kind != Kind::Bytes {
        return Err(Error::Type { at: node.start });
    }
    core::str::from_utf8(doc.bytes(input, node))
        .map(String::from)
        .map_err(|_| Error::Invalid { at: node.start })
}

fn component(doc: &Document, input: &[u8], index: usize) -> Result<String, Error> {
    let node = doc.node(index).ok_or(Error::Type { at: index })?;
    if node.kind != Kind::Bytes {
        return Err(Error::Type { at: node.start });
    }
    if !safe_component(doc.bytes(input, node)) {
        return Err(Error::UnsafePath { at: node.start });
    }
    text(doc, input, index)
}

fn collides(a: &File, b: &File, budget: &mut u64, at: usize) -> Result<bool, Error> {
    let shared = a.path.len().min(b.path.len());
    for (left, right) in a.path.iter().zip(&b.path).take(shared) {
        // Bound cumulative comparison work on adversarial long shared prefixes.
        let cost = u64::try_from(left.len() + right.len() + 1).unwrap_or(u64::MAX);
        *budget = budget.checked_sub(cost).ok_or(Error::Limit { at })?;
        if left != right {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Parses one v1 torrent, preserving the original `info` byte span.
///
/// `limits` bound bencode input, nesting, node count, and string lengths; file
/// count is capped at [`MAX_FILES`], path components at [`MAX_PATH_COMPONENTS`],
/// and pairwise path comparison at [`PATH_COMPARE_BUDGET`] bytes.
///
/// # Errors
///
/// Returns [`Error::Bencode`] when the bencode layer rejects the input, and the
/// remaining variants for missing or mistyped fields, values that are invalid
/// for v1, unsafe paths, exceeded bounds, and colliding file paths.
pub fn parse(input: &[u8], limits: Limits) -> Result<Metainfo, Error> {
    let doc = bencode::parse(input, limits).map_err(Error::Bencode)?;
    let root = doc.root().ok_or(Error::Type { at: 0 })?;
    if root.kind != Kind::Dictionary {
        return Err(Error::Type { at: 0 });
    }
    let info = required(&doc, input, 0, b"info")?;
    let inode = *doc.node(info).ok_or(Error::Type { at: info })?;
    if inode.kind != Kind::Dictionary {
        return Err(Error::Type { at: inode.start });
    }
    let name = component(&doc, input, required(&doc, input, info, b"name")?)?;
    let piece_length = number(&doc, required(&doc, input, info, b"piece length")?)?;
    if piece_length == 0 {
        return Err(Error::Invalid { at: inode.start });
    }
    let pieces_index = required(&doc, input, info, b"pieces")?;
    let pnode = *doc
        .node(pieces_index)
        .ok_or(Error::Type { at: pieces_index })?;
    if pnode.kind != Kind::Bytes {
        return Err(Error::Type { at: pnode.start });
    }
    let pieces_len = pnode.payload_end.max(pnode.payload_start) - pnode.payload_start;
    if pieces_len % PIECE_HASH_LEN != 0 {
        return Err(Error::Invalid { at: pnode.start });
    }
    let files_key = find_key(&doc, input, info, b"files");
    let length_key = find_key(&doc, input, info, b"length");
    if files_key.is_some() == length_key.is_some() {
        return Err(Error::Invalid { at: inode.start });
    }
    let multi_file = files_key.is_some();
    let mut files: Vec<File> = Vec::new();
    let mut total: u64 = 0;
    let mut budget = PATH_COMPARE_BUDGET;
    match (length_key, files_key) {
        (Some(length), None) => {
            let len = number(&doc, length)?;
            let path = Vec::from([name.clone()]);
            files.push(File {
                path,
                length: len,
                offset: 0,
            });
            total = len;
        }
        (None, Some(list_index)) => {
            let list = *doc.node(list_index).ok_or(Error::Type { at: list_index })?;
            if list.kind != Kind::List {
                return Err(Error::Type { at: list.start });
            }
            let mut i = list_index + 1;
            while i < list.next {
                let item = *doc.node(i).ok_or(Error::Type { at: i })?;
                if item.kind != Kind::Dictionary {
                    return Err(Error::Type { at: item.start });
                }
                if files.len() >= MAX_FILES {
                    return Err(Error::Limit { at: item.start });
                }
                let len = number(&doc, required(&doc, input, i, b"length")?)?;
                total = total
                    .checked_add(len)
                    .ok_or(Error::Invalid { at: item.start })?;
                let path_index = required(&doc, input, i, b"path")?;
                let path_node = *doc.node(path_index).ok_or(Error::Type { at: path_index })?;
                if path_node.kind != Kind::List {
                    return Err(Error::Type {
                        at: path_node.start,
                    });
                }
                let mut path = Vec::new();
                let mut j = path_index + 1;
                while j < path_node.next {
                    if path.len() >= MAX_PATH_COMPONENTS {
                        return Err(Error::Limit {
                            at: path_node.start,
                        });
                    }
                    path.push(component(&doc, input, j)?);
                    j = doc.node(j).ok_or(Error::Type { at: j })?.next;
                }
                if path.is_empty() {
                    return Err(Error::UnsafePath {
                        at: path_node.start,
                    });
                }
                let file = File {
                    path,
                    length: len,
                    offset: total - len,
                };
                for previous in &files {
                    if collides(previous, &file, &mut budget, item.start)? {
                        return Err(Error::Conflict { at: item.start });
                    }
                }
                files.push(file);
                i = item.next;
            }
            if files.is_empty() {
                return Err(Error::Invalid { at: list.start });
            }
        }
        _ => return Err(Error::Invalid { at: inode.start }),
    }
    if total.div_ceil(piece_length) != (pieces_len / PIECE_HASH_LEN) as u64 {
        return Err(Error::Invalid { at: pnode.start });
    }
    let pieces = doc.bytes(input, &pnode).to_vec();
    let announce = match find_key(&doc, input, 0, b"announce") {
        Some(index) => Some(text(&doc, input, index)?),
        None => None,
    };
    let info_span = Span {
        start: inode.start,
        end: inode.end,
    };
    let info_hash: [u8; PIECE_HASH_LEN] = Sha1::digest(info_span.slice(input)).into();
    Ok(Metainfo {
        name,
        announce,
        piece_length,
        pieces,
        total_length: total,
        files,
        multi_file,
        info_span,
        info_hash,
    })
}
