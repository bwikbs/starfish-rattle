//! PNG decoder, written from the PNG specification (third edition) and RFC 1950.
//! What it does with broken files follows Chrome, except that it shows all rows before the damage. Chrome shows about
//! 32 KB of data less, so nothing of a small file.

use crate::{SIGNATURE, crc32};
use starfish_inflate::inflate;

/// Straight RGBA8, row by row. `rgba.len() == width * height * 4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The signature is not PNG's.
    NotPng,
    /// `IHDR` or `PLTE` is missing, broken or not a combination of the specification, or there is an unknown
    /// critical chunk before the pixels.
    BadHeader,
    /// `width * height > max_pixels`.
    TooLarge,
    /// Not even one row could be decompressed.
    NoPixels,
}

/// The checked content of `IHDR`.
struct Header {
    width: u32,
    height: u32,
    /// Bits in a sample.
    depth: u32,
    color: u8,
    /// Samples in a pixel.
    channels: usize,
    interlaced: bool,
}

/// What gives the pixels their color and alpha besides their samples.
struct Colors {
    /// One for each index, if the image has a palette.
    palette: Vec<[u8; 4]>,
    /// The samples that are transparent, those of a gray image three times.
    key: Option<[u16; 3]>,
}

/// Every `dx`th pixel from `x0` on of every `dy`th row from `y0` on.
struct Pass {
    x0: u32,
    y0: u32,
    dx: u32,
    dy: u32,
}

const WHOLE: [Pass; 1] = [Pass { x0: 0, y0: 0, dx: 1, dy: 1 }];

/// PNG 8.2.
const ADAM7: [Pass; 7] = [
    Pass { x0: 0, y0: 0, dx: 8, dy: 8 },
    Pass { x0: 4, y0: 0, dx: 8, dy: 8 },
    Pass { x0: 0, y0: 4, dx: 4, dy: 8 },
    Pass { x0: 2, y0: 0, dx: 4, dy: 4 },
    Pass { x0: 0, y0: 2, dx: 2, dy: 4 },
    Pass { x0: 1, y0: 0, dx: 2, dy: 2 },
    Pass { x0: 0, y0: 1, dx: 1, dy: 2 },
];

/// The width and the height, from `IHDR` alone. `None` if `decode_rgba8` would refuse that too.
pub fn dimensions(data: &[u8]) -> Option<(u32, u32)> {
    let header = read_header(data).ok()?;
    Some((header.width, header.height))
}

/// Decodes every color type and bit depth, `tRNS` and Adam7. Colors are not converted (`gAMA`, `iCCP`).
/// If the data ends or breaks in the middle, the rows before that are there and the rest is transparent.
pub fn decode_rgba8(data: &[u8], max_pixels: u64) -> Result<Image, DecodeError> {
    let header = read_header(data)?;
    let pixels = header.width as u64 * header.height as u64;
    if pixels > max_pixels {
        return Err(DecodeError::TooLarge);
    }
    // More than a `Vec` can hold is too large whatever the caller allows.
    let size = pixels.checked_mul(4).and_then(|n| isize::try_from(n).ok()).ok_or(DecodeError::TooLarge)? as usize;
    let expected = header.filtered_len().ok_or(DecodeError::TooLarge)?;

    let mut chunks = Chunks { data, at: AFTER_IHDR };
    let (colors, first) = read_colors(&header, &mut chunks)?;
    let mut raw = decompress(first, &mut chunks, expected);

    // The first pass always has a row, so an image without one is known before its pixels take memory.
    let (first_row, _) = header.pass_size(&header.passes()[0]);
    if raw.len() <= header.row_len(first_row) || raw[0] > 4 {
        return Err(DecodeError::NoPixels);
    }
    let mut rgba = vec![0; size];
    draw(&header, &colors, &mut raw, &mut rgba);
    Ok(Image { width: header.width, height: header.height, rgba })
}

/// Where `IHDR` with its CRC ends.
const AFTER_IHDR: usize = 33;

