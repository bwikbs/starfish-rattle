//! The blocks of progressive scans (T.81, annex G). Follows libjpeg-turbo's jdphuff.c, rewritten and changed.

use crate::ZIGZAG;
use crate::scan::{Bits, Huffman};

/// The part of the coefficients that a scan has (G.1.1.1).
#[derive(Clone, Copy)]
pub struct Band {
    /// The first and the last one, in the order of the file.
    first: usize,
    last: usize,
    /// The scan makes better what earlier ones gave.
    pub refines: bool,
    /// How many of the lowest bits are still missing after it.
    low: u32,
}

impl Band {
    /// From the end of the header of a scan. `None` for what T.81 does not allow, but whether it fits to the scans
    /// before is not checked. Follows libjpeg's jdphuff.c.
    pub fn read(bytes: [u8; 3], components: usize) -> Option<Band> {
        let [first, last, bits] = bytes;
        let (high, low) = (bits >> 4, bits & 15);
        let good = if first == 0 { last == 0 } else { first <= last && last <= 63 && components == 1 };
        if !good || low > 13 || (high != 0 && high != low + 1) {
            return None;
        }
        Some(Band { first: first as usize, last: last as usize, refines: high != 0, low: low as u32 })
    }

    pub fn is_dc(&self) -> bool {
        self.first == 0
    }
}

impl Bits<'_> {
    /// G.1.2.1, the first scan. Follows libjpeg's jdphuff.c.
    pub fn read_dc(&mut self, table: &Huffman, band: Band, last_dc: &mut i32, block: &mut [i16; 64]) {
        let size = self.decode(table);
        *last_dc = last_dc.wrapping_add(self.value_bits(size as u32));
        block[0] = last_dc.wrapping_shl(band.low) as i16;
    }

    pub fn refine_dc(&mut self, band: Band, block: &mut [i16; 64]) {
        if self.bit() {
            block[0] |= 1 << band.low;
        }
    }

    /// G.1.2.2. `run` is how many blocks have nothing more in the band. Follows libjpeg's jdphuff.c.
    pub fn read_ac(&mut self, table: &Huffman, band: Band, run: &mut u32, block: &mut [i16; 64]) {
        if *run != 0 {
            *run -= 1;
            return;
        }
        let mut k = band.first;
        while k <= band.last {
            let symbol = self.decode(table);
            let (zeros, size) = (symbol >> 4, symbol & 15);
            if size == 0 && zeros != 15 {
                *run = self.run_bits(zeros) - 1;
                return;
            }
            k += zeros as usize;
            if size != 0 {
                block[ZIGZAG[k] as usize] = (self.value_bits(size as u32) << band.low) as i16;
            }
            k += 1;
        }
    }

    /// G.1.2.3. Between the new values come bits for all the old ones. Follows libjpeg's jdphuff.c.
    pub fn refine_ac(&mut self, table: &Huffman, band: Band, run: &mut u32, block: &mut [i16; 64]) {
        let (plus, minus) = (1_i16 << band.low, -1_i16 << band.low);
        let mut k = band.first;
        while *run == 0 && k <= band.last {
            let symbol = self.decode(table);
            let (mut zeros, size) = (symbol >> 4, symbol & 15);
            if size == 0 && zeros != 15 {
                *run = self.run_bits(zeros);
                break;
            }
            // Only a size of 1 is allowed, and others are taken as that.
            let new = if size == 0 { 0 } else if self.bit() { plus } else { minus };
            while k <= band.last {
                let value = &mut block[ZIGZAG[k] as usize];
                if *value != 0 {
                    self.refine(value, plus, minus);
                } else if zeros == 0 {
                    break;
                } else {
                    zeros -= 1;
                }
                k += 1;
            }
            if new != 0 {
                block[ZIGZAG[k] as usize] = new;
            }
            k += 1;
        }
        if *run != 0 {
            for &at in ZIGZAG.get(k..=band.last).unwrap_or(&[]) {
                let value = &mut block[at as usize];
                if *value != 0 {
                    self.refine(value, plus, minus);
                }
            }
            *run -= 1;
        }
    }

    #[inline(always)]
    fn refine(&mut self, value: &mut i16, plus: i16, minus: i16) {
        if self.bit() && *value & plus == 0 {
            *value = value.wrapping_add(if *value >= 0 { plus } else { minus });
        }
    }

    /// The length of a run of blocks, from the upper half of its symbol (table G.1).
    fn run_bits(&mut self, n: u8) -> u32 {
        if n == 0 { 1 } else { (1 << n) + self.take(n as u32) }
    }
}
