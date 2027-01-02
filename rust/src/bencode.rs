//! Bounded canonical bencode (BEP 3), matching `torrent.bencode` in `torrent-blood`.
//!
//! Parsing returns a preorder arena of [`Node`]s whose byte spans refer to the
//! caller's input, so retain that input alongside the [`Document`].

use alloc::vec::Vec;

/// Inclusive resource bounds applied before allocation or copying.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Largest accepted input, in bytes.
    pub max_bytes: usize,
    /// Largest number of arena nodes, including the root.
    pub max_nodes: usize,
    /// Largest container nesting; the root container has depth 1.
    pub max_depth: usize,
    /// Largest accepted byte string, in bytes.
    pub max_string: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 8_388_608,
            max_nodes: 100_000,
            max_depth: 64,
            max_string: 8_388_608,
        }
    }
}

/// Hard cap on container nesting, independent of [`Limits::max_depth`].
pub const ABSOLUTE_MAX_DEPTH: usize = 128;

/// What a node holds. Dictionary keys are [`Kind::Bytes`] nodes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Signed 64-bit integer.
    Integer,
    /// Byte string; payload bytes may be arbitrary, not only UTF-8.
    Bytes,
    /// List of values.
    List,
    /// Dictionary of byte-string key / value pairs in canonical order.
    Dictionary,
}

/// One value in the arena.
///
/// `next` is the arena index just past this node's whole subtree, so callers
/// skip a value without recursion. A dictionary's children alternate key and
/// value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Node {
    /// Kind of value.
    pub kind: Kind,
    /// Start of the whole encoding.
    pub start: usize,
    /// End of the whole encoding (exclusive).
    pub end: usize,
    /// Start of the payload (integers: digits, strings: bytes, containers: first child).
    pub payload_start: usize,
    /// End of the payload (exclusive).
    pub payload_end: usize,
    /// First arena index after this subtree.
    pub next: usize,
    /// Value of an [`Kind::Integer`] node; `0` otherwise.
    pub integer: i64,
}

/// Why parsing or container encoding failed. `at` is the offending input offset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Not bencode.
    Invalid {
        /// Offset of the offending byte.
        at: usize,
    },
    /// Valid bencode that violates canonical encoding rules.
    NonCanonical {
        /// Offset of the offending byte.
        at: usize,
    },
    /// An input, node, depth or string limit was exceeded.
    Limit {
        /// Offset where the limit was detected.
        at: usize,
    },
    /// A length or integer does not fit its type.
    Overflow {
        /// Offset where overflow was detected.
        at: usize,
    },
    /// Bytes remain after the first value.
    Trailing {
        /// Offset of the first unconsumed byte.
        at: usize,
    },
}

/// Parsed arena. Node 0 is the root value.
#[derive(Clone, Debug)]
pub struct Document {
    nodes: Vec<Node>,
}

impl Document {
    /// Every node in preorder.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The root node, absent only for an arena no parse can produce.
    #[must_use]
    pub fn root(&self) -> Option<&Node> {
        self.nodes.first()
    }

    /// Node at `index`.
    #[must_use]
    pub fn node(&self, index: usize) -> Option<&Node> {
        self.nodes.get(index)
    }

    /// Payload bytes of `node` from `input`.
    #[must_use]
    pub fn bytes<'a>(&self, input: &'a [u8], node: &Node) -> &'a [u8] {
        input
            .get(node.payload_start..node.payload_end)
            .unwrap_or_default()
    }
}

struct Parser<'a> {
    input: &'a [u8],
    limits: Limits,
    at: usize,
    nodes: Vec<Node>,
}

/// Parses exactly one canonical value. Integers outside `i64` are rejected.
pub fn parse(input: &[u8], limits: Limits) -> Result<Document, Error> {
    if input.len() > limits.max_bytes {
        return Err(Error::Limit { at: 0 });
    }
    let mut parser = Parser {
        input,
        limits,
        at: 0,
        nodes: Vec::new(),
    };
    parser.value(0)?;
    if parser.at != input.len() {
        return Err(Error::Trailing { at: parser.at });
    }
    Ok(Document {
        nodes: parser.nodes,
    })
}