fn read_header(data: &[u8]) -> Result<Header, DecodeError> {
    if !data.starts_with(&SIGNATURE) {
        return Err(DecodeError::NotPng);
    }
    let chunk = data.get(SIGNATURE.len()..AFTER_IHDR).ok_or(DecodeError::BadHeader)?;
    if chunk[..8] != *b"\0\0\0\x0DIHDR" || crc32(&chunk[4..21]) != be32(&chunk[21..]) {
        return Err(DecodeError::BadHeader);
    }
    let (width, height) = (be32(&chunk[8..]), be32(&chunk[12..]));
    let (depth, color, interlace) = (chunk[16], chunk[17], chunk[20]);
    let channels = match (color, depth) {
        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) => 1,
        (2, 8 | 16) => 3,
        (4, 8 | 16) => 2,
        (6, 8 | 16) => 4,
        _ => return Err(DecodeError::BadHeader),
    };
    let sizes = 1..=0x7FFF_FFFF;
    if !sizes.contains(&width) || !sizes.contains(&height) || chunk[18..20] != [0, 0] || interlace > 1 {
        return Err(DecodeError::BadHeader);
    }
    Ok(Header { width, height, depth: depth as u32, color, channels, interlaced: interlace == 1 })
}

impl Header {
    fn passes(&self) -> &'static [Pass] {
        if self.interlaced { &ADAM7 } else { &WHOLE }
    }

    /// How many columns and rows a pass has. If one is 0, there is nothing in the data for it.
    fn pass_size(&self, pass: &Pass) -> (usize, usize) {
        let columns = self.width.saturating_sub(pass.x0).div_ceil(pass.dx);
        let rows = self.height.saturating_sub(pass.y0).div_ceil(pass.dy);
        if columns == 0 { (0, 0) } else { (columns as usize, rows as usize) }
    }

    /// The bytes of a row without its filter type: at most 2^31 * 8.
    fn row_len(&self, columns: usize) -> usize {
        (columns * self.channels * self.depth as usize).div_ceil(8)
    }

    /// How long the decompressed data of the whole image is.
    fn filtered_len(&self) -> Option<usize> {
        let mut len = 0_usize;
        for pass in self.passes() {
            let (columns, rows) = self.pass_size(pass);
            len = len.checked_add(rows.checked_mul(1 + self.row_len(columns))?)?;
        }
        Some(len)
    }
}

struct Chunk<'a> {
    kind: [u8; 4],
    /// Shorter than it says if the file ends before.
    data: &'a [u8],
    /// It is all there and its CRC is right.
    intact: bool,
}

struct Chunks<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Chunks<'a> {
    fn next(&mut self) -> Option<Chunk<'a>> {
        let rest = &self.data[self.at..];
        let head: &[u8; 8] = rest.first_chunk()?;
        let end = (be32(head) as usize).saturating_add(8).min(rest.len());
        let crc = rest[end..].first_chunk::<4>();
        self.at += end + if crc.is_some() { 4 } else { rest.len() - end };
        Some(Chunk {
            kind: [head[4], head[5], head[6], head[7]],
            data: &rest[8..end],
            intact: crc.is_some_and(|crc| crc32(&rest[4..end]) == u32::from_be_bytes(*crc)),
        })
    }
}

