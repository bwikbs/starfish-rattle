//! Brotli decompression, written from RFC 7932.

mod dictionary;
mod prefix;

use dictionary::{ASCII_CONTEXTS, TRANSFORMS, WORDS};
use prefix::{Code, Codes};

/// The most entries in tables of codes and in context maps that a stream may make, with a quarter of the symbols that
/// its codes go through: `MIN_ENTRIES` and `ENTRIES_PER_BYTE` for each byte that it may give, up to `MAX_ENTRIES`. Else
/// blocks that give next to nothing could take very long, also in many small streams. Node's encoder needs up to 14.4
/// million for 16 MB, at quality 0 and a window of 10 bits, 9,530 for up to 10 KB, and less than one a byte above that.
const MAX_ENTRIES: usize = 1 << 25;
const MIN_ENTRIES: usize = 1 << 17;
const ENTRIES_PER_BYTE: usize = 3;

/// Where the block count symbols start and how many extra bits they have (section 6).
const BLOCK_COUNTS: [(u16, u8); 26] = [
    (1, 2), (5, 2), (9, 2), (13, 2), (17, 3), (25, 3), (33, 3), (41, 3), (49, 4), (65, 4), (81, 4), (97, 4), (113, 5),
    (145, 5), (177, 5), (209, 5), (241, 6), (305, 6), (369, 7), (497, 8), (753, 9), (1265, 10), (2289, 11),
    (4337, 12), (8433, 13), (16625, 24),
];

/// The same for the insert and the copy lengths (section 5).
const INSERTS: [(u16, u8); 24] = [
    (0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 1), (8, 1), (10, 2), (14, 2), (18, 3), (26, 3), (34, 4),
    (50, 4), (66, 5), (98, 5), (130, 6), (194, 7), (322, 8), (578, 9), (1090, 10), (2114, 12), (6210, 14), (22594, 24),
];
const COPIES: [(u16, u8); 24] = [
    (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 1), (12, 1), (14, 2), (18, 2), (22, 3),
    (30, 3), (38, 4), (54, 4), (70, 5), (102, 5), (134, 6), (198, 7), (326, 8), (582, 9), (1094, 10), (2118, 24),
];

/// Where in `INSERTS` and `COPIES` each 64 insert-and-copy symbols start.
const CELLS: [(usize, usize); 11] =
    [(0, 0), (0, 8), (0, 0), (0, 8), (8, 0), (8, 8), (0, 16), (16, 0), (8, 16), (16, 8), (16, 16)];

/// Decompresses the stream that `input` starts with. As in Chrome, what is after it is not looked at: some of Font
/// Awesome have two zeros there. It is `None` if the stream breaks the RFC, would make more than `limit` bytes, or needs
/// more tables than one that gives `limit` bytes may (`MAX_ENTRIES`). Memory is allocated only as bytes are made.
pub fn decode(input: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut bits = Bits { input, at: 0, buffer: 0, count: 0 };
    let window = read_window(&mut bits)?;
    let mut codes = Codes::new(limit.saturating_mul(ENTRIES_PER_BYTE).saturating_add(MIN_ENTRIES).min(MAX_ENTRIES));
    // A context is made of what the last byte gives and what the one before it gives.
    let mut contexts = [[0; 512]; 4];
    for (mode, row) in contexts.iter_mut().enumerate() {
        for byte in 0..=255 {
            row[byte as usize] = literal_context(mode, byte, 0);
            row[256 + byte as usize] = literal_context(mode, 0, byte);
        }
    }
    let mut distances = [4, 11, 15, 16];
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        if last && bits.take(1)? == 1 {
            break;
        }
        let nibbles = bits.take(2)? + 4;
        if nibbles == 7 {
            // Metadata, which is skipped.
            if bits.take(1)? == 1 {
                return None;
            }
            let bytes = bits.take(2)?;
            let len = if bytes == 0 { 0 } else { read_len(&mut bits, 8, bytes, 1)? };
            bits.bytes(len)?;
        } else {
            let len = read_len(&mut bits, 4, nibbles, 4)?;
            if len > limit - out.len() {
                return None;
            }
            if !last && bits.take(1)? == 1 {
                out.extend_from_slice(bits.bytes(len)?);
            } else {
                let end = out.len() + len;
                compressed(&mut bits, &mut codes, &contexts, &mut distances, window, &mut out, end)?;
            }
        }
        if last {
            break;
        }
    }
    bits.bytes(0)?;
    Some(out)
}

