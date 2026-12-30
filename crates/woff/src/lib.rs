//! Takes a TrueType file out of its WOFF 1 (<https://www.w3.org/TR/WOFF/>) or WOFF2. What is refused is as measured in Chrome.

mod woff2;

use starfish_inflate::{End, inflate};

/// The most bytes of the font in one file.
pub const MAX_FONT: usize = 16 * 1024 * 1024;
/// As many as the reader of the font takes. Each is compared with all others.
const MAX_TABLES: usize = 64;

/// The TrueType file in a WOFF or WOFF2, or `data` itself if it is none. `left` is how many bytes all fonts of a page may
/// still have. It goes down by what the file says that it has, also for one that is refused then. `None` for a file that
/// is damaged or too large.
pub fn to_sfnt(data: Vec<u8>, left: &mut usize) -> Option<Vec<u8>> {
    if data.starts_with(b"wOF2") {
        return woff2::to_sfnt(&data, left);
    }
    if !data.starts_with(b"wOFF") {
        *left = left.checked_sub(data.len())?;
        return Some(data);
    }
    let count = usize::from(u16_at(&data, 12)?);
    if u32_at(&data, 8)? != data.len() || u16_at(&data, 14)? != 0 || count > MAX_TABLES {
        return None;
    }
    let mut tables: Vec<Table> = Vec::new();
    let mut total = 12 + 16 * count;
    for i in 0..count {
        let at = 44 + 20 * i;
        let [start, packed, length] = [u32_at(&data, at + 4)?, u32_at(&data, at + 8)?, u32_at(&data, at + 12)?];
        let table = Table { tag: data.get(at..at + 4)?, check: data.get(at + 16..at + 20)?, start, end: start.checked_add(packed)?, length };
        let is_apart = |t: &Table| t.tag != table.tag && (t.end <= table.start || table.end <= t.start);
        if packed > length || start < 44 + 20 * count || !tables.iter().all(is_apart) {
            return None;
        }
        total = total.checked_add(length.checked_next_multiple_of(4)?)?;
        tables.push(table);
    }
    if total != u32_at(&data, 16)? || total > MAX_FONT {
        return None;
    }
    *left = left.checked_sub(total)?;

    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&data[4..8]);
    out.extend_from_slice(&data[12..14]);
    out.extend_from_slice(&[0; 6]);
    let mut place = 12 + 16 * count;
    for t in &tables {
        out.extend_from_slice(t.tag);
        out.extend_from_slice(t.check);
        out.extend_from_slice(&(place as u32).to_be_bytes());
        out.extend_from_slice(&(t.length as u32).to_be_bytes());
        place += t.length.next_multiple_of(4);
    }
    for t in &tables {
        let table = data.get(t.start..t.end)?;
        if table.len() == t.length {
            out.extend_from_slice(table);
        } else {
            out.extend_from_slice(&unpack(table, t.length)?);
        }
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

struct Table<'a> {
    tag: &'a [u8],
    check: &'a [u8],
    start: usize,
    end: usize,
    /// Without its packing.
    length: usize,
}

/// A zlib stream (RFC 1950) of exactly `length` bytes.
fn unpack(data: &[u8], length: usize) -> Option<Vec<u8>> {
    let head = u16_at(data, 0)?;
    // Deflate, and without a dictionary.
    if head >> 8 & 0x0F != 8 || head % 31 != 0 || head & 0x20 != 0 {
        return None;
    }
    let out = inflate(&data[2..], length);
    let is_whole = out.end == End::Done && out.data.len() == length && u32_at(data, 2 + out.used)? == adler32(&out.data);
    is_whole.then_some(out.data)
}

