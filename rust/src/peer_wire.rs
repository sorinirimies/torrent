//! BEP 3 peer-wire frames after the handshake, matching `torrent.peer_wire`.
//!
//! Decoding is incremental: [`decode`] reports incompleteness without
//! consuming bytes, rejects an oversized length prefix before waiting for the
//! body, and consumes exactly one frame.

use alloc::vec::Vec;

/// Largest payload worth copying for one message, before any policy limit.
pub const ABSOLUTE_MAX_FRAME: u32 = 1 << 24;

/// Why a frame could not be decoded or encoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A fixed-size message carried the wrong body length.
    InvalidLength,
    /// The length prefix exceeds the caller's limit.
    TooLarge,
    /// The message ID is not a standard BEP 3 message.
    Unknown {
        /// The unrecognized message ID.
        id: u8,
    },
}

/// One block request or cancellation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockRequest {
    /// Zero-based piece index.
    pub index: u32,
    /// Byte offset within the piece.
    pub begin: u32,
    /// Requested length in bytes.
    pub length: u32,
}

/// A standard BEP 3 message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Message<'a> {
    /// Zero-length frame, not a message ID.
    KeepAlive,
    /// Stop sending until unchoked.
    Choke,
    /// Send requests.
    Unchoke,
    /// Ready to download.
    Interested,
    /// No longer downloading.
    NotInterested,
    /// Announcing a completed piece.
    Have {
        /// Zero-based piece index.
        index: u32,
    },
    /// Complete piece availability, borrowed from the input when decoding.
    Bitfield(&'a [u8]),
    /// Requesting one block.
    Request(BlockRequest),
    /// Delivering one block.
    Piece {
        /// Zero-based piece index.
        index: u32,
        /// Byte offset within the piece.
        begin: u32,
        /// Block bytes, borrowed from the input when decoding.
        block: &'a [u8],
    },
    /// Withdrawing a request.
    Cancel(BlockRequest),
}

/// Result of inspecting buffered stream bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decode<'a> {
    /// Keep the bytes and retry when more arrive.
    NeedMore,
    /// The frame is malformed or unsupported.
    Invalid(Error),
    /// One frame with the number of stream bytes it occupied.
    Ready {
        /// The decoded message, borrowing input for variable payloads.
        message: Message<'a>,
        /// Stream bytes occupied by this frame, including its prefix.
        consumed: usize,
    },
}

/// Decodes one frame from a possibly incomplete stream.
///
/// `max_frame_len` limits the body length, excluding the four-byte prefix.
#[must_use]
pub fn decode(input: &[u8], max_frame_len: u32) -> Decode<'_> {
    let Some(prefix) = input.first_chunk::<4>() else {
        return Decode::NeedMore;
    };
    let length = u32::from_be_bytes(*prefix);
    if length > max_frame_len {
        return Decode::Invalid(Error::TooLarge);
    }
    if length == 0 {
        return Decode::Ready {
            message: Message::KeepAlive,
            consumed: 4,
        };
    }
    let Some(&id) = input.get(4) else {
        return Decode::NeedMore;
    };
    if let Some(reason) = validate(id, length) {
        return Decode::Invalid(reason);
    }
    let consumed = 4 + usize::try_from(length).unwrap_or(usize::MAX);
    let Some(body) = input.get(5..consumed) else {
        return Decode::NeedMore;
    };
    let message = match id {
        0 => Message::Choke,
        1 => Message::Unchoke,
        2 => Message::Interested,
        3 => Message::NotInterested,
        4 => Message::Have {
            index: word(body, 0),
        },
        5 => Message::Bitfield(body),
        6 => Message::Request(request(body)),
        7 => Message::Piece {
            index: word(body, 0),
            begin: word(body, 4),
            block: body.get(8..).unwrap_or_default(),
        },
        8 => Message::Cancel(request(body)),
        _ => return Decode::Invalid(Error::Unknown { id }),
    };
    Decode::Ready { message, consumed }
}

fn validate(id: u8, length: u32) -> Option<Error> {
    let expected = match id {
        0..=3 => Some(1),
        4 => Some(5),
        6 | 8 => Some(13),
        5 | 7 => None,
        _ => return Some(Error::Unknown { id }),
    };
    match expected {
        Some(value) if length != value => Some(Error::InvalidLength),
        _ if id == 7 && length < 9 => Some(Error::InvalidLength),
        _ => None,
    }
}

fn word(body: &[u8], at: usize) -> u32 {
    body.get(at..at + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map_or(0, u32::from_be_bytes)
}

fn request(body: &[u8]) -> BlockRequest {
    BlockRequest {
        index: word(body, 0),
        begin: word(body, 4),
        length: word(body, 8),
    }
}

/// Encodes one message, using the same body limit as decoding.
///
/// # Errors
///
/// Returns [`Error::TooLarge`] when the framed body would exceed `max_frame_len`.
pub fn encode(message: &Message<'_>, max_frame_len: u32) -> Result<Vec<u8>, Error> {
    let body: u32 = match message {
        Message::KeepAlive => 0,
        Message::Choke | Message::Unchoke | Message::Interested | Message::NotInterested => 1,
        Message::Have { .. } => 5,
        Message::Bitfield(bits) => framed(bits.len(), 1)?,
        Message::Request(_) | Message::Cancel(_) => 13,
        Message::Piece { block, .. } => framed(block.len(), 9)?,
    };
    if body > max_frame_len {
        return Err(Error::TooLarge);
    }
    let mut out = Vec::with_capacity(body as usize + 4);
    out.extend_from_slice(&body.to_be_bytes());
    match message {
        Message::KeepAlive => {}
        Message::Choke => out.push(0),
        Message::Unchoke => out.push(1),
        Message::Interested => out.push(2),
        Message::NotInterested => out.push(3),
        Message::Have { index } => {
            out.push(4);
            out.extend_from_slice(&index.to_be_bytes());
        }
        Message::Bitfield(bits) => {
            out.push(5);
            out.extend_from_slice(bits);
        }
        Message::Request(request) => {
            out.push(6);
            push_request(&mut out, *request);
        }
        Message::Piece {
            index,
            begin,
            block,
        } => {
            out.push(7);
            out.extend_from_slice(&index.to_be_bytes());
            out.extend_from_slice(&begin.to_be_bytes());
            out.extend_from_slice(block);
        }
        Message::Cancel(request) => {
            out.push(8);
            push_request(&mut out, *request);
        }
    }
    Ok(out)
}

fn framed(payload: usize, overhead: u32) -> Result<u32, Error> {
    u32::try_from(payload)
        .ok()
        .and_then(|len| len.checked_add(overhead))
        .ok_or(Error::TooLarge)
}

fn push_request(out: &mut Vec<u8>, request: BlockRequest) {
    out.extend_from_slice(&request.index.to_be_bytes());
    out.extend_from_slice(&request.begin.to_be_bytes());
    out.extend_from_slice(&request.length.to_be_bytes());
}
