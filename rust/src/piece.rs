//! Bounded single-piece block assembly with SHA-1 verification.
//!
//! Mirrors `torrent.piece` in the Blood implementation: the same block size,
//! request lifecycle, outcome variants, and "verified bytes only" rule. Peer
//! identity, timeouts, and retries across peers belong to the caller.

use alloc::vec;
use alloc::vec::Vec;
use sha1::{Digest, Sha1};

/// Largest resident payload for one assembler, in bytes.
pub const MAX_PIECE_BYTES: u64 = 67_108_864;

/// The conventional BEP 3 request block size, 16 KiB.
pub const BLOCK_BYTES: u64 = 16_384;

/// One reserved block. Offsets are byte offsets within the piece.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    /// Offset of the block within the piece.
    pub offset: u64,
    /// Number of bytes to request; the final block is shorter.
    pub length: u64,
}

/// Outcome of offering bytes for a reserved block.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Submit {
    /// Bytes were stored for the reserved block.
    Accepted,
    /// Offset or length does not match any block boundary.
    InvalidRange,
    /// The block was never reserved, or its reservation was cancelled.
    NotRequested,
    /// The block was already stored.
    AlreadyReceived,
    /// The whole piece already passed verification.
    AlreadyVerified,
}

/// Outcome of hashing a piece.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verification {
    /// At least one block has not been received.
    Incomplete,
    /// The digest did not match; every block state was discarded.
    HashMismatch,
    /// The digest matched and the payload is now readable.
    Verified,
}

/// Per-block scheduling state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BlockState {
    Available,
    Requested,
    Received,
}

/// One bounded piece. Received bytes stay private until [`Piece::verify`].
#[derive(Clone, Debug)]
pub struct Piece {
    data: Vec<u8>,
    states: Vec<BlockState>,
    expected: [u8; 20],
    received: usize,
    verified: bool,
}

impl Piece {
    /// Creates an empty assembler, or `None` for a zero or oversized piece.
    ///
    /// Every allocation is bounded by [`MAX_PIECE_BYTES`] before it happens.
    #[must_use]
    pub fn new(length: u64, expected: [u8; 20]) -> Option<Self> {
        if length == 0 || length > MAX_PIECE_BYTES {
            return None;
        }
        let length = usize::try_from(length).ok()?;
        let blocks = length.div_ceil(usize::try_from(BLOCK_BYTES).ok()?);
        Some(Self {
            data: vec![0; length],
            states: vec![BlockState::Available; blocks],
            expected,
            received: 0,
            verified: false,
        })
    }

    /// Payload length in bytes.
    #[must_use]
    pub fn length(&self) -> u64 {
        u64::try_from(self.data.len()).unwrap_or(u64::MAX)
    }

    /// Number of blocks the piece is divided into.
    #[must_use]
    pub fn block_count(&self) -> u64 {
        u64::try_from(self.states.len()).unwrap_or(u64::MAX)
    }

    /// Number of blocks stored and awaiting verification.
    #[must_use]
    pub fn received_blocks(&self) -> u64 {
        u64::try_from(self.received).unwrap_or(u64::MAX)
    }

    /// Whether the payload currently passes its expected digest.
    #[must_use]
    pub fn is_verified(&self) -> bool {
        self.verified
    }

    /// Reserves the lowest available block, or `None` when none is available.
    ///
    /// The caller owns timeout and peer tracking and must [`cancel`] a failed
    /// reservation.
    ///
    /// [`cancel`]: Self::cancel
    pub fn next_request(&mut self) -> Option<Request> {
        if self.verified {
            return None;
        }
        let index = self
            .states
            .iter()
            .position(|state| *state == BlockState::Available)?;
        self.states[index] = BlockState::Requested;
        let offset = u64::try_from(index).ok()? * BLOCK_BYTES;
        Some(Request {
            offset,
            length: self.block_length(offset),
        })
    }

    /// Releases an outstanding reservation after a timeout or disconnect.
    ///
    /// Returns `false` when the request does not describe a reserved block.
    /// Received blocks are never released by cancellation.
    pub fn cancel(&mut self, request: Request) -> bool {
        if self.verified {
            return false;
        }
        let Some(index) = self.index_of(request.offset) else {
            return false;
        };
        if request.length != self.block_length(request.offset) {
            return false;
        }
        if self.states[index] != BlockState::Requested {
            return false;
        }
        self.states[index] = BlockState::Available;
        true
    }

    /// Stores exactly one reserved block. On any other outcome nothing changes.
    pub fn submit(&mut self, offset: u64, bytes: &[u8]) -> Submit {
        if self.verified {
            return Submit::AlreadyVerified;
        }
        let Some(index) = self.index_of(offset) else {
            return Submit::InvalidRange;
        };
        if bytes.len() != usize::try_from(self.block_length(offset)).unwrap_or(usize::MAX) {
            return Submit::InvalidRange;
        }
        match self.states[index] {
            BlockState::Received => return Submit::AlreadyReceived,
            BlockState::Available => return Submit::NotRequested,
            BlockState::Requested => (),
        }
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        let end = start.saturating_add(bytes.len());
        match self.data.get_mut(start..end) {
            Some(slot) => slot.copy_from_slice(bytes),
            None => return Submit::InvalidRange,
        }
        self.states[index] = BlockState::Received;
        self.received = self.received.saturating_add(1);
        Submit::Accepted
    }

    /// Hashes the piece once every block arrived.
    ///
    /// A mismatch discards every block state, so the caller must request the
    /// whole piece again. Unverified bytes are never exposed.
    pub fn verify(&mut self) -> Verification {
        if self.verified {
            return Verification::Verified;
        }
        if self.received != self.states.len() {
            return Verification::Incomplete;
        }
        let digest: [u8; 20] = Sha1::digest(&self.data).into();
        if digest != self.expected {
            self.states.fill(BlockState::Available);
            self.received = 0;
            return Verification::HashMismatch;
        }
        self.verified = true;
        Verification::Verified
    }

    /// Returns a copy of the payload only after successful verification.
    #[must_use]
    pub fn verified_copy(&self) -> Option<Vec<u8>> {
        self.verified.then(|| self.data.clone())
    }

    /// Rejects offsets that are not block aligned or lie outside the piece.
    fn index_of(&self, offset: u64) -> Option<usize> {
        if !offset.is_multiple_of(BLOCK_BYTES) {
            return None;
        }
        let index = usize::try_from(offset / BLOCK_BYTES).ok()?;
        (index < self.states.len()).then_some(index)
    }

    /// Length of the block starting at an accepted `offset`.
    fn block_length(&self, offset: u64) -> u64 {
        let remaining = self.length().saturating_sub(offset);
        remaining.min(BLOCK_BYTES)
    }
}
