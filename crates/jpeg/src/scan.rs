//! The entropy-coded data (T.81, annex F). Follows libjpeg-turbo's jdhuff.c, jdinput.c and jdmarker.c, rewritten and
//! changed, above all for damaged data: a code that does not exist counts as 0, behind the end of the data come zeros
//! up to the end of the MCU, and the numbers of the restart markers tell how much is missing.

use crate::idct::idct;
use crate::progressive::Band;
use crate::{Component, DecodeError, Frame, MAX_MCU_BLOCKS, Segment, Tables, ZIGZAG, next_marker};

/// Codes up to this length are looked up at once.
const FAST: u32 = 9;

/// The bits of the longest code with the longest value after it.
const LONGEST: u32 = 17 + 15;

pub struct Huffman {
    /// For each start of `FAST` bits the length of its code and the value, or 0 if the code is longer.
    fast: [u16; 1 << FAST],
    /// For each length, the code after its last one.
    ends: [u32; 17],
    /// For each length, what to add to a code to get the index of its value. It can wrap.
    offsets: [u32; 17],
    values: [u8; 256],
}

impl Huffman {
    /// C.2. `None` if there are more codes than fit or than there are values. The code of only 1s must stay free.
    /// Follows libjpeg's jdhuff.c.
    pub fn new(counts: &[u8; 16], list: &[u8]) -> Option<Huffman> {
        let mut table = Huffman { fast: [0; 1 << FAST], ends: [0; 17], offsets: [0; 17], values: [0; 256] };
        table.values.get_mut(..list.len())?.copy_from_slice(list);
        let mut code = 0_u32;
        let mut index = 0_u32;
        for len in 1..=16 {
            code <<= 1;
            let count = counts[len as usize - 1] as u32;
            if count != 0 && code + count >= 1 << len {
                return None;
            }
            table.offsets[len as usize] = index.wrapping_sub(code);
            if len <= FAST {
                for i in 0..count {
                    let first = ((code + i) << (FAST - len)) as usize;
                    let value = (len as u16) << 8 | list[(index + i) as usize] as u16;
                    table.fast[first..first + (1 << (FAST - len))].fill(value);
                }
            }
            code += count;
            index += count;
            table.ends[len as usize] = code;
        }
        Some(table)
    }
}

pub struct Bits<'a> {
    data: &'a [u8],
    /// The next byte to read. It never goes beyond a marker.
    at: usize,
    /// The next bits, from the top.
    buffer: u64,
    count: u32,
    /// How many of `count` are not from the file. They are the last ones and 0.
    padding: u32,
}

