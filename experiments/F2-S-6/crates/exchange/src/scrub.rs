//! The response scrub of ADR 0020 (amendment of 2026-12-22) and the cut rule of ADR 0057.
//!
//! Two texts are searched in every reply: the secret value, and the whole injected header line. Each
//! is searched in the 11 spellings of [`SPELLINGS`]. All matches are found on the bytes as received,
//! and only then are bytes replaced, so one replacement cannot hide another match.
//!
//! The search is not constant time, which ADR 0020 states as a limit. Its time grows linearly with
//! the length of the reply, for a value that repeats itself too:
//!
//! - A spelling with one form for the whole text is searched with the Knuth-Morris-Pratt algorithm.
//!   Time O(n) for n reply bytes, space O(m) for m pattern bytes.
//! - A spelling that may change from byte to byte is searched with a bit-parallel automaton that
//!   keeps one bit per byte of the text. Time O(n * m / 64), space O(256 * m / 8) bytes.

use std::io;

use spike_sys::SecretBuffer;
use zeroize::Zeroizing;

use crate::request::Injected;

/// What stands in the reply in place of a found secret.
pub const MARKER: &[u8] = b"[hidden]";

const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const LOWER_HEX: &[u8; 16] = b"0123456789abcdef";
const UPPER_HEX: &[u8; 16] = b"0123456789ABCDEF";

/// One way in which a reply can spell a text.
#[derive(Clone, Copy)]
enum Spelling {
    Raw,
    Hex(&'static [u8; 16]),
    /// Base64 of the text after `offset` other bytes, 0 to 2.
    Base64 {
        alphabet: &'static [u8; 64],
        offset: usize,
    },
    /// Each byte as itself or as `%` and two hex digits, a space also as `+`.
    Percent,
    /// Each byte as itself or as `\u00` and two hex digits, some also as a short escape.
    Json,
}

/// The one table of spellings.
const SPELLINGS: [Spelling; 11] = [
    Spelling::Raw,
    Spelling::Hex(LOWER_HEX),
    Spelling::Hex(UPPER_HEX),
    Spelling::Base64 {
        alphabet: STANDARD,
        offset: 0,
    },
    Spelling::Base64 {
        alphabet: STANDARD,
        offset: 1,
    },
    Spelling::Base64 {
        alphabet: STANDARD,
        offset: 2,
    },
    Spelling::Base64 {
        alphabet: URL_SAFE,
        offset: 0,
    },
    Spelling::Base64 {
        alphabet: URL_SAFE,
        offset: 1,
    },
    Spelling::Base64 {
        alphabet: URL_SAFE,
        offset: 2,
    },
    Spelling::Percent,
    Spelling::Json,
];

/// The search tables of one injected header. They hold the secret value in several forms.
pub struct Scrubber {
    fixed: Vec<Fixed>,
    mixed: Vec<Mixed>,
}

impl Scrubber {
    /// Builds the tables for the value and for the whole header line.
    ///
    /// # Errors
    ///
    /// Returns the system error when a secret buffer cannot be locked, and `InvalidInput` for an
    /// empty value.
    pub fn new(injected: &Injected<'_>) -> io::Result<Self> {
        let line_len = injected.line_len().ok_or(io::ErrorKind::InvalidInput)?;
        let mut line = SecretBuffer::new(line_len)?;
        let mut rest = line.bytes_mut();
        for part in injected.line_parts() {
            io::Write::write_all(&mut rest, part)?;
        }
        let mut scrubber = Self {
            fixed: Vec::new(),
            mixed: Vec::new(),
        };
        for text in [injected.value, line.bytes()] {
            for spelling in SPELLINGS {
                match spelling {
                    Spelling::Percent | Spelling::Json => {}
                    _ => scrubber.fixed.extend(Fixed::new(text, spelling)?),
                }
            }
            scrubber.mixed.push(Mixed::new(text)?);
        }
        Ok(scrubber)
    }

    /// Wipes every table. A search after that finds nothing.
    pub fn wipe(&mut self) {
        for fixed in &mut self.fixed {
            fixed.pattern.wipe();
            fixed.fallback.wipe();
        }
        for mixed in &mut self.mixed {
            mixed.masks.wipe();
        }
    }