/// How far back a copy can reach (9.1).
fn read_window(bits: &mut Bits) -> Option<usize> {
    let log = if bits.take(1)? == 0 {
        16
    } else {
        match bits.take(3)? {
            0 => match bits.take(3)? {
                0 => 17,
                // The large windows that are not in the RFC.
                1 => return None,
                n => 8 + n,
            },
            n => 17 + n,
        }
    };
    Some((1 << log) - 16)
}

/// A length less 1 in `count` parts of `size` bits, of which the last is not 0 if there are more than `least`.
fn read_len(bits: &mut Bits, size: u32, count: u32, least: u32) -> Option<usize> {
    let len = bits.take(size * count)?;
    if count > least && len >> (size * (count - 1)) == 0 {
        return None;
    }
    Some(len as usize + 1)
}

/// The number of block types or trees, 1 to 256 (9.2).
fn read_count(bits: &mut Bits) -> Option<usize> {
    if bits.take(1)? == 0 {
        return Some(1);
    }
    let n = bits.take(3)?;
    Some((1 << n) + 1 + bits.take(n)? as usize)
}

/// The blocks of one of the three categories (section 6).
struct Blocks {
    /// How many types there are.
    types: usize,
    kind: usize,
    previous: usize,
    /// How many symbols are left in this block.
    left: usize,
    /// The codes of the types and of the counts, if there is more than one type.
    codes: Option<(Code, Code)>,
}

impl Blocks {
    fn read(bits: &mut Bits, codes: &mut Codes) -> Option<Blocks> {
        let types = read_count(bits)?;
        let mut blocks = Blocks { types, kind: 0, previous: 1, left: usize::MAX, codes: None };
        if types > 1 {
            let kinds = codes.read(bits, types + 2)?;
            let counts = codes.read(bits, BLOCK_COUNTS.len())?;
            blocks.left = read_extra(bits, codes, counts)?;
            blocks.codes = Some((kinds, counts));
        }
        Some(blocks)
    }

    /// Counts a symbol. Before the first one of the next block, that one's type and count are read.
    fn step(&mut self, bits: &mut Bits, codes: &Codes) -> Option<()> {
        if self.left == 0 {
            let (kinds, counts) = self.codes?;
            let kind = match codes.decode(kinds, bits)? {
                0 => self.previous,
                1 => (self.kind + 1) % self.types,
                n => n - 2,
            };
            self.previous = self.kind;
            self.kind = kind;
            self.left = read_extra(bits, codes, counts)?;
        }
        self.left -= 1;
        Some(())
    }
}

/// A block count.
fn read_extra(bits: &mut Bits, codes: &Codes, code: Code) -> Option<usize> {
    let (base, extra) = BLOCK_COUNTS[codes.decode(code, bits)?];
    Some(base as usize + bits.take(extra as u32)? as usize)
}

/// Reads a context map of `size` entries, and how many trees it chooses from (7.3).
fn read_map(bits: &mut Bits, codes: &mut Codes, size: usize) -> Option<(Vec<u8>, usize)> {
    let trees = read_count(bits)?;
    codes.charge(size)?;
    let mut map = vec![0; size];
    if trees == 1 {
        return Some((map, trees));
    }
    let runs = if bits.take(1)? == 1 { bits.take(4)? as usize + 1 } else { 0 };
    let code = codes.read(bits, trees + runs)?;
    let mut at = 0;
    while at < size {
        let symbol = codes.decode(code, bits)?;
        if symbol > runs {
            map[at] = (symbol - runs) as u8;
            at += 1;
        } else {
            // Zeros.
            at += (1 << symbol) + bits.take(symbol as u32)? as usize;
        }
    }
    if at > size {
        return None;
    }
    if bits.take(1)? == 1 {
        // Each is the place in a list where the one that was used last is moved to the front.
        let mut list = [0; 256];
        for i in 0..256 {
            list[i] = i as u8;
        }
        for entry in &mut map {
            let at = *entry as usize;
            *entry = list[at];
            list.copy_within(0..at, 1);
            list[0] = *entry;
        }
    }
    Some((map, trees))
}

/// Which of 64 contexts a literal has after the bytes `last` and `before` (7.1).
fn literal_context(mode: usize, last: u8, before: u8) -> u8 {
    match mode {
        0 => last % 64,
        1 => last >> 2,
        2 => {
            let upper = match last {
                0..=127 => ASCII_CONTEXTS[last as usize],
                128..=191 => last % 2,
                _ => 2 + last % 2,
            };
            let lower = match before {
                b'a'..=b'z' => 3,
                b'0'..=b'9' | b'A'..=b'Z' | 224.. => 2,
                b'!'..=b'~' => 1,
                _ => 0,
            };
            upper | lower
        }
        _ => size_class(last) << 3 | size_class(before),
    }
}

