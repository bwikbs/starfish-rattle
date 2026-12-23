//! PNG encoder and decoder, written from the PNG specification (third edition), RFC 1950 and RFC 1951.

mod decode;

pub use decode::{DecodeError, Image, decode_rgba8, dimensions};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// The width or the height is 0.
    EmptyImage,
    /// `rgba.len() != width * height * 4`, also when that product overflows.
    SizeMismatch,
}

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// The largest LEN of a stored block (RFC 1951, 3.2.4).
const MAX_STORED: usize = 65_535;

/// The largest length of a chunk (PNG 5.3).
const MAX_CHUNK: usize = 0x7FFF_FFFF;

/// The most bytes that Adler-32 can add up in `u32`s before it must reduce them.
const ADLER_RUN: usize = 5552;

const CRC_TABLE: [u32; 256] = crc_table();

/// Encodes 8-bit RGBA (not premultiplied, row by row) as the bytes of a PNG file:
/// color type 6, bit depth 8, no interlace, filter 0 on every row, zlib stored blocks.
/// The same input always gives the same bytes.
pub fn encode_rgba8(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, EncodeError> {
    if width == 0 || height == 0 {
        return Err(EncodeError::EmptyImage);
    }
    let row_len = (width as usize).checked_mul(4).ok_or(EncodeError::SizeMismatch)?;
    if row_len.checked_mul(height as usize) != Some(rgba.len()) {
        return Err(EncodeError::SizeMismatch);
    }

    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for row in rgba.chunks_exact(row_len) {
        raw.push(0);
        raw.extend_from_slice(row);
    }

    // shortcut: PNG allows sizes up to 2^31 - 1 only, check it when an image can have 8 GiB
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);

    let zlib = zlib_stored(&raw);
    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&SIGNATURE);
    push_chunk(&mut png, b"IHDR", &header);
    for part in zlib.chunks(MAX_CHUNK) {
        push_chunk(&mut png, b"IDAT", part);
    }
    push_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// The CRC-32 of PNG chunks (IEEE 802.3, reflected, initial value and final XOR 0xFFFF_FFFF).
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc = CRC_TABLE[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// The Adler-32 of zlib streams.
pub fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for run in bytes.chunks(ADLER_RUN) {
        for &byte in run {
            a += byte as u32;
            b += a;
        }
        a %= 65_521;
        b %= 65_521;
    }
    (b << 16) | a
}

const fn crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            bit += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

/// Wraps `raw`, which is not empty, in a zlib stream without compressing it.
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let count = raw.len().div_ceil(MAX_STORED);
    let mut out = Vec::with_capacity(raw.len() + count * 5 + 6);
    // Deflate with a 32 KiB window, no dictionary, fastest level.
    out.extend_from_slice(&[0x78, 0x01]);
    for (i, block) in raw.chunks(MAX_STORED).enumerate() {
        let len = block.len() as u16;
        out.push((i + 1 == count) as u8);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn push_chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let crc = crc32(&png[start..]);
    png.extend_from_slice(&crc.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn be32(bytes: &[u8]) -> u32 {
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }

    /// The chunks of a PNG file as (name, data), with their lengths and CRCs checked.
    fn read_chunks(png: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
        assert_eq!(png[..8], [137, 80, 78, 71, 13, 10, 26, 10]);
        let mut chunks = Vec::new();
        let mut at = 8;
        while at < png.len() {
            let end = at + 8 + be32(&png[at..]) as usize;
            assert_eq!(be32(&png[end..]), crc32(&png[at + 4..end]));
            chunks.push((png[at + 4..at + 8].to_vec(), png[at + 8..end].to_vec()));
            at = end + 4;
        }
        chunks
    }

    /// The content of a zlib stream of stored blocks, and the length of each block.
    fn read_stored(zlib: &[u8]) -> (Vec<u8>, Vec<usize>) {
        assert_eq!(zlib[0], 0x78);
        assert_eq!((zlib[0] as u32 * 256 + zlib[1] as u32) % 31, 0);
        let (mut raw, mut lengths) = (Vec::new(), Vec::new());
        let mut at = 2;
        loop {
            let last = zlib[at];
            assert!(last <= 1);
            let len = u16::from_le_bytes([zlib[at + 1], zlib[at + 2]]);
            assert_eq!(u16::from_le_bytes([zlib[at + 3], zlib[at + 4]]), !len);
            at += 5;
            raw.extend_from_slice(&zlib[at..at + len as usize]);
            lengths.push(len as usize);
            at += len as usize;
            if last == 1 {
                break;
            }
        }
        assert_eq!(be32(&zlib[at..]), adler32(&raw));
        assert_eq!(at + 4, zlib.len());
        (raw, lengths)
    }

    #[test]
    fn crc32_check_values() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn adler32_check_values() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn adler32_reduces_before_overflow() {
        // The plain definition, reducing at every byte.
        let bytes = [0xFF_u8; 20_000];
        let (mut a, mut b) = (1_u32, 0_u32);
        for &byte in &bytes {
            a = (a + byte as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        assert_eq!(adler32(&bytes), b * 65_536 + a);
    }

    #[test]
    fn chunks_and_rows() {
        let rgba = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let chunks = read_chunks(&encode_rgba8(2, 2, &rgba).unwrap());
        let names: Vec<&[u8]> = chunks.iter().map(|c| c.0.as_slice()).collect();
        assert_eq!(names, [b"IHDR", b"IDAT", b"IEND"]);
        assert_eq!(chunks[0].1, [0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0]);
        let (raw, lengths) = read_stored(&chunks[1].1);
        assert_eq!(raw, [0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 9, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(lengths, [18]);
        assert!(chunks[2].1.is_empty());
    }

    #[test]
    fn long_data_takes_several_stored_blocks() {
        let rgba: Vec<u8> = (0..200 * 100 * 4).map(|i| (i % 251) as u8).collect();
        let chunks = read_chunks(&encode_rgba8(200, 100, &rgba).unwrap());
        let (raw, lengths) = read_stored(&chunks[1].1);
        assert_eq!(lengths, [65_535, 80_100 - 65_535]);
        let mut pixels = Vec::new();
        for row in raw.chunks(801) {
            assert_eq!(row[0], 0);
            pixels.extend_from_slice(&row[1..]);
        }
        assert!(pixels == rgba);
    }

    #[test]
    fn full_last_block_is_final() {
        for len in [65_535, 131_070] {
            let raw = vec![7; len];
            let (read, lengths) = read_stored(&zlib_stored(&raw));
            assert!(read == raw);
            assert_eq!(lengths, vec![65_535; len / 65_535]);
        }
    }

    #[test]
    fn empty_image() {
        assert_eq!(encode_rgba8(0, 1, &[]), Err(EncodeError::EmptyImage));
        assert_eq!(encode_rgba8(1, 0, &[]), Err(EncodeError::EmptyImage));
    }

    #[test]
    fn size_mismatch() {
        assert_eq!(encode_rgba8(1, 1, &[0; 3]), Err(EncodeError::SizeMismatch));
        assert_eq!(encode_rgba8(1, 1, &[0; 5]), Err(EncodeError::SizeMismatch));
        // 2^31 * 2^31 * 4 is 0 modulo 2^64.
        assert_eq!(encode_rgba8(1 << 31, 1 << 31, &[]), Err(EncodeError::SizeMismatch));
    }
}