    /// Finds every byte of `bytes` that must be replaced.
    pub fn find(&self, bytes: &[u8]) -> Marks {
        let mut marks = Marks(vec![false; bytes.len()]);
        for fixed in &self.fixed {
            fixed.mark(bytes, &mut marks);
        }
        for mixed in &self.mixed {
            for spelling in SPELLINGS {
                if matches!(spelling, Spelling::Percent | Spelling::Json) {
                    mixed.mark(bytes, spelling, &mut marks);
                }
            }
        }
        marks
    }
}

/// One flag for each byte of a searched text: true when the byte must be replaced.
pub struct Marks(Vec<bool>);

impl Marks {
    /// Says whether any byte is marked.
    pub fn any(&self) -> bool {
        self.0.contains(&true)
    }

    /// Says whether any of the first `len` bytes is marked.
    pub fn any_before(&self, len: usize) -> bool {
        self.0.iter().take(len).any(|&marked| marked)
    }

    /// Copies `bytes` without its first `skip` bytes, with one [`MARKER`] for each marked stretch.
    ///
    /// `bytes` is the text that was searched, or its start. Stops once the copy is longer than `cap`,
    /// so the result has at most `cap` bytes and one marker more.
    pub fn replace(&self, bytes: &[u8], skip: usize, cap: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let mut in_stretch = false;
        for (&byte, &marked) in bytes.iter().zip(&self.0).skip(skip) {
            if out.len() > cap {
                break;
            }
            if !marked {
                out.push(byte);
            } else if !in_stretch {
                out.extend_from_slice(MARKER);
            }
            in_stretch = marked;
        }
        out
    }

    fn set(&mut self, start: usize, end: usize) {
        let end = end.min(self.0.len());
        if let Some(stretch) = self.0.get_mut(start..end) {
            stretch.fill(true);
        }
    }
}

/// A spelling with one form for the whole text.
struct Fixed {
    pattern: SecretBuffer,
    /// For each prefix of the pattern, the length of its longest proper prefix that is also its
    /// suffix, as two bytes. It shows how the value repeats, so it is held like the value.
    fallback: SecretBuffer,
    /// A Base64 character before the match also holds bits of the text.
    before: bool,
    /// A Base64 character after the match also holds bits of the text.
    after: bool,
    /// Padding after the match belongs to it.
    padded: bool,
}

/// Most `=` characters that end a Base64 text.
const PADDING_CAP: usize = 2;

impl Fixed {
    /// `None` when the text alone fixes no character of the form.
    fn new(text: &[u8], spelling: Spelling) -> io::Result<Option<Self>> {
        let (pattern, before, after, padded) = match spelling {
            Spelling::Hex(digits) => {
                let len = text
                    .len()
                    .checked_mul(2)
                    .ok_or(io::ErrorKind::InvalidInput)?;
                let mut pattern = SecretBuffer::new(len)?;
                for (pair, &byte) in pattern
                    .bytes_mut()
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(text)
                {
                    pair.copy_from_slice(&[
                        pick(digits, u32::from(byte >> 4)),
                        pick(digits, u32::from(byte & 15)),
                    ]);
                }
                (pattern, false, false, false)
            }
            Spelling::Base64 { alphabet, offset } => {
                let total = text
                    .len()
                    .checked_add(offset)
                    .ok_or(io::ErrorKind::InvalidInput)?;
                // Characters before `first` hold bits of the bytes before the text.
                let first = if offset == 0 {
                    0
                } else {
                    offset.saturating_add(1)
                };
                let last = total.checked_mul(4).ok_or(io::ErrorKind::InvalidInput)? / 3;
                let Some(len) = last.checked_sub(first).filter(|&len| len > 0) else {
                    return Ok(None);
                };
                let mut pattern = SecretBuffer::new(len)?;
                let mut bytes = std::iter::repeat_n(&0, offset).chain(text);
                let mut index: usize = 0;
                let mut out = pattern.bytes_mut().iter_mut();
                while let Some(&byte) = bytes.next() {
                    let mut group = u32::from(byte) << 16;
                    group |= bytes.next().map_or(0, |&byte| u32::from(byte) << 8);
                    group |= bytes.next().map_or(0, |&byte| u32::from(byte));
                    for shift in [18, 12, 6, 0] {
                        if index >= first
                            && let Some(slot) = out.next()
                        {
                            *slot = pick(alphabet, (group >> shift) & 63);
                        }
                        index = index.saturating_add(1);
                    }
                }
                (pattern, offset != 0, total % 3 != 0, true)
            }
            Spelling::Raw | Spelling::Percent | Spelling::Json => {
                let mut pattern = SecretBuffer::new(text.len())?;
                pattern.bytes_mut().copy_from_slice(text);
                (pattern, false, false, false)
            }
        };
        let fallback = fallback_table(pattern.bytes())?;
        Ok(Some(Self {
            pattern,
            fallback,
            before,
            after,
            padded,
        }))
    }