/// The size of a signed byte in 8 steps.
fn size_class(byte: u8) -> u8 {
    match byte {
        0 => 0,
        1..=15 => 1,
        16..=63 => 2,
        64..=127 => 3,
        128..=191 => 4,
        192..=239 => 5,
        240..=254 => 6,
        255 => 7,
    }
}

/// A compressed meta-block, which has to give the bytes up to `end` (9.2 and section 10).
/// `ring` has the last four distances, the last one first.
fn compressed(
    bits: &mut Bits,
    codes: &mut Codes,
    contexts: &[[u8; 512]; 4],
    ring: &mut [usize; 4],
    window: usize,
    out: &mut Vec<u8>,
    end: usize,
) -> Option<()> {
    codes.clear();
    let mut literals = Blocks::read(bits, codes)?;
    let mut commands = Blocks::read(bits, codes)?;
    let mut distances = Blocks::read(bits, codes)?;
    let postfix = bits.take(2)?;
    let direct = (bits.take(4)? as usize) << postfix;
    let mut modes = [0; 256];
    for mode in &mut modes[..literals.types] {
        *mode = bits.take(2)? as usize;
    }
    let (literal_map, literal_trees) = read_map(bits, codes, 64 * literals.types)?;
    let (distance_map, distance_trees) = read_map(bits, codes, 4 * distances.types)?;
    let literal_codes = read_codes(bits, codes, literal_trees, 256)?;
    let command_codes = read_codes(bits, codes, commands.types, 704)?;
    let distance_codes = read_codes(bits, codes, distance_trees, 16 + direct + (48 << postfix))?;

    let mut before = out.len().checked_sub(2).map_or(0, |at| out[at]);
    let mut last = out.last().copied().unwrap_or(0);
    loop {
        commands.step(bits, codes)?;
        let symbol = codes.decode(command_codes[commands.kind], bits)?;
        let (insert, copy) = CELLS[symbol / 64];
        let (base, extra) = INSERTS[insert + symbol / 8 % 8];
        let insert = base as usize + bits.take(extra as u32)? as usize;
        let (base, extra) = COPIES[copy + symbol % 8];
        let copy = base as usize + bits.take(extra as u32)? as usize;

        if insert > end - out.len() {
            return None;
        }
        for _ in 0..insert {
            literals.step(bits, codes)?;
            let contexts = &contexts[modes[literals.kind]];
            let context = contexts[last as usize] | contexts[256 + before as usize];
            let tree = literal_map[64 * literals.kind + context as usize];
            before = last;
            last = codes.decode(literal_codes[tree as usize], bits)? as u8;
            out.push(last);
        }
        if out.len() == end {
            return Some(());
        }

        let mut code = 0;
        // The first symbols have no distance, as it is the last one again.
        if symbol >= 128 {
            distances.step(bits, codes)?;
            let tree = distance_map[4 * distances.kind + (copy - 2).min(3)];
            code = codes.decode(distance_codes[tree as usize], bits)?;
        }
        let distance = read_distance(bits, code, postfix, direct, ring)?;
        let reach = window.min(out.len());
        if distance > reach {
            append_word(out, copy, distance - reach - 1)?;
        } else {
            if code != 0 {
                ring.copy_within(0..3, 1);
                ring[0] = distance;
            }
            if copy > end - out.len() {
                return None;
            }
            append_copy(out, distance, copy);
        }
        if out.len() >= end {
            return (out.len() == end).then_some(());
        }
        before = out.len().checked_sub(2).map_or(0, |at| out[at]);
        last = out.last().copied().unwrap_or(0);
    }
}

fn read_codes(bits: &mut Bits, codes: &mut Codes, count: usize, alphabet: usize) -> Option<Vec<Code>> {
    let mut all = Vec::new();
    for _ in 0..count {
        all.push(codes.read(bits, alphabet)?);
    }
    Some(all)
}

