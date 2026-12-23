//! JPEG decoder for baseline, extended sequential and progressive files with Huffman codes and 8 bits, written from
//! ITU T.81.
//!
//! Based in part on the work of the Independent JPEG Group: it follows libjpeg-turbo 2.1.5, rewritten in Rust and
//! changed, for the pixels and for damaged data, which the specification leaves open. A line at each part names the
//! original file. See README.ijg here for the terms, and NOTICE.

mod idct;
mod pixels;
mod progressive;
mod scan;

use idct::idct;
use scan::{Huffman, scan};

/// Straight RGBA8, row by row. The alpha is 255, but 0 for rows that are missing. `rgba.len() == width * height * 4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// It does not start with `FF D8`.
    NotJpeg,
    /// The frame or a table is broken or missing.
    BadHeader,
    /// Arithmetic coding, lossless, 12 bits, hierarchical, 2 components, a height that comes later (`DNL`)
    /// or sampling factors that do not divide the largest one.
    Unsupported,
    /// `width * height > max_pixels`.
    TooLarge,
    /// There is no scan, or not even one row in it.
    NoPixels,
}

/// The most scans of a progressive file that are read, so that a small file cannot take long.
const MAX_SCANS: usize = 100;

/// The most blocks in an MCU of several components (B.2.3).
const MAX_MCU_BLOCKS: usize = 10;

/// Where the coefficients of the file go in a block (figure A.6). A run can lead up to 15 beyond the block.
/// The 16 more entries follow libjpeg's jutils.c.
const ZIGZAG: [u8; 80] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, //
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, //
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, //
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63, //
    63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63,
];

struct Component {
    id: u8,
    /// Sampling factors, 1 to 4.
    h: usize,
    v: usize,
    /// The number of its quantization table.
    table: usize,
    /// That table as it was at the first scan of the component.
    quant: Option<[u16; 64]>,
    /// The samples that belong to the image.
    width: usize,
    height: usize,
    /// The samples of whole MCUs, `stride` in a row. Empty before the first scan, and as long as there are `blocks`.
    plane: Vec<u8>,
    stride: usize,
    /// How many samples `plane` has.
    size: usize,
    /// The coefficients of a progressive file, which need all scans before they are samples.
    blocks: Vec<[i16; 64]>,
    /// The rows of MCUs that were read before the file ended.
    rows: usize,
}

struct Frame {
    progressive: bool,
    width: usize,
    height: usize,
    max_h: usize,
    max_v: usize,
    /// How many MCUs of all components are in a row, and how many rows of them there are.
    mcus: (usize, usize),
    components: Vec<Component>,
}

impl Component {
    fn allocate(&mut self, progressive: bool) {
        if progressive && self.blocks.is_empty() {
            self.blocks = vec![[0; 64]; self.size / 64];
        } else if !progressive && self.plane.is_empty() {
            // Gray, for what is missing.
            self.plane = vec![128; self.size];
        }
    }

    /// Makes the samples, if that is not done yet. The coefficients do not stay, since both of all components
    /// and the pixels would take too much memory.
    fn finish(&mut self) {
        let blocks = std::mem::take(&mut self.blocks);
        self.allocate(false);
        let Some(quant) = &self.quant else { return };
        for (i, block) in blocks.iter().enumerate() {
            let columns = self.stride / 8;
            let to = i / columns * 8 * self.stride + i % columns * 8;
            idct(block, quant, &mut self.plane[to..], self.stride);
        }
    }
}

impl Frame {
    /// How many components had no scan yet.
    fn unscanned(&self) -> usize {
        self.components.iter().filter(|c| c.quant.is_none()).count()
    }

    /// How many rows of pixels all components have. The last ones before a missing row of MCUs are left out if a filter
    /// needs samples of that, like libjpeg's jdmainct.c does it.
    fn shown_rows(&self) -> usize {
        let mcus = self.components.iter().map(|c| c.rows).min().unwrap_or(0);
        if mcus == self.mcus.1 {
            return self.height;
        }
        let is_filtered = |c: &Component| pixels::is_filtered_down(c, self.max_h / c.h, self.max_v / c.v);
        let filtered = self.components.iter().any(is_filtered);
        (mcus * 8 * self.max_v).saturating_sub(if filtered { self.max_v } else { 0 })
    }
}

#[derive(Default)]
struct Tables {
    /// In the order of a block, not of the file.
    quant: [Option<[u16; 64]>; 4],
    dc: [Option<Huffman>; 4],
    ac: [Option<Huffman>; 4],
    /// MCUs between restart markers, 0 if there are none.
    restart_interval: usize,
    jfif: bool,
    /// The color transform that `APP14` tells.
    adobe: Option<u8>,
}

