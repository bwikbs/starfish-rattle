//! Prefix codes (RFC 7932, section 3).

use crate::Bits;

/// The largest alphabet, that of the insert-and-copy lengths.
const MAX_SYMBOLS: usize = 704;

/// The longest code.
const MAX_BITS: u32 = 15;

/// Codes up to this length are found with one look into a table, and others with two.
const FIRST_BITS: u32 = 8;

/// The order in which the lengths of the code length code are stored (3.5).
const CODE_LENGTH_ORDER: [usize; 18] = [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// One of the codes in `Codes`.
#[derive(Clone, Copy)]
pub(crate) struct Code {
    /// Where its first table is, and one less than how many entries that has.
    start: usize,
    mask: usize,
}

/// The tables of all the codes of a meta-block.
pub(crate) struct Codes {
    /// The symbol * 16 + the length of its code. In a first table, a length over `FIRST_BITS` is the longest one in a
    /// second table, and in place of the symbol there is how far that table is from the first.
    entries: Vec<u32>,
    /// How many entries the rest of the stream may make.
    left: usize,
}

impl Codes {
    pub(crate) fn new(left: usize) -> Codes {
        Codes { entries: Vec::new(), left }
    }

    /// Forgets the codes of a meta-block.
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Counts `n` more entries, also for a table elsewhere.
    pub(crate) fn charge(&mut self, n: usize) -> Option<()> {
        self.left = self.left.checked_sub(n)?;
        Some(())
    }

    /// The next symbol.
    pub(crate) fn decode(&self, code: Code, bits: &mut Bits) -> Option<usize> {
        bits.refill(MAX_BITS);
        let mut entry = self.entries[code.start + (bits.buffer as usize & code.mask)];
        if entry % 16 > FIRST_BITS {
            let rest = bits.buffer as usize % (1 << (entry % 16)) >> FIRST_BITS;
            entry = self.entries[code.start + (entry >> 4) as usize + rest];
        }
        bits.take_buffered(entry % 16)?;
        Some((entry >> 4) as usize)
    }

    /// Reads a code for the symbols below `alphabet`.
    pub(crate) fn read(&mut self, bits: &mut Bits, alphabet: usize) -> Option<Code> {
        match bits.take(2)? {
            1 => self.read_simple(bits, alphabet),
            skip => self.read_complex(bits, alphabet, skip as usize),
        }
    }

    /// One to four symbols (3.4).
    fn read_simple(&mut self, bits: &mut Bits, alphabet: usize) -> Option<Code> {
        let count = bits.take(2)? as usize + 1;
        let width = usize::BITS - (alphabet - 1).leading_zeros();
        let mut symbols = [(0, 0); 4];
        for i in 0..count {
            let symbol = bits.take(width)?;
            if symbol as usize >= alphabet || symbols[..i].iter().any(|s| s.1 == symbol) {
                return None;
            }
            symbols[i].1 = symbol;
        }
        let lengths = match count {
            1 => [0; 4],
            2 => [1; 4],
            3 => [1, 2, 2, 0],
            _ if bits.take(1)? == 0 => [2; 4],
            _ => [1, 2, 3, 3],
        };
        for (symbol, length) in symbols.iter_mut().zip(lengths) {
            symbol.0 = length;
        }
        symbols[..count].sort();
        self.add(&symbols[..count])
    }

    /// A code by the lengths of its symbols, which have a code themselves (3.5). `skip` of the lengths of that are 0.
    fn read_complex(&mut self, bits: &mut Bits, alphabet: usize, skip: usize) -> Option<Code> {
        let mut lengths = [0; 18];
        let (mut space, mut count) = (32, 0);
        for &symbol in &CODE_LENGTH_ORDER[skip..] {
            let length = match bits.take(2)? {
                0 => continue,
                1 => 4,
                2 => 3,
                _ if bits.take(1)? == 0 => 2,
                _ if bits.take(1)? == 0 => 1,
                _ => 5,
            };
            lengths[symbol] = length;
            count += 1;
            space -= 32 >> length;
            if space <= 0 {
                break;
            }
        }
        // A single symbol needs no bits.
        if count != 1 && space != 0 {
            return None;
        }
        let code = self.add_lengths(&lengths)?;

        let mut lengths = [0; MAX_SYMBOLS];
        let mut space = 1 << MAX_BITS;
        // The last length but 0, the last symbol, and how often it repeated a length if it did.
        let (mut previous, mut last, mut repeat) = (8, 0, 0);
        let mut at = 0;
        while at < alphabet && space > 0 {
            let symbol = self.decode(code, bits)?;
            if symbol < 16 {
                lengths[at] = symbol as u8;
                at += 1;
                if symbol > 0 {
                    previous = symbol;
                    space -= 1 << MAX_BITS >> symbol;
                }
            } else {
                let (length, extra) = if symbol == 16 { (previous, 2) } else { (0, 3) };
                // One after another they are the digits of one number.
                let before = if symbol == last { repeat } else { 0 };
                repeat = 3 + bits.take(extra)? as usize + if before > 0 { (before - 2) << extra } else { 0 };
                let end = at + repeat - before;
                if end > alphabet {
                    return None;
                }
                lengths[at..end].fill(length as u8);
                if length > 0 {
                    space -= ((end - at) << (MAX_BITS as usize - length)) as i32;
                }
                at = end;
            }
            last = symbol;
        }
        if space != 0 {
            return None;
        }
        // Few entries can take a long way through symbols without a code.
        self.charge(at / 4)?;
        self.add_lengths(&lengths[..at])
    }

    /// Adds the code in which symbol `i` has `lengths[i]` bits, or none if that is 0.
    fn add_lengths(&mut self, lengths: &[u8]) -> Option<Code> {
        // Where the symbols of the next length start.
        let mut starts = [0; MAX_BITS as usize + 2];
        for &length in lengths {
            starts[length as usize + 1] += 1;
        }
        // Those without a code are left out.
        let count = lengths.len() - std::mem::take(&mut starts[1]);
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut symbols = vec![(0, 0); count];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length > 0 {
                let at = &mut starts[length as usize];
                symbols[*at] = (length as u32, symbol as u32);
                *at += 1;
            }
        }
        if let [only] = &mut symbols[..] {
            only.0 = 0;
        }
        self.add(&symbols)
    }

    /// Adds the code of these lengths and symbols, which are in order and use up all codes.
    fn add(&mut self, symbols: &[(u32, u32)]) -> Option<Code> {
        let start = self.entries.len();
        let size = 1 << symbols.last()?.0.min(FIRST_BITS);
        self.grow(size)?;
        // The next code, as the upper ones of `MAX_BITS` bits, and the end of those in the last second table.
        let (mut code, mut table_end) = (0_u32, 0);
        let mut table = start;
        for (i, &(length, symbol)) in symbols.iter().enumerate() {
            // The stream has a code's highest bit first.
            let mut at = (code.reverse_bits() >> (32 - MAX_BITS)) as usize;
            let mut step = 1 << length;
            if length > FIRST_BITS {
                if code >= table_end {
                    table_end = code + (1 << (MAX_BITS - FIRST_BITS));
                    let (mut longest, mut end) = (length, code);
                    for &(length, _) in &symbols[i..] {
                        if end == table_end {
                            break;
                        }
                        longest = length;
                        end += 1 << (MAX_BITS - length);
                    }
                    table = self.entries.len();
                    self.grow(1 << (longest - FIRST_BITS))?;
                    self.entries[start + at % size] = ((table - start) as u32) << 4 | longest;
                }
                at >>= FIRST_BITS;
                step >>= FIRST_BITS;
            }
            // Not `step_by`, which takes single steps in Rattle.
            at += table;
            while at < self.entries.len() {
                self.entries[at] = symbol << 4 | length;
                at += step;
            }
            code += 1 << (MAX_BITS - length);
        }
        Some(Code { start, mask: size - 1 })
    }

    fn grow(&mut self, n: usize) -> Option<()> {
        self.charge(n)?;
        self.entries.resize(self.entries.len() + n, 0);
        Some(())
    }
}