impl<'a> Parser<'a> {
    fn byte(&self, at: usize) -> Option<u8> {
        self.input.get(at).copied()
    }

    fn value(&mut self, depth: usize) -> Result<(), Error> {
        let start = self.at;
        let Some(marker) = self.byte(start) else {
            return Err(Error::Invalid { at: start });
        };
        if self.nodes.len() >= self.limits.max_nodes {
            return Err(Error::Limit { at: start });
        }
        match marker {
            b'i' => self.integer(start),
            b'0'..=b'9' => self.bytes(start),
            b'l' | b'd' => self.container(start, depth, marker),
            _ => Err(Error::Invalid { at: start }),
        }
    }

    fn push(&mut self, node: Node) {
        self.nodes.push(node);
    }

    fn integer(&mut self, start: usize) -> Result<(), Error> {
        let mut at = start + 1;
        let negative = self.byte(at) == Some(b'-');
        if negative {
            at += 1;
        }
        let digits = at;
        if !self.byte(digits).is_some_and(|b| b.is_ascii_digit()) {
            return Err(Error::Invalid { at: digits });
        }
        let limit: u64 = if negative {
            1u64 << 63
        } else {
            i64::MAX as u64
        };
        let mut magnitude: u64 = 0;
        while let Some(digit) = self.byte(at).filter(u8::is_ascii_digit) {
            let digit = u64::from(digit - b'0');
            if magnitude > (limit - digit) / 10 {
                return Err(Error::Overflow { at });
            }
            magnitude = magnitude * 10 + digit;
            at += 1;
        }
        if at - digits > 1 && self.byte(digits) == Some(b'0') {
            return Err(Error::NonCanonical { at: digits });
        }
        if negative && magnitude == 0 {
            return Err(Error::NonCanonical { at: digits });
        }
        if self.byte(at) != Some(b'e') {
            return Err(Error::Invalid { at });
        }
        let end_digits = at;
        let integer = if negative {
            i64::try_from(magnitude).map_or(i64::MIN, |value| -value)
        } else {
            i64::try_from(magnitude).map_err(|_| Error::Overflow { at })?
        };
        self.at = at + 1;
        let index = self.nodes.len();
        self.push(Node {
            kind: Kind::Integer,
            start,
            end: self.at,
            payload_start: start + 1,
            payload_end: end_digits,
            next: index + 1,
            integer,
        });
        Ok(())
    }

    fn bytes(&mut self, start: usize) -> Result<(), Error> {
        let mut at = start;
        let mut length: usize = 0;
        while let Some(digit) = self.byte(at).filter(u8::is_ascii_digit) {
            let digit = usize::from(digit - b'0');
            length = length
                .checked_mul(10)
                .and_then(|n| n.checked_add(digit))
                .ok_or(Error::Overflow { at })?;
            at += 1;
        }
        if at - start > 1 && self.byte(start) == Some(b'0') {
            return Err(Error::NonCanonical { at: start });
        }
        if self.byte(at) != Some(b':') {
            return Err(Error::Invalid { at });
        }
        at += 1;
        if length > self.limits.max_string {
            return Err(Error::Limit { at: start });
        }
        let end = at
            .checked_add(length)
            .filter(|end| *end <= self.input.len())
            .ok_or(Error::Invalid { at })?;
        self.at = end;
        let index = self.nodes.len();
        self.push(Node {
            kind: Kind::Bytes,
            start,
            end,
            payload_start: at,
            payload_end: end,
            next: index + 1,
            integer: 0,
        });
        Ok(())
    }