/// The width and the height, from the frame header alone. `None` if there is none that could be decoded.
/// Also for progressive files.
pub fn dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        let segment = Segment::read(data, at)?;
        if let 0xC0..=0xC2 = segment.marker {
            let frame = read_frame(&segment).ok()?;
            return Some((frame.width as u32, frame.height as u32));
        }
        if let 0xD8..=0xDA = segment.marker {
            return None;
        }
        at = segment.end;
    }
}

/// Decodes 1, 3 and 4 components as gray, YCbCr or RGB, and YCCK or CMYK, which are taken as inverted, like Chrome does.
/// Profiles (`ICC_PROFILE`) and the EXIF orientation are ignored.
/// If the data breaks in the middle, what comes before that is there and the rest is gray. If the file ends there, the
/// rest is transparent. Of a progressive file, that is only what has no DC values yet. It is shown as it is, while
/// Chrome smooths the blocks if a part of the coefficients is missing.
/// A component that has more than one scan shows the first one, where Chrome shows the last.
pub fn decode_rgba8(data: &[u8], max_pixels: u64) -> Result<Image, DecodeError> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(DecodeError::NotJpeg);
    }
    let mut tables = Tables::default();
    let mut frame: Option<Frame> = None;
    let mut at = 2;
    let mut scans = 0;
    let mut drawn = false;
    let mut cut = false;
    loop {
        let Some(segment) = Segment::read(data, at) else {
            cut = true;
            break;
        };
        at = segment.end;
        let result = match (segment.marker, &mut frame) {
            (0xD9, _) => break,
            (0xDA, Some(frame)) => {
                let result = scan(data, &segment, frame, &tables);
                if let Ok(end) = result {
                    drawn |= end > at;
                    at = end;
                    scans += 1;
                    let last = if frame.progressive { scans == MAX_SCANS } else { frame.unscanned() == 0 };
                    if last {
                        cut = next_marker(data, at).is_none();
                        break;
                    }
                }
                result.map(|_| ())
            }
            (0xC0..=0xC2, None) => read_frame(&segment).and_then(|new| {
                if new.width as u64 * new.height as u64 > max_pixels {
                    return Err(DecodeError::TooLarge);
                }
                frame = Some(new);
                Ok(())
            }),
            (marker, _) => tables.read(marker, segment.body),
        };
        // As soon as there are pixels, what is broken only ends them.
        if let Err(error) = result {
            if drawn {
                break;
            }
            return Err(error);
        }
    }

    let Some(mut frame) = frame.filter(|_| drawn) else { return Err(DecodeError::NoPixels) };
    for component in &mut frame.components {
        // Without a DC scan before the end of the image, a component is gray.
        if !cut && component.rows == 0 {
            component.rows = frame.mcus.1;
        }
    }
    let rows = frame.shown_rows();
    if rows == 0 {
        return Err(DecodeError::NoPixels);
    }
    for component in &mut frame.components {
        component.finish();
    }
    let rgba = pixels::draw(&frame, rows, pixels::Color::of(&frame, &tables));
    Ok(Image { width: frame.width as u32, height: frame.height as u32, rgba })
}

/// The first marker from `at` on, and where what follows it starts. Follows libjpeg's jdmarker.c.
fn next_marker(data: &[u8], mut at: usize) -> Option<(u8, usize)> {
    loop {
        at += data.get(at..)?.iter().position(|&b| b == 0xFF)?;
        // There can be more of them to fill up (B.1.1.2).
        at += data[at..].iter().position(|&b| b != 0xFF)?;
        if data[at] != 0 {
            return Some((data[at], at + 1));
        }
    }
}

struct Segment<'a> {
    marker: u8,
    /// Without its length.
    body: &'a [u8],
    /// Where it ends in the file.
    end: usize,
}