/// Reads the chunks up to the first `IDAT` and returns that too.
fn read_colors<'a>(header: &Header, chunks: &mut Chunks<'a>) -> Result<(Colors, Chunk<'a>), DecodeError> {
    let mut plte: Option<&[u8]> = None;
    let mut trns: Option<&[u8]> = None;
    let first = loop {
        let chunk = chunks.next().ok_or(DecodeError::NoPixels)?;
        match &chunk.kind {
            b"IDAT" => break chunk,
            b"IEND" => return Err(DecodeError::NoPixels),
            // It is checked in every image, also where it would be only a suggestion.
            b"PLTE" => {
                if !chunk.intact || plte.is_some() || !(3..=768).contains(&chunk.data.len()) {
                    return Err(DecodeError::BadHeader);
                }
                plte = Some(chunk.data);
            }
            b"tRNS" => {
                let usable = match header.color {
                    0 => chunk.data.len() >= 2,
                    2 => chunk.data.len() >= 6,
                    3 => plte.is_some() && (1..=256).contains(&chunk.data.len()),
                    _ => false,
                };
                if usable && chunk.intact && trns.is_none() {
                    trns = Some(chunk.data);
                }
            }
            // A critical chunk (5.4), and nobody can tell what it means for the pixels.
            [name, ..] if name & 0x20 == 0 => return Err(DecodeError::BadHeader),
            _ => {}
        }
    };

    let mut colors = Colors { palette: Vec::new(), key: None };
    if header.color == 3 {
        let entries = plte.ok_or(DecodeError::BadHeader)?.chunks_exact(3);
        let alphas = trns.unwrap_or(&[]);
        colors.palette = entries.enumerate().map(|(i, c)| [c[0], c[1], c[2], *alphas.get(i).unwrap_or(&255)]).collect();
        // An index beyond the palette is an error (11.2.2). It gives the last color.
        let last = colors.palette[colors.palette.len() - 1];
        colors.palette.resize(256, last);
    } else if let Some(trns) = trns {
        let sample = |i: usize| {
            let value = u16::from_be_bytes([trns[2 * i], trns[2 * i + 1]]);
            if header.depth == 16 { value } else { value & 0xFF }
        };
        colors.key = Some(if header.color == 0 { [sample(0); 3] } else { [sample(0), sample(1), sample(2)] });
    }
    Ok((colors, first))
}

/// The first `expected` bytes of what the `IDAT`s hold, or as many as there are. The Adler-32 after them is not
/// checked: a wrong one would change nothing, since the rows are shown anyway.
fn decompress(first: Chunk, chunks: &mut Chunks, expected: usize) -> Vec<u8> {
    // Blocks without output could go on for the whole file, which takes long.
    let most = expected.saturating_mul(2).saturating_add(65_536);
    let mut zlib = Vec::new();
    let mut next = Some(first);
    while let Some(chunk) = next
        && chunk.kind == *b"IDAT"
    {
        let n = chunk.data.len().min(most - zlib.len());
        zlib.extend_from_slice(&chunk.data[..n]);
        // Chrome uses what a chunk with a wrong CRC holds, but nothing after it.
        if !chunk.intact || zlib.len() == most {
            break;
        }
        next = chunks.next();
    }

    match zlib.first_chunk::<2>() {
        // Deflate with a window of at most 32 KiB and without a dictionary (RFC 1950, 2.2).
        Some(&[cmf, flags])
            if cmf & 0x0F == 8 && cmf >> 4 <= 7 && flags & 0x20 == 0 && u16::from_be_bytes([cmf, flags]) % 31 == 0 =>
        {
            inflate(&zlib[2..], expected).data
        }
        _ => Vec::new(),
    }
}

/// Draws the rows of `raw`, up to its end or a filter that does not exist.
fn draw(header: &Header, colors: &Colors, raw: &mut [u8], rgba: &mut [u8]) {
    let (width, height) = (header.width as usize, header.height as usize);
    // The filters work on bytes and count at least 1 to a pixel (9.2).
    let bpp = header.row_len(1);
    let mut at = 0;
    for pass in header.passes() {
        let (columns, rows) = header.pass_size(pass);
        let row_len = header.row_len(columns);
        let (x0, y0) = (pass.x0 as usize, pass.y0 as usize);
        let (dx, dy) = (pass.dx as usize, pass.dy as usize);
        let nothing = vec![0; if rows == 0 { 0 } else { row_len }];
        let mut line = vec![0; if dx == 1 { 0 } else { columns * 4 }];
        for y in 0..rows {
            if raw.len() - at <= row_len {
                return;
            }
            let (before, after) = raw.split_at_mut(at);
            let (kind, row) = after[..1 + row_len].split_at_mut(1);
            let above = if y == 0 { &nothing[..] } else { &before[at - row_len..] };
            if !unfilter(kind[0], bpp, above, row) {
                return;
            }
            at += 1 + row_len;

            let top = y0 + y * dy;
            if dx == 1 {
                expand(header, colors, row, &mut rgba[top * width * 4..][..width * 4]);
                continue;
            }
            expand(header, colors, row, &mut line);
            // A pixel also fills those that later passes bring, so that a cut image has no holes.
            for y in top..(top + dy - y0).min(height) {
                let out = &mut rgba[y * width * 4..][..width * 4];
                for (i, pixel) in line.chunks_exact(4).enumerate() {
                    let left = x0 + i * dx;
                    let right = (left + dx - x0).min(width);
                    for to in out[left * 4..right * 4].chunks_exact_mut(4) {
                        to.copy_from_slice(pixel);
                    }
                }
            }
        }
    }
}

