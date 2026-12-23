//! Canonical Huffman codes (RFC 1951, 3.2.2).

use crate::{Bits, End};

/// The longest code.
const MAX_BITS: usize = 15;

/// Codes up to this length are found with one look into a table.
const FAST_BITS: u32 = 10;
const FAST: usize = 1 << FAST_BITS;

pub(crate) struct Huffman {
    /// By the next `FAST_BITS` bits: the symbol * 16 + the length of its code, or 0 if the code is longer or missing.
    fast: [u16; FAST],
    /// How many codes there are of each length.
    counts: [u16; MAX_BITS + 1],
    /// The symbols that have a code, in the order of their codes.
    symbols: [u16; 288],
    longest: usize,
}

impl Huffman {
    /// A code without symbols.
    pub(crate) fn new() -> Huffman {
        Huffman { fast: [0; FAST], counts: [0; MAX_BITS + 1], symbols: [0; 288], longest: 0 }
    }

    /// Makes the code in which symbol `i` has `lengths[i]` bits, or none if that is 0. There are at most 288 lengths
    /// up to `MAX_BITS`. It is false if they are too many for a code, or if they leave some bits without a meaning.
    /// As in zlib, only a code of a single bit or without symbols may do the latter.
    pub(crate) fn set(&mut self, lengths: &[u8]) -> bool {
        self.counts = [0; MAX_BITS + 1];
        for &len in lengths {
            self.counts[len as usize] += 1;
        }
        self.counts[0] = 0;
        self.longest = self.counts.iter().rposition(|&n| n > 0).unwrap_or(0);

        // Where the symbols of each length start.
        let mut indices = [0_usize; MAX_BITS + 1];
        let (mut index, mut codes) = (0, 0);
        for len in 1..=self.longest {
            indices[len] = index;
            index += self.counts[len] as usize;
            codes = codes * 2 + self.counts[len] as u32;
            if codes > 1 << len {
                return false;
            }
        }
        if self.longest > 1 && codes != 1 << self.longest {
            return false;
        }
        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                self.symbols[indices[len as usize]] = symbol as u16;
                indices[len as usize] += 1;
            }
        }

        // The table for codes of up to `len` bits is twice the one before it, and then the codes of `len` bits.
        // Writing every entry on its own would make a stream of many tiny blocks take 2.5 times as long.
        self.fast[0] = 0;
        let (mut code, mut index) = (0_u32, 0);
        for len in 1..=FAST_BITS {
            let half = 1 << (len - 1);
            self.fast.copy_within(0..half, half);
            code *= 2;
            for _ in 0..self.counts[len as usize] {
                // The stream has a code's highest bit first.
                let at = code.reverse_bits() >> (32 - len);
                self.fast[at as usize] = self.symbols[index] << 4 | len as u16;
                code += 1;
                index += 1;
            }
        }
        true
    }

    /// The next symbol. It needs `MAX_BITS` bits in the buffer, or all that are left.
    pub(crate) fn decode(&self, bits: &mut Bits) -> Result<u16, End> {
        let entry = self.fast[bits.buffer as usize % FAST];
        if entry == 0 {
            return self.decode_slowly(bits);
        }
        bits.take_buffered(entry as u32 % 16)?;
        Ok(entry >> 4)
    }

    /// Goes through the lengths, since the codes of each length are consecutive numbers.
    /// This is the method of `decode` in zlib's contrib/puff/puff.c, Copyright (C) 2002-2013 Mark Adler (see NOTICE).
    fn decode_slowly(&self, bits: &mut Bits) -> Result<u16, End> {
        // The first code of a length, the index of its symbol, and the bits read so far.
        let (mut first, mut index, mut code) = (0_u32, 0_u32, 0_u32);
        // Even a code without symbols takes a bit to fail.
        for len in 1..=self.longest.max(1) {
            code = code * 2 + bits.take_buffered(1)?;
            let count = self.counts[len] as u32;
            if code - first < count {
                return Ok(self.symbols[(index + code - first) as usize]);
            }
            index += count;
            first = (first + count) * 2;
        }
        Err(End::Invalid)
    }
}