impl Bits<'_> {
    /// Makes sure that there are `LONGEST` bits.
    #[inline(always)]
    fn fill(&mut self) {
        if self.count < LONGEST {
            self.fill_more();
        }
    }

    /// Follows libjpeg's jdhuff.c.
    fn fill_more(&mut self) {
        // Without an FF there are no markers and nothing to skip.
        if let Some(next) = self.data.get(self.at..).and_then(|rest| rest.first_chunk::<4>())
            && !next.contains(&0xFF)
        {
            self.buffer |= (u32::from_be_bytes(*next) as u64) << (32 - self.count);
            self.count += 32;
            self.at += 4;
            return;
        }
        while self.count <= 56 {
            let mut byte = 0;
            match self.data.get(self.at) {
                Some(0xFF) => {
                    // The byte FF is written as FF 00, and any other byte makes a marker. Both can start with more FFs.
                    let more = self.data[self.at..].iter().position(|&b| b != 0xFF);
                    let end = more.map_or(self.data.len(), |n| self.at + n);
                    if self.data.get(end) == Some(&0) {
                        byte = 0xFF;
                        self.at = end + 1;
                    } else {
                        // Not all of the FFs, or they would be counted again for every byte that is missing.
                        self.at = if more.is_some() { end - 1 } else { end };
                        self.padding += 8;
                    }
                }
                Some(&next) => {
                    byte = next;
                    self.at += 1;
                }
                None => self.padding += 8,
            }
            self.buffer |= (byte as u64) << (56 - self.count);
            self.count += 8;
        }
    }

    /// The next `n` bits, 1 to 17, after `fill`.
    #[inline(always)]
    fn peek(&self, n: u32) -> u32 {
        (self.buffer >> (64 - n)) as u32
    }

    #[inline(always)]
    fn skip(&mut self, n: u32) {
        self.buffer <<= n;
        self.count -= n;
    }

    /// The value of the next code. `value_bits` can be called after it without another `fill`.
    /// Follows libjpeg's jdhuff.c.
    #[inline(always)]
    pub fn decode(&mut self, table: &Huffman) -> u8 {
        self.fill();
        let fast = table.fast[self.peek(FAST) as usize];
        if fast != 0 {
            self.skip(fast as u32 >> 8);
            return fast as u8;
        }
        self.decode_long(table)
    }

    /// Follows libjpeg's jdhuff.c.
    fn decode_long(&mut self, table: &Huffman) -> u8 {
        for len in FAST + 1..=16 {
            let code = self.peek(len);
            if code < table.ends[len as usize] {
                self.skip(len);
                return table.values[(code.wrapping_add(table.offsets[len as usize]) & 0xFF) as usize];
            }
        }
        self.skip(17);
        0
    }

    /// `n` bits, 1 to 15. It also can be called after `decode`.
    #[inline(always)]
    pub fn take(&mut self, n: u32) -> u32 {
        let value = self.peek(n);
        self.skip(n);
        value
    }

    #[inline(always)]
    pub fn bit(&mut self) -> bool {
        self.fill();
        self.take(1) != 0
    }

    /// `RECEIVE` and `EXTEND` (F.2.2.1): a value of `n` bits, 0 to 15.
    #[inline(always)]
    pub fn value_bits(&mut self, n: u32) -> i32 {
        if n == 0 {
            return 0;
        }
        let value = self.take(n) as i32;
        if value < 1 << (n - 1) { value - (1 << n) + 1 } else { value }
    }

    /// F.2.2. `block` is all 0. Follows libjpeg's jdhuff.c.
    fn read_block(&mut self, dc: &Huffman, ac: &Huffman, last_dc: &mut i32, block: &mut [i16; 64]) {
        let size = self.decode(dc);
        *last_dc = last_dc.wrapping_add(self.value_bits(size as u32));
        block[0] = *last_dc as i16;
        let mut k = 1;
        while k < 64 {
            let symbol = self.decode(ac);
            let size = symbol & 15;
            k += (symbol >> 4) as usize;
            if size != 0 {
                block[ZIGZAG[k] as usize] = self.value_bits(size as u32) as i16;
            } else if symbol != 0xF0 {
                break;
            }
            k += 1;
        }
    }

    /// More was read than there is.
    fn exhausted(&self) -> bool {
        self.count < self.padding
    }

    /// Goes behind the restart marker with the number `expected`. If there is another one, it tells if data is missing
    /// or too much. `false` if there are no blocks up to the next restart.
    /// Follows libjpeg's jdmarker.c.
    fn restart(&mut self, expected: u8) -> bool {
        self.buffer = 0;
        self.count = 0;
        self.padding = 0;
        while let Some((marker, end)) = next_marker(self.data, self.at) {
            self.at = end;
            match marker {
                0xD0..=0xD7 => match (marker - 0xD0).wrapping_sub(expected) & 7 {
                    // One or two are missing: this one is for later.
                    1 | 2 => {}
                    // It is an old one.
                    6 | 7 => continue,
                    _ => return true,
                },
                // Not a marker of T.81.
                0x01..=0xBF => continue,
                _ => {}
            }
            self.at = end - 2;
            return false;
        }
        self.at = self.data.len();
        false
    }
}