/// Undoes the filter of a row (9.2). `false` if there is no such filter.
fn unfilter(kind: u8, bpp: usize, above: &[u8], row: &mut [u8]) -> bool {
    match kind {
        0 => {}
        1 => {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
        }
        2 => {
            for (value, up) in row.iter_mut().zip(above) {
                *value = value.wrapping_add(*up);
            }
        }
        3 => {
            for i in 0..row.len() {
                let left = if i < bpp { 0 } else { row[i - bpp] };
                row[i] = row[i].wrapping_add(((left as u16 + above[i] as u16) / 2) as u8);
            }
        }
        4 => {
            for i in 0..row.len() {
                let (left, corner) = if i < bpp { (0, 0) } else { (row[i - bpp], above[i - bpp]) };
                row[i] = row[i].wrapping_add(paeth(left, above[i], corner));
            }
        }
        _ => return false,
    }
    true
}

/// PNG 9.4.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (left as i16, up as i16, corner as i16);
    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    if pa <= pb && pa <= pc {
        left
    } else if pb <= pc {
        up
    } else {
        corner
    }
}

/// Converts the packed samples of a row to RGBA8, as many pixels as `out` has.
fn expand(header: &Header, colors: &Colors, row: &[u8], out: &mut [u8]) {
    if (header.color, header.depth) == (6, 8) {
        out.copy_from_slice(row);
        return;
    }
    let depth = header.depth as usize;
    let sample = |i: usize| match depth {
        16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
        8 => row[i] as u16,
        _ => (row[i * depth / 8] >> (8 - depth - i * depth % 8)) as u16 & ((1 << depth) - 1),
    };
    // The nearest 8-bit value (13.12).
    let to8 = |value: u16| match depth {
        16 => ((value as u32 * 255 + 32_895) >> 16) as u8,
        _ => (value * (255 / ((1 << depth) - 1))) as u8,
    };
    let alpha = |samples: [u16; 3]| if colors.key == Some(samples) { 0 } else { 255 };
    for (x, pixel) in out.chunks_exact_mut(4).enumerate() {
        let i = x * header.channels;
        let first = sample(i);
        let rgba = match header.color {
            0 => [to8(first), to8(first), to8(first), alpha([first; 3])],
            3 => colors.palette[first as usize],
            4 => [to8(first), to8(first), to8(first), to8(sample(i + 1))],
            _ => {
                let (green, blue) = (sample(i + 1), sample(i + 2));
                let alpha = if header.color == 6 { to8(sample(i + 3)) } else { alpha([first, green, blue]) };
                [to8(first), to8(green), to8(blue), alpha]
            }
        };
        pixel.copy_from_slice(&rgba);
    }
}

/// `bytes` has at least 4.
fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_more_is_decompressed_than_the_image_needs() {
        // A stored block of 1000 bytes.
        let mut zlib = vec![0x78, 0x01, 1, 0xE8, 0x03, 0x17, 0xFC];
        zlib.resize(7 + 1000, 5);
        let first = Chunk { kind: *b"IDAT", data: &zlib, intact: true };
        assert_eq!(decompress(first, &mut Chunks { data: &[], at: 0 }, 20), [5; 20]);
    }
}
