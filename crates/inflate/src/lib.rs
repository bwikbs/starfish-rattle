//! Raw DEFLATE decompression, written from RFC 1951.

mod huffman;

use huffman::Huffman;

/// Why it stopped. In every case `data` is what was decompressed until then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The last block was read to its end, also if that made exactly `limit` bytes.
    Done,
    /// There are `limit` bytes and the stream goes on to make more.
    Full,
    /// The input ended in the middle.
    Truncated,
    /// The input breaks RFC 1951.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inflated {
    pub data: Vec<u8>,
    /// How many bytes of the input were read. The unused bits of the last one are dropped.
    pub used: usize,
    pub end: End,
}

/// Where the symbols 257 to 285 start and how many extra bits they have (3.2.5).
const LENGTHS: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2),
    (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5),
    (163, 5), (195, 5), (227, 5), (258, 0),
];

/// The same for the distance symbols 0 to 29.
const DISTANCES: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5),
    (97, 5), (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10),
    (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];

/// The order in which a dynamic block stores the lengths of the code length code (3.2.7).
const CODE_LENGTH_ORDER: [u8; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// Decompresses raw DEFLATE. It never makes more than `limit` bytes, and it allocates only as they are made.
pub fn inflate(input: &[u8], limit: usize) -> Inflated {
    let mut bits = Bits { input, at: 0, buffer: 0, count: 0 };
    let mut data = Vec::new();
    let end = match blocks(&mut bits, &mut data, limit) {
        Ok(()) => End::Done,
        Err(end) => end,
    };
    let used = if end == End::Truncated { input.len() } else { bits.position() };
    Inflated { data, used, end }
}

fn blocks(bits: &mut Bits, out: &mut Vec<u8>, limit: usize) -> Result<(), End> {
    // Made once, since a block can be as short as 10 bits.
    let (fixed_literals, fixed_distances) = fixed_codes();
    let mut literals = Huffman::new();
    let mut distances = Huffman::new();
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => stored(bits, out, limit)?,
            1 => compressed(bits, out, limit, &fixed_literals, &fixed_distances)?,
            2 => {
                read_codes(bits, &mut literals, &mut distances)?;
                compressed(bits, out, limit, &literals, &distances)?;
            }
            _ => return Err(End::Invalid),
        }
        if last {
            return Ok(());
        }
    }
}

fn stored(bits: &mut Bits, out: &mut Vec<u8>, limit: usize) -> Result<(), End> {
    bits.align();
    let len = bits.take(16)?;
    if bits.take(16)? != len ^ 0xFFFF {
        return Err(End::Invalid);
    }
    let start = bits.position();
    let len = len as usize;
    let available = len.min(bits.input.len() - start);
    let n = available.min(limit - out.len());
    reserve(out, n, limit);
    out.extend_from_slice(&bits.input[start..start + n]);
    bits.jump(start + n);
    if n == len {
        Ok(())
    } else if n == available {
        Err(End::Truncated)
    } else {
        Err(End::Full)
    }
}