    fn mark(&self, bytes: &[u8], marks: &mut Marks) {
        let pattern = self.pattern.bytes();
        let mut matched = 0;
        // Overlapping matches mark each byte once, which keeps the time linear.
        let mut covered = 0;
        for (index, &byte) in bytes.iter().enumerate() {
            matched = advance(pattern, self.fallback.bytes(), matched, byte);
            if matched != pattern.len() || pattern.is_empty() {
                continue;
            }
            let end = index.saturating_add(1);
            let start = end
                .saturating_sub(pattern.len())
                .saturating_sub(usize::from(self.before));
            let mut stop = end.saturating_add(usize::from(self.after));
            if self.padded {
                let following = bytes.get(stop..).unwrap_or_default().iter();
                stop = stop.saturating_add(
                    following
                        .take(PADDING_CAP)
                        .take_while(|&&byte| byte == b'=')
                        .count(),
                );
            }
            marks.set(start.max(covered), stop);
            covered = end;
            matched = entry(self.fallback.bytes(), matched);
        }
    }
}

fn pick(alphabet: &[u8], index: u32) -> u8 {
    usize::try_from(index)
        .ok()
        .and_then(|index| alphabet.get(index))
        .copied()
        .unwrap_or_default()
}

/// The entry for the prefix of `len` bytes. 0 for the empty prefix.
fn entry(table: &[u8], len: usize) -> usize {
    let index = len.checked_sub(1).and_then(|index| index.checked_mul(2));
    index
        .and_then(|index| table.get(index..)?.first_chunk())
        .map_or(0, |&pair| usize::from(u16::from_le_bytes(pair)))
}

/// One step of the search: the length of the longest pattern prefix that ends with `byte`.
fn advance(pattern: &[u8], table: &[u8], mut matched: usize, byte: u8) -> usize {
    while matched > 0 && pattern.get(matched) != Some(&byte) {
        matched = entry(table, matched);
    }
    if pattern.get(matched) == Some(&byte) {
        matched.saturating_add(1)
    } else {
        0
    }
}

fn fallback_table(pattern: &[u8]) -> io::Result<SecretBuffer> {
    let len = pattern
        .len()
        .checked_mul(2)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut table = SecretBuffer::new(len)?;
    let mut matched = 0;
    for (index, &byte) in pattern.iter().enumerate().skip(1) {
        matched = advance(pattern, table.bytes(), matched, byte);
        let value = u16::try_from(matched).map_err(|_| io::ErrorKind::InvalidInput)?;
        let slot = index
            .checked_mul(2)
            .and_then(|at| table.bytes_mut().get_mut(at..)?.first_chunk_mut());
        *slot.ok_or(io::ErrorKind::InvalidInput)? = value.to_le_bytes();
    }
    Ok(table)
}

/// Longest reading of one byte, `\u00` and two digits, and one more for the state before it.
const STATES: usize = 7;
const WORD_BITS: usize = 64;
const WORD_BYTES: usize = 8;

/// A text whose bytes may each be spelled in a different way.
struct Mixed {
    /// For each of the 256 byte values a row of bits: bit j is set when byte j of the text has that
    /// value.
    masks: SecretBuffer,
    /// Length of the text.
    len: usize,
}

impl Mixed {
    fn new(text: &[u8]) -> io::Result<Self> {
        let row = text.len().div_ceil(WORD_BITS).saturating_mul(WORD_BYTES);
        let mut masks =
            SecretBuffer::new(row.checked_mul(256).ok_or(io::ErrorKind::InvalidInput)?)?;
        for (index, &byte) in text.iter().enumerate() {
            let at = usize::from(byte)
                .saturating_mul(row)
                .saturating_add(index / 8);
            if let Some(bits) = masks.bytes_mut().get_mut(at) {
                *bits |= 1 << (index % 8);
            }
        }
        Ok(Self {
            masks,
            len: text.len(),
        })
    }

    fn words(&self) -> usize {
        self.len.div_ceil(WORD_BITS)
    }

    /// The row of `byte` as words. Bit j of the text is bit j % 64 of word j / 64.
    fn row(&self, byte: u8) -> impl Iterator<Item = u64> {
        let row = self.words().saturating_mul(WORD_BYTES);
        let start = usize::from(byte).saturating_mul(row);
        let bytes = self.masks.bytes().get(start..).unwrap_or_default();
        let words = bytes.as_chunks::<WORD_BYTES>().0.iter().take(self.words());
        words.map(|word| u64::from_le_bytes(*word))
    }