    fn container(&mut self, start: usize, depth: usize, marker: u8) -> Result<(), Error> {
        if depth >= self.limits.max_depth || depth >= ABSOLUTE_MAX_DEPTH {
            return Err(Error::Limit { at: start });
        }
        let dictionary = marker == b'd';
        let kind = if dictionary {
            Kind::Dictionary
        } else {
            Kind::List
        };
        self.at = start + 1;
        let index = self.nodes.len();
        self.push(Node {
            kind,
            start,
            end: 0,
            payload_start: start + 1,
            payload_end: 0,
            next: 0,
            integer: 0,
        });
        let mut previous: Option<(usize, usize)> = None;
        while self.byte(self.at).is_some_and(|b| b != b'e') {
            if dictionary {
                let key_at = self.at;
                self.value(depth + 1)?;
                let key = self
                    .nodes
                    .last()
                    .copied()
                    .ok_or(Error::Invalid { at: key_at })?;
                if key.kind != Kind::Bytes {
                    return Err(Error::Invalid { at: key_at });
                }
                if let Some((previous_start, previous_end)) = previous {
                    let previous_key = self
                        .input
                        .get(previous_start..previous_end)
                        .ok_or(Error::Invalid { at: key_at })?;
                    let new_key = self
                        .input
                        .get(key.payload_start..key.payload_end)
                        .ok_or(Error::Invalid { at: key_at })?;
                    if previous_key.cmp(new_key) != core::cmp::Ordering::Less {
                        return Err(Error::NonCanonical { at: key_at });
                    }
                }
                previous = Some((key.payload_start, key.payload_end));
                if self.byte(self.at).is_none_or(|b| b == b'e') {
                    return Err(Error::Invalid { at: self.at });
                }
            }
            self.value(depth + 1)?;
        }
        if self.byte(self.at) != Some(b'e') {
            return Err(Error::Invalid { at: self.at });
        }
        let payload_end = self.at;
        self.at += 1;
        let next = self.nodes.len();
        let node = self
            .nodes
            .get_mut(index)
            .ok_or(Error::Invalid { at: start })?;
        node.end = self.at;
        node.payload_end = payload_end;
        node.next = next;
        Ok(())
    }
}

/// Appends one canonical integer.
pub fn encode_integer(out: &mut Vec<u8>, value: i64) {
    out.push(b'i');
    out.extend_from_slice(&itoa(value));
    out.push(b'e');
}

fn itoa(value: i64) -> Vec<u8> {
    let mut digits = Vec::new();
    let negative = value < 0;
    let mut magnitude = value.unsigned_abs();
    loop {
        digits.push(b'0' + (magnitude % 10) as u8);
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    if negative {
        digits.push(b'-');
    }
    digits.reverse();
    digits
}

/// Appends one canonical byte string, which need not be UTF-8.
pub fn encode_bytes(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&itoa_len(value.len()));
    out.push(b':');
    out.extend_from_slice(value);
}

fn itoa_len(length: usize) -> Vec<u8> {
    let mut digits = Vec::new();
    let mut remaining = length;
    loop {
        digits.push(b'0' + (remaining % 10) as u8);
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    digits.reverse();
    digits
}

/// Wraps concatenated canonical children as a list, validating the result.
///
/// # Errors
///
/// Returns the parse error for invalid children, a violated limit, or bytes that
/// remain after the last child.
pub fn encode_list(children: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    encode_container(children, limits, b'l')
}

/// Wraps key/value encodings as a dictionary in strictly increasing byte order.
///
/// # Errors
///
/// Returns the parse error for invalid entries, unordered or duplicate keys, a
/// violated limit, or a trailing key without a value.
pub fn encode_dictionary(entries: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    encode_container(entries, limits, b'd')
}

fn encode_container(body: &[u8], limits: Limits, marker: u8) -> Result<Vec<u8>, Error> {
    if limits.max_bytes < 2 || body.len() > limits.max_bytes - 2 {
        return Err(Error::Limit { at: 0 });
    }
    let mut out = Vec::with_capacity(body.len() + 2);
    out.push(marker);
    out.extend_from_slice(body);
    out.push(b'e');
    parse(&out, limits)?;
    Ok(out)
}