/// The codes of 3.2.6. Two literal and two distance symbols have a code but no meaning.
fn fixed_codes() -> (Huffman, Huffman) {
    let mut lengths = [8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    let (mut literals, mut distances) = (Huffman::new(), Huffman::new());
    literals.set(&lengths);
    distances.set(&[5; 32]);
    (literals, distances)
}

/// Reads the two codes at the start of a dynamic block (3.2.7).
fn read_codes(bits: &mut Bits, literals: &mut Huffman, distances: &mut Huffman) -> Result<(), End> {
    let literal_count = bits.take(5)? as usize + 257;
    let distance_count = bits.take(5)? as usize + 1;
    let code_length_count = bits.take(4)? as usize + 4;
    // As zlib does, although the RFC allows 32 distance codes, of which two can't be used.
    if literal_count > 286 || distance_count > 30 {
        return Err(End::Invalid);
    }

    let mut lengths = [0; 19];
    for &symbol in &CODE_LENGTH_ORDER[..code_length_count] {
        lengths[symbol as usize] = bits.take(3)? as u8;
    }
    // Its symbols are few, so the literal code's table can be used for it first.
    if !literals.set(&lengths) {
        return Err(End::Invalid);
    }

    let mut lengths = [0; 286 + 30];
    let count = literal_count + distance_count;
    let mut at = 0;
    while at < count {
        bits.refill();
        let symbol = literals.decode(bits)?;
        let (value, repeat) = match symbol {
            16 => {
                let previous = if at == 0 { return Err(End::Invalid) } else { lengths[at - 1] };
                (previous, 3 + bits.take(2)?)
            }
            17 => (0, 3 + bits.take(3)?),
            18 => (0, 11 + bits.take(7)?),
            _ => (symbol as u8, 1),
        };
        // A repetition may go on from the literal into the distance code, but not beyond it.
        let end = at + repeat as usize;
        if end > count {
            return Err(End::Invalid);
        }
        lengths[at..end].fill(value);
        at = end;
    }

    // Without a code for the end of the block, the block can't end.
    let (literal_lengths, distance_lengths) = lengths[..count].split_at(literal_count);
    if literal_lengths[256] == 0 || !literals.set(literal_lengths) || !distances.set(distance_lengths) {
        return Err(End::Invalid);
    }
    Ok(())
}

/// The symbols of a fixed or dynamic block, up to its end.
fn compressed(
    bits: &mut Bits,
    out: &mut Vec<u8>,
    limit: usize,
    literals: &Huffman,
    distances: &Huffman,
) -> Result<(), End> {
    loop {
        // The longest copy.
        reserve(out, 258, limit);
        bits.refill();
        let symbol = literals.decode(bits)? as usize;
        if symbol < 256 {
            if out.len() == limit {
                return Err(End::Full);
            }
            out.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }

        // A symbol pair has at most 15 + 5 + 15 + 13 bits, so one refill is enough for it.
        let &(base, extra) = LENGTHS.get(symbol - 257).ok_or(End::Invalid)?;
        let len = base as usize + bits.take_buffered(extra as u32)? as usize;
        let symbol = distances.decode(bits)? as usize;
        let &(base, extra) = DISTANCES.get(symbol).ok_or(End::Invalid)?;
        let distance = base as usize + bits.take_buffered(extra as u32)? as usize;

        let start = out.len().checked_sub(distance).ok_or(End::Invalid)?;
        let room = limit - out.len();
        copy(out, start, len.min(room));
        if len > room {
            return Err(End::Full);
        }
    }
}

/// Makes room for `n` more bytes or as many as `limit` allows. Growing to twice the size keeps that rare.
fn reserve(out: &mut Vec<u8>, n: usize, limit: usize) {
    if out.capacity() - out.len() < n {
        out.reserve_exact(out.len().max(n).min(limit - out.len()));
    }
}

/// Appends `len` bytes from `start` on, where those after the end are the ones that it appends itself.
fn copy(out: &mut Vec<u8>, start: usize, len: usize) {
    let mut left = len;
    while left > 0 {
        // What is there repeats itself, so each round can take twice as much.
        let n = left.min(out.len() - start);
        out.extend_from_within(start..start + n);
        left -= n;
    }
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

impl Bits<'_> {
    /// Makes `count` at least 56, or as many as are left.
    fn refill(&mut self) {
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

    fn take(&mut self, n: u32) -> Result<u32, End> {
        if self.count < n {
            self.refill();
        }
        self.take_buffered(n)
    }

    /// The next `n` bits, at most 16, without looking for them in the input.
    fn take_buffered(&mut self, n: u32) -> Result<u32, End> {
        if self.count < n {
            return Err(End::Truncated);
        }
        let value = self.buffer as u32 & ((1 << n) - 1);
        self.buffer >>= n;
        self.count -= n;
        Ok(value)
    }

    /// Drops the bits up to the next whole byte.
    fn align(&mut self) {
        self.buffer >>= self.count % 8;
        self.count -= self.count % 8;
    }

    /// How many bytes were read, also if the last one only in part.
    fn position(&self) -> usize {
        self.at - (self.count / 8) as usize
    }

    fn jump(&mut self, at: usize) {
        *self = Bits { input: self.input, at, buffer: 0, count: 0 };
    }
}