impl<'a> Segment<'a> {
    /// The next segment from `at` on. `None` if the file ends before the segment does.
    fn read(data: &'a [u8], at: usize) -> Option<Segment<'a>> {
        let (marker, start) = next_marker(data, at)?;
        if let 0x01 | 0xD0..=0xD9 = marker {
            return Some(Segment { marker, body: &[], end: start });
        }
        let len = u16::from_be_bytes(*data.get(start..)?.first_chunk()?) as usize;
        let body = data.get(start + 2..start + len)?;
        Some(Segment { marker, body, end: start + len })
    }
}

/// B.2.2. What is refused follows libjpeg's jdmarker.c and jdsample.c.
fn read_frame(segment: &Segment) -> Result<Frame, DecodeError> {
    let &[bits, h1, h0, w1, w0, count, ref parameters @ ..] = segment.body else {
        return Err(DecodeError::BadHeader);
    };
    let (width, height) = (u16::from_be_bytes([w1, w0]) as usize, u16::from_be_bytes([h1, h0]) as usize);
    if parameters.len() != count as usize * 3 || count == 0 || width == 0 {
        return Err(DecodeError::BadHeader);
    }
    if bits != 8 || height == 0 || !matches!(count, 1 | 3 | 4) {
        return Err(DecodeError::Unsupported);
    }
    let factors = || parameters.chunks_exact(3).map(|p| ((p[1] >> 4) as usize, (p[1] & 15) as usize));
    if factors().any(|(h, v)| !(1..=4).contains(&h) || !(1..=4).contains(&v)) {
        return Err(DecodeError::BadHeader);
    }
    let max_h = factors().map(|(h, _)| h).max().unwrap_or(1);
    let max_v = factors().map(|(_, v)| v).max().unwrap_or(1);
    if factors().any(|(h, v)| max_h % h != 0 || max_v % v != 0) {
        return Err(DecodeError::Unsupported);
    }
    let mcus = (width.div_ceil(8 * max_h), height.div_ceil(8 * max_v));
    let components = parameters.chunks_exact(3).zip(factors()).map(|(p, (h, v))| Component {
        id: p[0],
        h,
        v,
        table: p[2] as usize,
        quant: None,
        width: (width * h).div_ceil(max_h),
        height: (height * v).div_ceil(max_v),
        plane: Vec::new(),
        stride: mcus.0 * h * 8,
        size: mcus.0 * h * 8 * mcus.1 * v * 8,
        blocks: Vec::new(),
        rows: 0,
    });
    Ok(Frame { progressive: segment.marker == 0xC2, width, height, max_h, max_v, mcus, components: components.collect() })
}

impl Tables {
    /// Takes in every segment but frames and scans. `APP0` and `APP14` follow libjpeg's jdmarker.c.
    fn read(&mut self, marker: u8, body: &[u8]) -> Result<(), DecodeError> {
        match marker {
            0xC4 => self.read_huffman(body).ok_or(DecodeError::BadHeader),
            0xDB => self.read_quant(body).ok_or(DecodeError::BadHeader),
            0xDD => {
                let interval: [u8; 2] = body.try_into().map_err(|_| DecodeError::BadHeader)?;
                self.restart_interval = u16::from_be_bytes(interval) as usize;
                Ok(())
            }
            0xE0 => {
                self.jfif |= body.len() >= 14 && body.starts_with(b"JFIF\0");
                Ok(())
            }
            0xEE => {
                if body.len() >= 12 && body.starts_with(b"Adobe") {
                    self.adobe = Some(body[11]);
                }
                Ok(())
            }
            // The other kinds of frames, and what only they have.
            0xC3 | 0xC5..=0xCB | 0xCD..=0xCF | 0xDE | 0xDF => Err(DecodeError::Unsupported),
            // TEM, DAC, RST, DNL, APP and COM.
            0x01 | 0xCC | 0xD0..=0xD7 | 0xDC | 0xE1..=0xEF | 0xFE => Ok(()),
            // A second frame or start of an image, a scan before the frame, and what is reserved.
            _ => Err(DecodeError::BadHeader),
        }
    }

    /// B.2.4.1. `None` if it is broken.
    fn read_quant(&mut self, mut body: &[u8]) -> Option<()> {
        while let Some((&head, rest)) = body.split_first() {
            let size = match head >> 4 {
                0 => 1,
                1 => 2,
                _ => return None,
            };
            let values = rest.get(..64 * size)?;
            let mut table = [0; 64];
            for (value, &to) in values.chunks_exact(size).zip(&ZIGZAG) {
                table[to as usize] = value.iter().fold(0, |all, &byte| all << 8 | byte as u16);
            }
            *self.quant.get_mut((head & 15) as usize)? = Some(table);
            body = &rest[64 * size..];
        }
        Some(())
    }

    /// B.2.4.2. `None` if it is broken.
    fn read_huffman(&mut self, mut body: &[u8]) -> Option<()> {
        while let Some((&head, rest)) = body.split_first() {
            let counts: &[u8; 16] = rest.first_chunk()?;
            let total: usize = counts.iter().map(|&n| n as usize).sum();
            let values = rest.get(16..16 + total)?;
            let tables = match head >> 4 {
                // The difference of two DC values has at most 15 bits.
                0 if values.iter().all(|&v| v <= 15) => &mut self.dc,
                1 => &mut self.ac,
                _ => return None,
            };
            *tables.get_mut((head & 15) as usize)? = Some(Huffman::new(counts, values)?);
            body = &rest[16 + total..];
        }
        Some(())
    }
}