/// How to read a block, with the tables for it.
#[derive(Clone, Copy)]
enum Coding<'a> {
    Sequential { dc: &'a Huffman, ac: &'a Huffman },
    Dc(&'a Huffman, Band),
    RefineDc(Band),
    Ac(&'a Huffman, Band),
    RefineAc(&'a Huffman, Band),
}

/// What a scan says of a component.
struct Part<'a> {
    component: usize,
    coding: Coding<'a>,
    quant: [u16; 64],
    last_dc: i32,
}

/// Reads the scan that starts with `segment` (B.2.3). Gives where it ends.
/// If a sequential one has only components that already had one, it is not read, or a file with many would take long.
/// Follows libjpeg's jdinput.c and, for the restarts, jdhuff.c.
pub fn scan(data: &[u8], segment: &Segment, frame: &mut Frame, tables: &Tables) -> Result<usize, DecodeError> {
    let unscanned = frame.unscanned();
    let mut parts = read_parts(segment.body, frame, tables).ok_or(DecodeError::BadHeader)?;
    if !frame.progressive && frame.unscanned() == unscanned {
        return Ok(segment.end);
    }
    for part in &parts {
        frame.components[part.component].allocate(frame.progressive);
    }

    // The MCU of a single component is one block, whatever its sampling factors are (A.2.2).
    let single = parts.len() == 1;
    let (columns, rows) = if single {
        let component = &frame.components[parts[0].component];
        (component.width.div_ceil(8), component.height.div_ceil(8))
    } else {
        frame.mcus
    };
    let total = columns * rows;
    let interval = if tables.restart_interval == 0 { total } else { tables.restart_interval };

    let mut bits = Bits { data, at: segment.end, buffer: 0, count: 0, padding: 0 };
    let mut exhausted = false;
    // The MCUs up to the last whole one.
    let mut whole = 0;
    for (n, start) in (0..total).step_by(interval).enumerate() {
        if n != 0 && bits.restart(((n - 1) % 8) as u8) {
            exhausted = false;
        }
        // Like libjpeg, a restart that is missing after good data still gives one MCU, from zeros.
        if exhausted {
            continue;
        }
        for part in &mut parts {
            part.last_dc = 0;
        }
        // The blocks that have nothing more in the band.
        let mut run = 0;
        for mcu in start..(start + interval).min(total) {
            let (x, y) = (mcu % columns, mcu / columns);
            for part in &mut parts {
                let component = &mut frame.components[part.component];
                let (h, v) = if single { (1, 1) } else { (component.h, component.v) };
                for row in 0..v {
                    for column in 0..h {
                        let (x, y) = (x * h + column, y * v + row);
                        if let Coding::Sequential { dc, ac } = part.coding {
                            let mut block = [0; 64];
                            bits.read_block(dc, ac, &mut part.last_dc, &mut block);
                            let to = y * 8 * component.stride + x * 8;
                            idct(&block, &part.quant, &mut component.plane[to..], component.stride);
                            continue;
                        }
                        let block = &mut component.blocks[y * (component.stride / 8) + x];
                        let before = *block;
                        match part.coding {
                            Coding::Dc(table, band) => bits.read_dc(table, band, &mut part.last_dc, block),
                            Coding::RefineDc(band) => bits.refine_dc(band, block),
                            Coding::Ac(table, band) => bits.read_ac(table, band, &mut run, block),
                            Coding::RefineAc(table, band) => bits.refine_ac(table, band, &mut run, block),
                            Coding::Sequential { .. } => {}
                        }
                        // Half a block of zeros is worse than none. Like libjpeg, only the end of the file counts.
                        if bits.exhausted() && bits.at == data.len() {
                            *block = before;
                        }
                    }
                }
            }
            exhausted = bits.exhausted();
            if exhausted {
                break;
            }
            whole = mcu + 1;
        }
    }

    // A marker that comes too early ends the scan, but not the file, so that all of it counts as read.
    let done = if next_marker(data, bits.at).is_some() { rows } else { whole / columns };
    for part in &parts {
        let component = &mut frame.components[part.component];
        if let Coding::Sequential { .. } | Coding::Dc(..) = part.coding {
            let mcus = if done == rows { frame.mcus.1 } else if single { done / component.v } else { done };
            component.rows = component.rows.max(mcus);
        }
    }
    Ok(bits.at)
}

/// `None` if the header of the scan is broken or a table is missing. In sequential files the band and the approximation
/// do not matter, since they always are the same. Follows libjpeg's jdmarker.c and jdinput.c.
fn read_parts<'a>(body: &[u8], frame: &mut Frame, tables: &'a Tables) -> Option<Vec<Part<'a>>> {
    let (&count, rest) = body.split_first()?;
    if !(1..=4).contains(&count) || rest.len() != count as usize * 2 + 3 {
        return None;
    }
    let choices = count as usize * 2;
    let band = Band::read([rest[choices], rest[choices + 1], rest[choices + 2]], count as usize);
    let mut parts: Vec<Part> = Vec::new();
    let mut blocks = 0;
    for choice in rest[..choices].chunks_exact(2) {
        // Some files give all components the same id.
        let matches = |(i, c): (usize, &Component)| c.id == choice[0] && parts.iter().all(|p| p.component != i);
        let index = (0..frame.components.len()).find(|&i| matches((i, &frame.components[i])))?;
        let component = &mut frame.components[index];
        if component.quant.is_none() {
            component.quant = *tables.quant.get(component.table)?;
        }
        blocks += component.h * component.v;
        // A progressive scan needs only one table or none.
        let dc = tables.dc.get((choice[1] >> 4) as usize).and_then(|table| table.as_ref());
        let ac = tables.ac.get((choice[1] & 15) as usize).and_then(|table| table.as_ref());
        let coding = if !frame.progressive {
            Coding::Sequential { dc: dc?, ac: ac? }
        } else {
            let band = band?;
            match (band.is_dc(), band.refines) {
                (true, false) => Coding::Dc(dc?, band),
                (true, true) => Coding::RefineDc(band),
                (false, false) => Coding::Ac(ac?, band),
                (false, true) => Coding::RefineAc(ac?, band),
            }
        };
        parts.push(Part { component: index, coding, quant: component.quant?, last_dc: 0 });
    }
    if count > 1 && blocks > MAX_MCU_BLOCKS { None } else { Some(parts) }
}