    /// Marks every match. The first pass finds where matches end, the second goes back from each end
    /// over the readings that lead to it.
    ///
    /// Where one stretch can be read in two ways, for a value that itself holds text like `%41`, the
    /// second pass can mark a few bytes beside a match. It never leaves out a byte of a match.
    fn mark(&self, bytes: &[u8], spelling: Spelling, marks: &mut Marks) {
        let words = self.words();
        let last_bit = 1_u64 << (self.len.saturating_sub(1) % WORD_BITS);
        let mut ends = Vec::new();

        // Bit j of the state at a position: bytes 0 to j of the text are read and end there.
        let mut states = StateRing::new(words);
        for end in 1..=bytes.len() {
            states.clear(end);
            for (len, byte) in readings(bytes, end, spelling) {
                states.combine(end.saturating_sub(len), end, |from, to| {
                    let mut carry = 1;
                    for ((from, to), mask) in from.iter().zip(to).zip(self.row(byte)) {
                        *to |= ((from << 1) | carry) & mask;
                        carry = from >> 63;
                    }
                });
            }
            if states.last_word(end) & last_bit != 0 {
                ends.push(end);
            }
        }

        // Bit j of the state at a position: byte j of the text is still to be read, ending there.
        let mut states = StateRing::new(words);
        for end in (1..=bytes.len()).rev() {
            if ends.pop_if(|last| *last == end).is_some() {
                states.set_last_word(end, last_bit);
            }
            for (len, byte) in readings(bytes, end, spelling) {
                let start = end.saturating_sub(len);
                let mut used = false;
                states.combine(end, start, |from, to| {
                    let mut previous: Option<&mut u64> = None;
                    for ((from, to), mask) in from.iter().zip(to).zip(self.row(byte)) {
                        let read = from & mask;
                        used |= read != 0;
                        if let Some(previous) = previous {
                            *previous |= read << 63;
                        }
                        *to |= read >> 1;
                        previous = Some(to);
                    }
                });
                if used {
                    marks.set(start, end);
                }
            }
            states.clear(end);
        }
    }
}

/// The states at the last [`STATES`] positions.
struct StateRing {
    slots: [Zeroizing<Vec<u64>>; STATES],
}

impl StateRing {
    fn new(words: usize) -> Self {
        Self {
            slots: std::array::from_fn(|_| Zeroizing::new(vec![0; words])),
        }
    }

    fn clear(&mut self, position: usize) {
        if let Some(slot) = self.slots.get_mut(position % STATES) {
            slot.fill(0);
        }
    }

    fn last_word(&self, position: usize) -> u64 {
        let slot = self.slots.get(position % STATES);
        slot.and_then(|slot| slot.last())
            .copied()
            .unwrap_or_default()
    }

    fn set_last_word(&mut self, position: usize, bits: u64) {
        let slot = self.slots.get_mut(position % STATES);
        if let Some(word) = slot.and_then(|slot| slot.last_mut()) {
            *word |= bits;
        }
    }

    /// Hands out the states at two positions that are at most six apart.
    fn combine(&mut self, from: usize, to: usize, step: impl FnOnce(&[u64], &mut [u64])) {
        if let Ok([from, to]) = self.slots.get_disjoint_mut([from % STATES, to % STATES]) {
            step(from, to);
        }
    }
}

/// The readings of one text byte that end before position `end`: their length and the byte.
fn readings(text: &[u8], end: usize, spelling: Spelling) -> impl Iterator<Item = (usize, u8)> {
    let read = text.get(..end).unwrap_or_default();
    let own = read.last().copied();
    let (short, long) = match (spelling, read) {
        (Spelling::Percent, [.., b'%', high, low]) => {
            (None, hex_byte(*high, *low).map(|byte| (3, byte)))
        }
        (Spelling::Json, [.., b'\\', b'u', b'0', b'0', high, low]) => {
            (None, hex_byte(*high, *low).map(|byte| (6, byte)))
        }
        (Spelling::Json, [.., b'\\', b't']) => (Some((2, b'\t')), None),
        (Spelling::Json, [.., b'\\', last @ (b'"' | b'\\' | b'/')]) => (Some((2, *last)), None),
        _ => (None, None),
    };
    let space = (matches!(spelling, Spelling::Percent) && own == Some(b'+')).then_some((1, b' '));
    [own.map(|byte| (1, byte)), space, short, long]
        .into_iter()
        .flatten()
}

fn hex_byte(high: u8, low: u8) -> Option<u8> {
    let digit = |byte: u8| {
        char::from(byte)
            .to_digit(16)
            .and_then(|value| u8::try_from(value).ok())
    };
    Some((digit(high)? << 4) | digit(low)?)
}