/// The distance of a code (section 4).
fn read_distance(bits: &mut Bits, code: usize, postfix: u32, direct: usize, ring: &[usize; 4]) -> Option<usize> {
    if code < 4 {
        return Some(ring[code]);
    }
    if code < 16 {
        // 1, 2 or 3 less or more than the last one or the one before it.
        let base = ring[(code - 4) / 6];
        let change = (code - 4) % 6 / 2 + 1;
        return if code % 2 == 0 { base.checked_sub(change).filter(|&d| d > 0) } else { Some(base + change) };
    }
    let Some(code) = (code - 16).checked_sub(direct) else {
        return Some(code - 15);
    };
    let extra = 1 + (code >> (postfix + 1)) as u32;
    let base = ((2 + (code >> postfix & 1)) << extra) - 4;
    Some(((base + bits.take(extra)? as usize) << postfix) + code % (1 << postfix) + direct + 1)
}

/// Appends `len` bytes from `distance` bytes before the end on, where those after the end are the ones it appends.
fn append_copy(out: &mut Vec<u8>, distance: usize, len: usize) {
    let start = out.len() - distance;
    let mut left = len;
    while left > 0 {
        // What is there repeats itself, so each round can take twice as much.
        let n = left.min(out.len() - start);
        out.extend_from_within(start..start + n);
        left -= n;
    }
}

/// Appends the word `id` of the static dictionary of those with `len` bytes, transformed (section 8).
fn append_word(out: &mut Vec<u8>, len: usize, id: usize) -> Option<()> {
    let words = WORDS.get(len.checked_sub(4)?)?;
    let count = words.len() / len;
    let &(before, change, after) = TRANSFORMS.get(id / count)?;
    let word = &words[id % count * len..][..len];
    out.extend_from_slice(before);
    let start = out.len();
    match change as usize {
        n @ 0..=9 => out.extend_from_slice(&word[..len.saturating_sub(n)]),
        n @ 12.. => out.extend_from_slice(&word[len.min(n - 11)..]),
        n => {
            out.extend_from_slice(word);
            let mut at = start;
            while at < out.len() {
                at += to_upper_case(&mut out[at..]);
                if n == 10 {
                    break;
                }
            }
        }
    }
    out.extend_from_slice(after);
    Some(())
}

/// Changes the first letter, taken as UTF-8, about as upper case would, and gives how many bytes it has.
fn to_upper_case(text: &mut [u8]) -> usize {
    let (len, change) = match text[0] {
        0..=191 => {
            text[0].make_ascii_uppercase();
            return 1;
        }
        192..=223 => (2, 32),
        _ => (3, 5),
    };
    // A word can end inside a letter.
    if let Some(byte) = text.get_mut(len - 1) {
        *byte ^= change;
    }
    len
}

/// Reads bits, the lowest of each byte first.
struct Bits<'a> {
    input: &'a [u8],
    /// The first byte of which not all bits are in `buffer`.
    at: usize,
    /// The next `count` bits. Those above are 0 or the same as in `input`.
    buffer: u64,
    count: u32,
}

impl<'a> Bits<'a> {
    /// Makes `count` at least `n`, which is at most 56, or as many as are left.
    fn refill(&mut self, n: u32) {
        if self.count >= n {
            return;
        }
        if let Some(bytes) = self.input.get(self.at..).and_then(|rest: &[u8]| rest.first_chunk::<8>()) {
            self.buffer |= u64::from_le_bytes(*bytes) << self.count;
            self.at += ((63 - self.count) >> 3) as usize;
            self.count |= 56;
            return;
        }
        while self.count < 56 && self.at < self.input.len() {
            self.buffer |= (self.input[self.at] as u64) << self.count;
            self.at += 1;
            self.count += 8;
        }
    }

    /// The next `n` bits, at most 24.
    fn take(&mut self, n: u32) -> Option<u32> {
        self.refill(n);
        self.take_buffered(n)
    }

    /// The same without looking for them in the input.
    fn take_buffered(&mut self, n: u32) -> Option<u32> {
        if self.count < n {
            return None;
        }
        let value = self.buffer as u32 & ((1 << n) - 1);
        self.buffer >>= n;
        self.count -= n;
        Some(value)
    }

    /// The next `n` whole bytes. The bits before them have to be 0.
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.take_buffered(self.count % 8)? != 0 {
            return None;
        }
        let start = self.at - (self.count / 8) as usize;
        let bytes = self.input.get(start..)?.get(..n)?;
        *self = Bits { input: self.input, at: start + n, buffer: 0, count: 0 };
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::WORDS;

    #[test]
    fn the_dictionary_is_that_of_the_rfc() {
        let all = WORDS.concat();
        assert_eq!((all.len(), starfish_png::crc32(&all)), (122_784, 0x5136_CB04));
        for (words, len) in WORDS.iter().zip(4..) {
            assert!(words.len() % len == 0 && (words.len() / len).is_power_of_two());
        }
    }
}