fn adler32(data: &[u8]) -> usize {
    let (mut a, mut b) = (1_u32, 0_u32);
    // No sum of so many goes over 32 bits.
    for part in data.chunks(5552) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        (a, b) = (a % 65521, b % 65521);
    }
    (b << 16 | a) as usize
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(*data.get(at..)?.first_chunk()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(*data.get(at..)?.first_chunk()?) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts/");

    fn read(name: &str) -> Vec<u8> {
        std::fs::read(format!("{FONTS}{name}")).unwrap()
    }

    /// The page may have as much as one wants.
    fn unpacked(data: Vec<u8>) -> Option<Vec<u8>> {
        to_sfnt(data, &mut { usize::MAX })
    }

    /// Where the entry of a table is.
    fn entry(data: &[u8], tag: &[u8; 4]) -> usize {
        (44..).step_by(20).find(|&at| &data[at..at + 4] == tag).unwrap()
    }

    /// `400.woff` with other numbers of 4 bytes at these places.
    fn with(changes: &[(usize, usize)]) -> Vec<u8> {
        let mut data = read("400.woff");
        for &(at, value) in changes {
            data[at..at + 4].copy_from_slice(&(value as u32).to_be_bytes());
        }
        data
    }

    #[test]
    fn a_woff_has_the_font_in_it() {
        let (packed, plain) = (unpacked(read("400.woff")).unwrap(), read("400.ttf"));
        // Without the numbers for a binary search, which nothing reads.
        assert_eq!((&packed[..6], &packed[12..]), (&plain[..6], &plain[12..]));
        assert_eq!(unpacked(plain.clone()), Some(plain));
        assert_eq!(unpacked(Vec::new()), Some(Vec::new()));
    }

    /// Each as in Chrome.
    #[test]
    fn what_lies_is_refused() {
        let good = read("400.woff");
        let at = |place: usize| u32_at(&good, place).unwrap();
        let [glyf, hhea, name, post] = [b"glyf", b"hhea", b"name", b"post"].map(|tag| entry(&good, tag));
        let end = at(glyf + 4) + at(glyf + 8);
        for (what, data) in [
            ("nothing in it", good[..44].to_vec()),
            ("cut", good[..good.len() - 4].to_vec()),
            ("longer than it says", [&good[..], &[0; 4]].concat()),
            ("shorter than it says", with(&[(8, good.len() + 4)])),
            ("less in all", with(&[(16, 0)])),
            ("more in all", with(&[(16, at(16) + 4)])),
            ("reserved", with(&[(12, at(12) + 1)])),
            // These two are the same in all.
            ("unpacks to more", with(&[(glyf + 12, at(glyf + 12) - 1)])),
            ("unpacks to less", with(&[(hhea + 12, at(hhea + 12) - 1), (hhea + 8, at(hhea + 12) - 2)])),
            ("larger when packed", with(&[(hhea + 8, at(hhea + 12) + 1)])),
            ("another check", with(&[(end - 4, at(end - 4) ^ 1)])),
            ("no deflate", with(&[(at(glyf + 4), at(at(glyf + 4)) ^ 0x0100_0000)])),
            ("a table twice", with(&[(name, at(post))])),
            ("tables that overlap", with(&[(post + 4, at(hhea + 4))])),
            ("outside", with(&[(glyf + 4, good.len())])),
            ("in the head", with(&[(hhea + 4, 40)])),
            ("the end of memory", with(&[(glyf + 4, 0xFFFF_FFFF), (glyf + 8, 0xFFFF_FFFF), (glyf + 12, 0xFFFF_FFFF)])),
        ] {
            assert_eq!(unpacked(data), None, "{what}");
        }
        // The check sums of the tables are not looked at.
        assert!(unpacked(with(&[(glyf + 16, 7)])).is_some());
    }

    /// `made` with this in the place of the first table, which has so many bytes without its packing.
    fn with_stream(stream: &[u8], length: usize) -> Vec<u8> {
        let mut out = made(1, stream.len());
        out[64..].copy_from_slice(stream);
        out[16..20].copy_from_slice(&(28 + length.next_multiple_of(4) as u32).to_be_bytes());
        out[56..60].copy_from_slice(&(length as u32).to_be_bytes());
        out
    }

    #[test]
    fn what_a_stream_says_is_true() {
        // 100 times `a`, and four bytes that are not packed.
        let good = [0x78, 0xda, 0x4b, 0x4c, 0xa4, 0x3d, 0x00, 0x00, 0x7a, 0x47, 0x25, 0xe5];
        let longer = [0x78, 0x01, 0x01, 0x04, 0x00, 0xfb, 0xff, 0x61, 0x61, 0x61, 0x61, 0x03, 0xce, 0x01, 0x85];
        let with = |head: [u8; 2]| [&head[..], &good[2..]].concat();
        assert_eq!(unpacked(with_stream(&good, 100)).map(|font| font[28..] == [b'a'; 100]), Some(true));
        for (what, data) in [
            ("one less", with_stream(&good, 99)),
            ("one more", with_stream(&good, 101)),
            ("a dictionary", with_stream(&with([0x78, 0x20]), 100)),
            ("another way to pack", with_stream(&with([0x79, 0x18]), 100)),
            ("a wrong head", with_stream(&with([0x78, 0xdb]), 100)),
            ("longer when packed", with_stream(&longer, 4)),
        ] {
            assert_eq!(unpacked(data), None, "{what}");
        }
    }

    #[test]
    fn a_table_has_a_place_of_its_own() {
        // Two tables of 8 bytes, of which the second starts there.
        let two = |start: u32| {
            let mut out = made(2, 16);
            out[16..20].copy_from_slice(&60_u32.to_be_bytes());
            out[52..60].copy_from_slice(&[8_u32, 8].map(u32::to_be_bytes).concat());
            out[68..80].copy_from_slice(&[start, 8, 8].map(u32::to_be_bytes).concat());
            unpacked(out).is_some()
        };
        assert_eq!([92, 91, 85, 84, 77, 76, 75].map(two), [true, false, false, false, false, false, false]);
        let mut one = made(1, 8);
        one[48..52].copy_from_slice(&63_u32.to_be_bytes());
        assert_eq!(unpacked(one), None);
    }

    /// So many tables, all empty but the first one, which has so many zeros.
    fn made(count: usize, zeros: usize) -> Vec<u8> {
        let mut out = vec![0; 44 + 20 * count + zeros];
        out[..4].copy_from_slice(b"wOFF");
        out[12..14].copy_from_slice(&(count as u16).to_be_bytes());
        for i in 0..count {
            let at = 44 + 20 * i;
            out[at..at + 4].copy_from_slice(&(i as u32).to_be_bytes());
            let length = if i == 0 { zeros as u32 } else { 0 };
            let start = 44 + 20 * count as u32;
            out[at + 4..at + 16].copy_from_slice(&[start, length, length].map(u32::to_be_bytes).concat());
        }
        let total = (12 + 16 * count + zeros.next_multiple_of(4)) as u32;
        let length = out.len() as u32;
        out[8..12].copy_from_slice(&length.to_be_bytes());
        out[16..20].copy_from_slice(&total.to_be_bytes());
        out
    }

    #[test]
    fn a_font_has_limits() {
        assert_eq!([64, 65].map(|count| unpacked(made(count, 0)).is_some()), [true, false]);
        let most = MAX_FONT - 12 - 16;
        assert_eq!([most, most + 1].map(|zeros| unpacked(made(1, zeros)).map(|font| font.len())), [Some(MAX_FONT), None]);
        // What the page may have.
        for (font, size) in [(made(1, 100), 128), (vec![0; 128], 128)] {
            for (mut left, want) in [(130, (true, 2)), (128, (true, 0)), (127, (false, 127))] {
                assert_eq!((to_sfnt(font.clone(), &mut left).is_some(), left), want, "{size}");
            }
        }
        // Also of one that turns out to be damaged, as that takes as long.
        let mut left = 10_000;
        let glyf = entry(&read("400.woff"), b"glyf");
        assert_eq!(to_sfnt(with(&[(u32_at(&read("400.woff"), glyf + 4).unwrap() + 2, 0)]), &mut left), None);
        assert_eq!(left, 10_000 - read("400.ttf").len());
    }

    #[test]
    fn any_change_ends() {
        let good = read("icon.woff");
        for at in 0..good.len() {
            for value in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut data = good.clone();
                data[at] = value;
                let _ = unpacked(data);
            }
            assert_eq!(unpacked(good[..at].to_vec()).is_some(), at < 4, "{at}");
        }
    }
}
