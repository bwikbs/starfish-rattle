//! Makes a TrueType file of a WOFF2 one, written from <https://www.w3.org/TR/WOFF2/>. Where that and Chrome differ in
//! what is refused, it is as measured in Chrome.

use crate::{MAX_FONT, MAX_TABLES, u16_at, u32_at};

/// The tables that have a number (4.1).
const KNOWN: &[u8] = b"cmapheadhheahmtxmaxpnameOS/2postcvt fpgmglyflocaprepCFF VORGEBDTEBLCgasphdmxkernLTSHPCLTVDMXvheavmtxBASE\
    GDEFGPOSGSUBEBSCJSTFMATHCBDTCBLCCOLRCPALSVG sbixacntavarbdatblocbslncvarfdscfeatfmtxfvargvarhstyjustlcarmortmorxopbdprop\
    trakZapfSilfGlatGlocFeatSill";
/// How many times larger than the file its tables can be.
const MAX_RATIO: usize = 100;
/// The largest font that a file can say that it is.
const MAX_SAID: usize = 1 << 27;

struct Table {
    tag: [u8; 4],
    /// Whether it has to be rebuilt.
    is_new: bool,
    /// In the TrueType file.
    length: usize,
    /// Where it is in what is unpacked, and how long.
    start: usize,
    size: usize,
}

/// As `crate::to_sfnt`.
pub(crate) fn to_sfnt(data: &[u8], left: &mut usize) -> Option<Vec<u8>> {
    let count = u16_at(data, 12)?.into();
    let is_size = (data.len()..=MAX_SAID).contains(&u32_at(data, 16)?);
    if u32_at(data, 8)? != data.len() || data[4..8] == *b"ttcf" || count > MAX_TABLES || !is_size {
        return None;
    }
    let mut rest = data.get(48..)?;
    let mut tables: Vec<Table> = Vec::new();
    let mut total = 0_usize;
    for _ in 0..count {
        let flags = take(&mut rest, 1)?[0];
        let known = 4 * usize::from(flags & 63);
        let tag = match KNOWN.get(known..known + 4) {
            Some(tag) => tag,
            None => take(&mut rest, 4)?,
        };
        let is_new = match (tag, flags >> 6) {
            (b"glyf" | b"loca", 0) => true,
            (b"glyf" | b"loca", 3) => false,
            (b"hmtx", version) => version != 0,
            (_, 0) => false,
            _ => return None,
        };
        let length = base128(&mut rest)?;
        let size = if is_new { base128(&mut rest)? } else { length };
        let is_glyf = |t: &Table| t.tag == *b"glyf" && t.is_new == is_new;
        if tables.iter().any(|t| t.tag == *tag) || tag == b"loca" && !tables.iter().any(is_glyf) {
            return None;
        }
        tables.push(Table { tag: *tag.first_chunk()?, is_new, length, start: total, size });
        // No sum of 64 of these goes over.
        total += size;
    }
    let packed = take(&mut rest, u32_at(data, 20)?)?;
    // The metadata and the private data come after it, if there are any, each at the next multiple of 4.
    let mut end = (data.len() - rest.len()).next_multiple_of(4);
    for at in [28, 40] {
        let [start, size] = [u32_at(data, at)?, u32_at(data, at + 4)?];
        if (start, size) != (0, 0) {
            if start != end.next_multiple_of(4) || size == 0 {
                return None;
            }
            end = start + size;
        }
    }
    let room = MAX_FONT.min(*left);
    if ![end, end.next_multiple_of(4)].contains(&data.len()) || total > (MAX_RATIO * data.len()).min(room) {
        return None;
    }
    *left -= total;
    let stream = starfish_brotli::decode(packed, total)?;
    if stream.len() != total {
        return None;
    }
    let find = |tables: &[Table], tag: &[u8; 4]| tables.iter().find(|t| t.tag == *tag).map(|t| &stream[t.start..t.start + t.size]);

    let mut out = [&data[4..8], &data[12..14]].concat();
    out.resize(12 + 16 * count, 0);
    let mut glyphs = Glyphs::default();
    for (i, t) in tables.iter().enumerate() {
        let start = out.len();
        let data = &stream[t.start..t.start + t.size];
        match &t.tag {
            b"glyf" if t.is_new => {
                let is_long = u16_at(find(&tables, b"head")?, 50)? != 0;
                let least = u16_at(find(&tables, b"maxp")?, 4)?;
                glyphs = rebuild(data, is_long, least.into(), &mut out, room)?;
            }
            b"loca" if t.is_new => {
                if !data.is_empty() {
                    return None;
                }
                out.extend_from_slice(&glyphs.loca);
            }
            b"hmtx" if t.is_new => {
                let wide = u16_at(find(&tables[..i], b"hhea")?, 34)?;
                metrics(data, wide.into(), &glyphs.bearings, &mut out)?;
            }
            _ => out.extend_from_slice(data),
        }
        let length = out.len() - start;
        // What `glyf` says is not looked at, as each program that rebuilds it can do it another way.
        if length == 0 || length != t.length && t.tag != *b"glyf" {
            return None;
        }
        out.resize(out.len().next_multiple_of(4), 0);
        if out.len() > room {
            return None;
        }
        let at = 12 + 16 * i;
        out[at..at + 4].copy_from_slice(&t.tag);
        out[at + 8..at + 16].copy_from_slice(&[start as u32, length as u32].map(u32::to_be_bytes).concat());
    }
    *left -= out.len().saturating_sub(total);
    Some(out)
}

/// What the rebuilt `glyf` tells of the other tables.
#[derive(Default)]
struct Glyphs {
    loca: Vec<u8>,
    /// Where each glyph begins in x, as 2 bytes.
    bearings: Vec<u8>,
}

/// Puts the `glyf` of a transformed one (5.1) at the end of `out`, which stays under `room` but for one glyph. There are
/// at least `least` glyphs.
fn rebuild(table: &[u8], is_long: bool, least: usize, out: &mut Vec<u8>, room: usize) -> Option<Glyphs> {
    let mut rest = table;
    let head = take(&mut rest, 8)?;
    let count: usize = u16_at(head, 4)?.into();
    if (u16_at(head, 6)? != 0) != is_long || count < least {
        return None;
    }
    let sizes = take(&mut rest, 28)?;
    let mut parts = [&[][..]; 7];
    for (i, part) in parts.iter_mut().enumerate() {
        *part = take(&mut rest, u32_at(sizes, 4 * i)?)?;
    }
    let [mut contours, mut points, mut flags, mut coordinates, mut composites, mut boxes, mut code] = parts;
    let has_box = take(&mut boxes, 4 * count.div_ceil(32))?;
    // Which glyphs have contours that overlap. Nothing here asks for that.
    if head[3] & 1 != 0 {
        take(&mut rest, count.div_ceil(8))?;
    }
    let start = out.len();
    let mut glyphs = Glyphs::default();
    for i in 0..=count {
        let place = out.len() - start;
        if is_long {
            glyphs.loca.extend_from_slice(&(place as u32).to_be_bytes());
        } else {
            glyphs.loca.extend_from_slice(&u16::try_from(place / 2).ok()?.to_be_bytes());
        }
        if i == count {
            break;
        }
        let at = out.len();
        let has_box = has_box[i / 8] & 0x80 >> (i % 8) != 0;
        let number = take(&mut contours, 2)?;
        let number = i16::from_be_bytes([number[0], number[1]]);
        if number == 0 {
            if has_box {
                return None;
            }
            glyphs.bearings.extend_from_slice(&[0; 2]);
            continue;
        }
        out.extend_from_slice(&number.to_be_bytes());
        out.extend_from_slice(if has_box { take(&mut boxes, 8)? } else { &[0; 8] });
        if number > 0 {
            let area = simple(number, &mut points, &mut flags, &mut coordinates, &mut code, out)?;
            if !has_box {
                out[at + 2..at + 10].copy_from_slice(&area.map(i16::to_be_bytes).concat());
            }
        } else if number == -1 && has_box {
            composite(&mut composites, &mut coordinates, &mut code, out)?;
        } else {
            return None;
        }
        glyphs.bearings.extend_from_slice(&out[at + 2..at + 4]);
        out.resize(out.len().next_multiple_of(2), 0);
        if out.len() > room {
            return None;
        }
    }
    Some(glyphs)
}

/// Writes a glyph of so many contours from after its box on, and gives the left, bottom, right and top of its points.
fn simple(number: i16, points: &mut &[u8], flags: &mut &[u8], coordinates: &mut &[u8], code: &mut &[u8], out: &mut Vec<u8>) -> Option<[i16; 4]> {
    let mut count = 0;
    for _ in 0..number {
        let more = short(points)?;
        if more == 0 {
            return None;
        }
        count += more;
        out.extend_from_slice(&u16::try_from(count - 1).ok()?.to_be_bytes());
    }
    let (mut marks, mut xs, mut ys) = (Vec::new(), Vec::new(), Vec::new());
    let (mut x, mut y) = (0_i16, 0_i16);
    let mut area = [i16::MAX, i16::MAX, i16::MIN, i16::MIN];
    for &flag in take(flags, count)? {
        let (right, up) = step(flag & 0x7F, coordinates)?;
        (x, y) = (x.wrapping_add(right), y.wrapping_add(up));
        area = [area[0].min(x), area[1].min(y), area[2].max(x), area[3].max(y)];
        marks.push(u8::from(flag < 0x80) | delta(&mut xs, right, 0x02, 0x10) | delta(&mut ys, up, 0x04, 0x20));
    }
    instructions(coordinates, code, out)?;
    // As short as can be, as a short `loca` has room for 128 KB.
    for run in marks.chunk_by(|a, b| a == b).flat_map(|run| run.chunks(256)) {
        if run.len() == 1 {
            out.push(run[0]);
        } else {
            out.extend_from_slice(&[run[0] | 0x08, (run.len() - 1) as u8]);
        }
    }
    out.extend_from_slice(&xs);
    out.extend_from_slice(&ys);
    Some(area)
}

/// How far a point is from the last one (5.2).
fn step(index: u8, coordinates: &mut &[u8]) -> Option<(i16, i16)> {
    let size = match index {
        0..84 => 1,
        84..120 => 2,
        120..124 => 3,
        _ => 4,
    };
    let mut b = [0; 4];
    b[..size].copy_from_slice(take(coordinates, size)?);
    let ([a, b, c, d], i) = (b.map(i32::from), i32::from(index));
    let (x, y) = match i {
        0..10 => (0, (i >> 1 << 8) + a),
        10..20 => (((i - 10) >> 1 << 8) + a, 0),
        20..84 => (1 + ((i - 20) >> 4 << 4) + (a >> 4), 1 + ((i - 20) >> 2 & 3) * 16 + (a & 15)),
        84..120 => (1 + (i - 84) / 12 * 256 + a, 1 + (i - 84) % 12 / 4 * 256 + b),
        120..124 => (a << 4 | b >> 4, (b & 15) << 8 | c),
        _ => (a << 8 | b, c << 8 | d),
    };
    let signed = |size: i32, plus: i32| if i & plus != 0 { size as i16 } else { -size as i16 };
    Some((signed(x, 1), signed(y, if i < 10 { 1 } else { 2 })))
}

/// Writes one coordinate of a TrueType point, and gives the bits of its flag. Of a short one, `same` is the sign.
fn delta(out: &mut Vec<u8>, step: i16, short: u8, same: u8) -> u8 {
    if step == 0 {
        return same;
    }
    match u8::try_from(step.unsigned_abs()) {
        Ok(size) => {
            out.push(size);
            short | if step > 0 { same } else { 0 }
        }
        Err(_) => {
            out.extend_from_slice(&step.to_be_bytes());
            0
        }
    }
}

/// The parts of a glyph and its instructions, after its box.
fn composite(composites: &mut &[u8], coordinates: &mut &[u8], code: &mut &[u8], out: &mut Vec<u8>) -> Option<()> {
    let mut all = 0;
    loop {
        let flags = u16_at(composites, 0)?;
        let scale = match flags {
            _ if flags & 0x08 != 0 => 2,
            _ if flags & 0x40 != 0 => 4,
            _ if flags & 0x80 != 0 => 8,
            _ => 0,
        };
        out.extend_from_slice(take(composites, 4 + if flags & 1 != 0 { 4 } else { 2 } + scale)?);
        all |= flags;
        if flags & 0x20 == 0 {
            break;
        }
    }
    if all & 0x100 != 0 {
        instructions(coordinates, code, out)?;
    }
    Some(())
}

fn instructions(coordinates: &mut &[u8], code: &mut &[u8], out: &mut Vec<u8>) -> Option<()> {
    let count = short(coordinates)?;
    out.extend_from_slice(&(count as u16).to_be_bytes());
    out.extend_from_slice(take(code, count)?);
    Some(())
}

/// Writes `hmtx` from a transformed one (5.4), whose side bearings are those of the glyphs, as bit 0 says of the first
/// `wide` glyphs, and bit 1 of the others.
fn metrics(mut table: &[u8], wide: usize, bearings: &[u8], out: &mut Vec<u8>) -> Option<()> {
    let flags = take(&mut table, 1)?[0];
    if !(1..=3).contains(&flags) {
        return None;
    }
    let (first, others) = bearings.split_at_checked(2 * wide)?;
    let steps = take(&mut table, 2 * wide)?;
    let first = if flags & 1 != 0 { first } else { take(&mut table, first.len())? };
    let others = if flags & 2 != 0 { others } else { take(&mut table, others.len())? };
    for (step, bearing) in steps.chunks(2).zip(first.chunks(2)) {
        out.extend_from_slice(step);
        out.extend_from_slice(bearing);
    }
    out.extend_from_slice(others);
    Some(())
}

fn take<'a>(rest: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (first, others) = rest.split_at_checked(count)?;
    *rest = others;
    Some(first)
}

/// A UIntBase128 (3.1): up to 5 bytes for 32 bits, without a zero in front.
fn base128(rest: &mut &[u8]) -> Option<usize> {
    let mut value = 0;
    for _ in 0..5 {
        let byte = usize::from(take(rest, 1)?[0]);
        value = value << 7 | byte & 0x7F;
        if value == 0 && byte == 0x80 {
            return None;
        }
        if byte < 0x80 {
            return (value <= u32::MAX as usize).then_some(value);
        }
    }
    None
}

/// A 255UInt16.
fn short(rest: &mut &[u8]) -> Option<usize> {
    match take(rest, 1)?[0] {
        253 => u16_at(take(rest, 2)?, 0).map(usize::from),
        254 => Some(506 + usize::from(take(rest, 1)?[0])),
        255 => Some(253 + usize::from(take(rest, 1)?[0])),
        n => Some(n.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_ttf::Face;

    const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts/");
    /// As the file says that it is, if it does not matter.
    const SAID: u32 = MAX_SAID as u32;

    fn read(name: &str) -> Vec<u8> {
        std::fs::read(format!("{FONTS}{name}")).unwrap()
    }

    /// The page may have as much as one wants.
    fn unpacked(data: &[u8]) -> Option<Vec<u8>> {
        to_sfnt(data, &mut { usize::MAX })
    }

    /// A Brotli stream that says each byte as it is.
    fn stored(data: &[u8]) -> Vec<u8> {
        // A window of 16 bits, then an empty block of metadata, to be at the start of a byte.
        let mut out = vec![0x0C];
        for part in data.chunks(1 << 16) {
            let head = (part.len() as u32 - 1) << 3 | 1 << 19;
            out.extend_from_slice(&head.to_le_bytes()[..3]);
            out.extend_from_slice(part);
        }
        out.push(3);
        out
    }

    /// Its version and tag, its length in the TrueType file, what is packed.
    #[derive(Clone)]
    struct Entry(u8, [u8; 4], usize, Vec<u8>);

    fn number(mut n: usize) -> Vec<u8> {
        let mut out = vec![n as u8 & 0x7F];
        while n > 0x7F {
            n >>= 7;
            out.insert(0, n as u8 | 0x80);
        }
        out
    }

    /// The file of these tables, each with its tag written out.
    fn file(entries: &[Entry]) -> Vec<u8> {
        let mut directory = Vec::new();
        for Entry(version, tag, length, data) in entries {
            directory.push(version << 6 | 63);
            directory.extend_from_slice(tag);
            directory.extend(number(*length));
            if *version != 0 && tag != b"glyf" && tag != b"loca" || *version == 0 && [b"glyf", b"loca"].contains(&tag) {
                directory.extend(number(data.len()));
            }
        }
        bound(entries.len(), &directory, &stored(&entries.iter().flat_map(|e| e.3.clone()).collect::<Vec<_>>()))
    }

    fn bound(count: usize, directory: &[u8], packed: &[u8]) -> Vec<u8> {
        let mut out = b"wOF2\0\x01\0\0".to_vec();
        out.resize(48, 0);
        out[12..14].copy_from_slice(&(count as u16).to_be_bytes());
        out.extend_from_slice(directory);
        out.extend_from_slice(packed);
        out.resize(out.len().next_multiple_of(4), 0);
        let length = out.len();
        put(&mut out, 8, length);
        put(&mut out, 16, SAID as usize);
        put(&mut out, 20, packed.len());
        out
    }

    fn put(data: &mut [u8], at: usize, value: usize) {
        data[at..at + 4].copy_from_slice(&(value as u32).to_be_bytes());
    }

    /// The parts of a transformed `glyf`: contours, points, flags, coordinates, parts of glyphs, boxes, instructions.
    type Parts = [Vec<u8>; 7];

    fn glyf(options: u8, count: u8, is_long: bool, parts: &Parts) -> Vec<u8> {
        let mut out = vec![0, 0, 0, options, 0, count, 0, is_long.into()];
        out.extend(parts.iter().flat_map(|part| (part.len() as u32).to_be_bytes()));
        out.extend(parts.iter().flatten());
        out
    }

    /// A font of six glyphs: a triangle with instructions, nothing, two glyphs of triangles, of which the second has
    /// instructions, two contours, and a triangle whose box is not its own. The parts are for a change.
    fn parts() -> Parts {
        [
            [1_i16, 0, -1, -1, 2, 1].map(i16::to_be_bytes).concat(),
            vec![3, 3, 4, 3],
            // (10, 0), (14, 4), (14, 0); then (10, 0), (30, 0), (30, -300) and (14, -295), (13, -296), (13, -295), (14, -296).
            vec![11, 23, 0, 11, 11, 2, 0x80 | 22, 20, 1, 21, 11, 23, 0],
            // Each with how many bytes of instructions it has: 2, 3 and none.
            vec![10, 0x33, 4, 2, 3, 10, 20, 44, 0xF4, 0, 1, 0, 0, 10, 0x33, 4, 0],
            [
                &[0, 0x22, 0, 0, 7, 9][..], &[0, 0x0B, 0, 0, 0, 1, 0, 2, 0x20, 0],
                &[1, 0x62, 0, 0, 7, 9, 0x20, 0, 0x10, 0], &[0, 0x82, 0, 0, 7, 9, 1, 2, 3, 4, 5, 6, 7, 8],
            ]
            .concat(),
            [&[0b0011_0100, 0, 0, 0][..], &[1_i16, 2, 3, 4, 5, 6, 7, 8, -9, -9, 99, 99].map(i16::to_be_bytes).concat()].concat(),
            vec![0xB0, 0, 0xB1, 1, 2],
        ]
    }

    fn font_of(is_long: bool, glyf: Vec<u8>) -> Vec<Entry> {
        let mut head = vec![0; 54];
        head[51] = is_long.into();
        let mut hhea = vec![0; 36];
        hhea[35] = 2;
        vec![
            Entry(0, *b"glyf", 1, glyf),
            Entry(0, *b"head", 54, head),
            Entry(0, *b"hhea", 36, hhea),
            Entry(1, *b"hmtx", 16, vec![3, 1, 2, 3, 4]),
            Entry(0, *b"loca", if is_long { 28 } else { 14 }, vec![]),
            Entry(0, *b"maxp", 6, vec![0, 0, 0, 0, 0, 6]),
        ]
    }

    fn font() -> Vec<Entry> {
        font_of(false, glyf(0, 6, false, &parts()))
    }

    fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> &'a [u8] {
        let at = (12..).step_by(16).find(|&at| font[at..at + 4] == *tag).unwrap();
        let start = u32_at(font, at + 8).unwrap();
        &font[start..start + u32_at(font, at + 12).unwrap()]
    }

    #[test]
    fn the_glyphs_are_as_in_a_truetype_file() {
        for (packed, plain) in [
            ("parts.woff2", "parts.ttf"), ("300.woff2", "300.ttf"), ("700.woff2", "700.ttf"), ("plain.woff2", "400.ttf"), ("typo.woff2", "typo.ttf"),
        ] {
            let (packed, plain) = (unpacked(&read(packed)).unwrap(), read(plain));
            for tag in [b"cmap", b"hhea", b"maxp", b"hmtx", b"OS/2", b"name", b"post"] {
                assert_eq!(table(&packed, tag), table(&plain, tag));
            }
            let [packed, plain] = [packed, plain].map(|font| Face::parse(font).unwrap());
            for id in 0..plain.number_of_glyphs() + 1 {
                assert_eq!(packed.outline_glyph(id), plain.outline_glyph(id), "{id}");
            }
        }
    }

    #[test]
    fn each_kind_of_glyph() {
        let be = |numbers: &[i16]| numbers.iter().flat_map(|n| n.to_be_bytes()).collect::<Vec<u8>>();
        let glyphs = [
            [&be(&[1, 10, 0, 14, 4, 2, 2])[..], &[0xB0, 0, 0x33, 0x37, 0x15, 10, 4, 4, 4]].concat(),
            vec![],
            [&be(&[-1, 1, 2, 3, 4])[..], &parts()[4][..16]].concat(),
            [&be(&[-1, 5, 6, 7, 8])[..], &parts()[4][16..], &[0, 3, 0xB1, 1, 2]].concat(),
            // Two contours, of which the second has a point that is not on it.
            [&be(&[2, 10, -300, 30, 0, 2, 6, 0])[..], &[0x3B, 1, 0x11, 0x26, 0x07, 0x35, 0x17, 10, 20, 16, 1, 1], &be(&[-300]), &[5, 1, 1, 1]].concat(),
            [&be(&[1, -9, -9, 99, 99, 2, 0])[..], &[0x33, 0x37, 0x15, 10, 4, 4, 4]].concat(),
        ];
        for is_long in [false, true] {
            let font = unpacked(&file(&font_of(is_long, glyf(0, 6, is_long, &parts())))).unwrap();
            let (all, loca) = (table(&font, b"glyf"), table(&font, b"loca"));
            let place = |i: usize| if is_long { u32_at(loca, 4 * i).unwrap() } else { 2 * usize::from(u16_at(loca, 2 * i).unwrap()) };
            for (i, want) in glyphs.iter().enumerate() {
                let mut want = want.clone();
                want.resize(want.len().next_multiple_of(2), 0);
                assert_eq!(all[place(i)..place(i + 1)], want, "{i}");
            }
            assert_eq!(place(6), all.len());
        }
    }

    #[test]
    fn each_step_to_a_point() {
        // The rows of 5.2, in their order.
        let mut want = Vec::new();
        let signs = |x: i32, y: i32| [(-x, -y), (x, -y), (-x, y), (x, y)];
        want.extend((0..5).flat_map(|i| [(0, -(i * 256 + 0xA9)), (0, i * 256 + 0xA9)]));
        want.extend((0..5).flat_map(|i| [(-(i * 256 + 0xA9), 0), (i * 256 + 0xA9, 0)]));
        for x in [1, 17, 33, 49] {
            want.extend([1, 17, 33, 49].iter().flat_map(|y| signs(x + 0xA, y + 0x9)));
        }
        for x in [1, 257, 513] {
            want.extend([1, 257, 513].iter().flat_map(|y| signs(x + 0xA9, y + 0x87)));
        }
        want.extend(signs(0xA98, 0x765));
        // What has no place in 16 bits goes around, as in a TrueType file.
        want.extend(signs(0xA987, 0x6543));
        assert_eq!(want.len(), 128);
        for (index, (x, y)) in want.into_iter().enumerate() {
            let bytes: &[u8] = match index {
                0..84 => &[0xA9],
                84..120 => &[0xA9, 0x87],
                120..124 => &[0xA9, 0x87, 0x65],
                _ => &[0xA9, 0x87, 0x65, 0x43],
            };
            let mut rest = bytes;
            assert_eq!((step(index as u8, &mut rest), rest.len()), (Some((x as i16, y as i16)), 0), "{index}");
            assert_eq!(step(index as u8, &mut &bytes[1..]), None);
        }
    }

    #[test]
    fn flags_and_steps_are_short() {
        // 300 points on one line: to the right by 1, but the last one by 256 and the one before to the left.
        let mut parts: Parts = Default::default();
        parts[0] = vec![0, 1];
        parts[1] = vec![253, 1, 44];
        parts[2] = [vec![11; 298], vec![10, 13]].concat();
        parts[3] = [vec![1; 299], vec![0, 0]].concat();
        parts[5] = vec![0; 4];
        let mut font = font_of(true, glyf(0, 1, true, &parts));
        font.retain(|e| e.1 != *b"hmtx");
        font[3].2 = 8;
        font[4].3[5] = 1;
        let font = unpacked(&file(&font)).unwrap();
        let found = table(&font, b"glyf");
        assert_eq!(found[..14], [1_i16, 1, 0, 553, 0, 299, 0].map(i16::to_be_bytes).concat());
        assert_eq!(found[14..][..6], [0x3B, 255, 0x3B, 41, 0x23, 0x21]);
        assert_eq!(found[20..], [vec![1; 299], vec![1, 0], vec![0]].concat());
    }

    #[test]
    fn numbers_of_several_bytes() {
        for (bytes, want) in [
            (&[0][..], Some(0)), (&[63], Some(63)), (&[0x81, 0], Some(128)), (&[0x8F, 0xFF, 0xFF, 0xFF, 0x7F], Some(0xFFFF_FFFF)),
            (&[0x80, 63], None), (&[0x90, 0x80, 0x80, 0x80, 0], None), (&[0x81, 0x80, 0x80, 0x80, 0x80, 0], None), (&[0x81], None), (&[], None),
        ] {
            assert_eq!(base128(&mut &bytes[..]), want, "{bytes:x?}");
        }
        for (bytes, want) in [
            (&[252][..], Some(252)), (&[255, 253], Some(506)), (&[254, 0], Some(506)), (&[253, 1, 250], Some(506)), (&[253, 255, 255], Some(65535)),
            (&[255, 0], Some(253)), (&[254, 255], Some(761)), (&[253, 1], None), (&[254], None), (&[255], None), (&[], None),
        ] {
            assert_eq!(short(&mut &bytes[..]), want, "{bytes:?}");
        }
    }

    #[test]
    fn tables_have_numbers_or_tags() {
        assert_eq!(KNOWN.len(), 63 * 4);
        for (number, tag) in [(0, b"cmap"), (8, b"cvt "), (10, b"glyf"), (13, b"CFF "), (28, b"GSUB"), (36, b"SVG "), (47, b"fvar"), (62, b"Sill")] {
            let font = unpacked(&bound(1, &[number | if number == 10 { 0xC0 } else { 0 }, 4], &stored(b"abcd"))).unwrap();
            assert_eq!(table(&font, tag), b"abcd");
        }
        // The same one with its tag, and another version of the transform.
        for (version, tag, is_plain) in [
            (0, b"post", true), (1, b"post", false), (2, b"post", false), (3, b"post", false), (1, b"glyf", false), (2, b"glyf", false), (3, b"glyf", true),
            (3, b"loca", false), (3, b"hmtx", false),
        ] {
            let directory = [&[version << 6 | 63][..], tag, &[4]].concat();
            assert_eq!(unpacked(&bound(1, &directory, &stored(b"abcd"))).is_some(), is_plain, "{version} {tag:?}");
        }
    }

    /// `font()` after a change.
    fn is_taken(change: impl Fn(&mut Vec<Entry>)) -> bool {
        let mut entries = font();
        change(&mut entries);
        unpacked(&file(&entries)).is_some()
    }

    /// Each as in Chrome.
    #[test]
    fn what_lies_is_refused() {
        assert!(is_taken(|_| ()));
        for (what, want, change) in [
            ("a table twice", false, (|f| f.push(f[1].clone())) as fn(&mut Vec<Entry>)),
            ("a table of nothing", false, |f| f.push(Entry(0, *b"zzzz", 0, vec![]))),
            ("loca before glyf", false, |f| f.swap(0, 4)),
            ("only glyf is new", false, |f| f[4] = Entry(3, *b"loca", 14, vec![0; 14])),
            ("only loca is new", false, |f| f[0] = Entry(3, *b"glyf", 4, vec![0; 4])),
            ("loca of a byte", false, |f| f[4].3 = vec![0]),
            ("loca is longer", false, |f| f[4].2 = 16),
            ("loca is shorter", false, |f| f[4].2 = 12),
            ("glyf is larger", true, |f| f[0].2 = 0xFFFF_FFFF),
            ("a glyph less than maxp", false, |f| f[5].3[5] = 7),
            ("a glyph more than maxp", true, |f| f[5].3[5] = 5),
            ("a long loca in head", false, |f| f[1].3[51] = 1),
            ("a long loca in glyf", false, |f| f[0].3[7] = 1),
            ("no head", false, |f| f[1].1 = *b"zzzz"),
            ("no maxp", false, |f| f[5].1 = *b"zzzz"),
            ("hmtx before glyf", false, |f| f[..4].rotate_right(1)),
            ("hmtx before hhea", false, |f| f.swap(2, 3)),
            ("hmtx is longer", false, |f| f[3].2 = 18),
        ] {
            assert_eq!(is_taken(change), want, "{what}");
        }
        let good = file(&font());
        let packed = u32_at(&good, 20).unwrap();
        for (what, want, at, value) in [
            ("shorter", false, 8, good.len() - 1),
            ("longer", false, 8, good.len() + 1),
            ("reserved", true, 12, 6 << 16 | 1),
            ("no tables", false, 12, 0),
            ("a table less", false, 12, 5 << 16),
            ("a table more", false, 12, 7 << 16),
            ("smaller than the file", false, 16, good.len() - 1),
            ("as large as the file", true, 16, good.len()),
            ("too large", false, 16, MAX_SAID + 1),
            ("less is packed", false, 20, packed - 4),
            ("more is packed", false, 20, packed + 4),
            ("the end of memory", false, 20, 0xFFFF_FFFF),
            ("many fonts", false, 4, u32::from_be_bytes(*b"ttcf") as usize),
        ] {
            let mut data = good.clone();
            put(&mut data, at, value);
            assert_eq!(unpacked(&data).is_some(), want, "{what}");
        }
        assert_eq!(unpacked(b"wOF2"), None);
        // Two streams of the wrong size.
        let directory = [63, b'a', b'b', b'c', b'd', 4];
        assert_eq!([3, 4, 5].map(|n| unpacked(&bound(1, &directory, &stored(&vec![1; n]))).is_some()), [false, true, false]);
    }

    /// Each as in Chrome.
    #[test]
    fn what_is_after_the_stream_is_not_looked_at() {
        let directory = [63, b'a', b'b', b'c', b'd', 4];
        let of = |stream: &[u8]| unpacked(&bound(1, &directory, stream));
        let sound = stored(&[1; 4]);
        let font = of(&sound);
        assert!(font.is_some());
        for more in [&[0][..], &[0; 2], &[0; 3], &[0; 4], &[0; 100], &[0xFF; 5], &sound] {
            assert_eq!(of(&[&sound, more].concat()), font, "{more:?}");
        }
        let (cut, half) = (&sound[..sound.len() - 1], stored(&[1; 2]));
        for (what, stream) in [("cut", cut), ("cut, then zeros", &[cut, &[0; 4]].concat()), ("in two", &half.repeat(2))] {
            assert_eq!(of(stream), None, "{what}");
        }

        let mut long = read("parts.woff2");
        let packed = u32_at(&long, 20).unwrap();
        long.extend([0; 8]);
        let length = long.len();
        put(&mut long, 8, length);
        put(&mut long, 20, packed + 8);
        assert_eq!(unpacked(&long), unpacked(&read("parts.woff2")));
    }

    /// `good` with this after it, and what it says of metadata and private data.
    fn with_blocks(more: usize, blocks: [usize; 4]) -> bool {
        let mut data = file(&font());
        let start = data.len();
        data.resize(start + more, 0);
        for (at, value) in [(8, start + more), (28, blocks[0]), (32, blocks[1]), (40, blocks[2]), (44, blocks[3])] {
            put(&mut data, at, value);
        }
        unpacked(&data).is_some()
    }

    #[test]
    fn what_comes_after_the_font() {
        let end = file(&font()).len();
        for (more, blocks, want) in [
            (0, [0, 0, 0, 0], true), (1, [0, 0, 0, 0], false), (4, [0, 0, 0, 0], false),
            (5, [end, 5, 0, 0], true), (8, [end, 5, 0, 0], true), (7, [end, 5, 0, 0], false), (12, [end, 5, 0, 0], false), (4, [end, 5, 0, 0], false),
            (0, [end, 0, 0, 0], false), (4, [0, 4, 0, 0], false), (8, [end + 4, 4, 0, 0], false), (4, [end - 4, 8, 0, 0], false),
            (5, [0, 0, end, 5], true), (8, [0, 0, end, 5], true), (12, [end, 5, end + 8, 4], true), (9, [end, 5, end + 5, 4], false),
            (8, [0xFFFF_FFFC, 0xFFFF_FFFC, 0, 0], false),
        ] {
            assert_eq!(with_blocks(more, blocks), want, "{more} {blocks:?}");
        }
        // Without the zeros at the end.
        let font = file(&[Entry(0, *b"zzzz", 6, vec![0; 6])]);
        assert_eq!((font.len(), u32_at(&font, 20).unwrap()), (68, 11));
        let mut cut = font[..65].to_vec();
        put(&mut cut, 8, 65);
        assert_eq!([font, cut].map(|font| unpacked(&font).is_some()), [true, false]);
    }

    /// `font()` with this in the head of its `glyf` and other parts there, and a byte more for `cut` 0, or less for 2.
    fn taken(options: u8, change: impl Fn(&mut Parts), cut: usize) -> bool {
        let mut new = parts();
        change(&mut new);
        let mut data = glyf(options, 6, false, &new);
        data.resize(data.len() + 1 - cut, 0);
        let mut font = font();
        font[0].3 = data;
        unpacked(&file(&font)).is_some()
    }

    #[test]
    fn what_a_glyf_says_is_true() {
        // A byte after the last part is for the overlaps.
        assert_eq!([(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (2, 1)].map(|(options, cut)| taken(options, |_| (), cut)), [true, true, false, true, false, true]);
        for i in 0..7 {
            assert!(taken(0, |p| p[i].push(0), 1), "{i}");
            assert!(!taken(0, |p| p[i].truncate(p[i].len() - 1), 1), "{i}");
        }
        for (what, change) in [
            ("-2 contours", (|p| p[0][5] = 0xFE) as fn(&mut Parts)),
            ("a box for nothing", |p| {
                p[5][0] |= 0x40;
                p[5].extend([0; 8]);
            }),
            ("parts without a box", |p| p[5][0] &= !0x20),
            ("a contour without points", |p| (p[0][9], p[1]) = (3, vec![3, 3, 0, 4, 3])),
            ("no points", |p| (p[1][0], p[2], p[3]) = (0, p[2][3..].to_vec(), p[3][3..].to_vec())),
            ("too many points", |p| (p[0][1], p[1], p[2], p[3]) = (2, vec![253, 255, 255, 2, 3, 4, 3], vec![1; 70_000], vec![0; 70_000])),
            ("parts that go on", |p| p[4][27] |= 0x20),
            ("more instructions", |p| p[3][3] = 6),
        ] {
            assert!(!taken(0, change, 1), "{what}");
        }
        // The most points there can be.
        assert!(taken(0, |p| (p[0][1], p[1], p[2], p[3]) = (2, vec![253, 255, 255, 1, 3, 4, 3], vec![1; 70_000], vec![0; 70_000]), 1));
        // A bit for a glyph that is not there.
        assert!(taken(0, |p| p[5][0] |= 2, 1));
    }

    #[test]
    fn a_short_loca_has_an_end() {
        // Six glyphs with so many bytes of instructions each, and one of them with a pair more.
        let made = |is_long: bool, more: usize| {
            let count = 21_828;
            let mut parts: Parts = Default::default();
            for i in 0..6 {
                let count = count + if i == 0 { more } else { 0 };
                parts[0].extend([0, 1]);
                parts[1].push(1);
                parts[2].push(1);
                parts[3].extend([0, 253, (count >> 8) as u8, count as u8]);
                parts[6].resize(parts[6].len() + count, 0);
            }
            parts[5] = vec![0; 4];
            unpacked(&file(&font_of(is_long, glyf(0, 6, is_long, &parts)))).map(|font| table(&font, b"glyf").len())
        };
        assert_eq!([(false, 6), (false, 8), (true, 8)].map(|(is_long, more)| made(is_long, more)), [Some(131_070), None, Some(131_072)]);
    }

    #[test]
    fn side_bearings_are_where_glyphs_begin() {
        let of = |data: &[u8], wide: u8, length: usize| {
            let mut font = font();
            font[2].3[35] = wide;
            font[3] = Entry(1, *b"hmtx", length, data.to_vec());
            unpacked(&file(&font)).map(|font| table(&font, b"hmtx").to_vec())
        };
        // 10, 0, 1, 5, 10 and -9 are where they begin.
        let own = [1, 2, 0, 10, 3, 4, 0, 0, 0, 1, 0, 5, 0, 10, 0xFF, 0xF7];
        assert_eq!(of(&[3, 1, 2, 3, 4], 2, 16), Some(own.to_vec()));
        assert_eq!(of(&[3, 1, 2, 3, 4, 9], 2, 16), Some(own.to_vec()));
        assert_eq!(of(&[2, 1, 2, 3, 4, 5, 6, 7, 8], 2, 16), Some([&[1, 2, 5, 6, 3, 4, 7, 8], &own[8..]].concat()));
        assert_eq!(of(&[1, 1, 2, 3, 4, 1, 1, 2, 2, 3, 3, 4, 4], 2, 16), Some([&own[..8], &[1, 1, 2, 2, 3, 3, 4, 4]].concat()));
        assert_eq!(of(&[&[3][..], &[0; 12]].concat(), 6, 24).map(|hmtx| hmtx.len()), Some(24));
        for (data, wide, length) in [
            (&[0, 1, 2, 3, 4, 5, 6, 7, 8, 1, 1, 2, 2, 3, 3, 4, 4][..], 2, 16), (&[7, 1, 2, 3, 4], 2, 16), (&[3, 1, 2, 3], 2, 16), (&[2, 1, 2, 3, 4, 5, 6, 7], 2, 16),
            (&[1, 1, 2, 3, 4, 1, 1, 2, 2, 3, 3, 4], 2, 16), (&[], 2, 16), (&[3; 15], 7, 28),
        ] {
            assert_eq!(of(data, wide, length), None, "{data:?}");
        }
    }

    #[test]
    fn a_font_has_limits() {
        // 10,000 zeros in 13 bytes, with private data so that the file is so long.
        let zeros = [0x1B, 0x0F, 0x27, 0xF8, 0x27, 0x00, 0xE2, 0xB1, 0x40, 0x20, 0xD9, 0x03, 0x00];
        let ratio = |length: usize| {
            let mut data = bound(1, &[63, b'z', b'z', b'z', b'z', 0xCE, 0x10], &zeros);
            assert_eq!(data.len(), 68);
            data.resize(length, 0);
            for (at, value) in [(8, length), (40, 68), (44, length - 68)] {
                put(&mut data, at, value);
            }
            unpacked(&data).map(|font| font.len())
        };
        assert_eq!([100, 99].map(ratio), [Some(10_028), None]);
        let tables = |count: usize| file(&(0..count).map(|i| Entry(0, [b'z', 0, 0, i as u8], 1, vec![0])).collect::<Vec<_>>());
        assert_eq!([64, 65].map(|count| unpacked(&tables(count)).is_some()), [true, false]);
        let most = MAX_FONT - 28;
        let large = |size: usize| unpacked(&file(&[Entry(0, *b"zzzz", size, vec![0; size])])).map(|font| font.len());
        assert_eq!([most, most + 1, MAX_FONT + 1].map(large), [Some(MAX_FONT), None, None]);

        // What the page may have goes down by the larger of what is packed and what is made of it.
        let left_of = |entries: &[Entry], mut left: usize| (to_sfnt(&file(entries), &mut left).map(|font| font.len()), left);
        let plain = [Entry(0, *b"zzzz", 100, vec![0; 100])];
        assert_eq!([130, 128, 127, 99].map(|left| left_of(&plain, left)), [(Some(128), 2), (Some(128), 0), (None, 27), (None, 99)]);
        // A `glyf` that becomes larger is stopped when it does.
        let whole = unpacked(&file(&font())).unwrap().len();
        let packed: usize = font().iter().map(|e| e.3.len()).sum();
        assert_eq!([whole, whole - 1].map(|left| left_of(&font(), left)), [(Some(whole), 0), (None, whole - 1 - packed)]);
        // Also a damaged one costs.
        let mut damaged = font();
        damaged[4].2 = 0;
        assert_eq!(left_of(&damaged, 10_000), (None, 10_000 - packed));
    }

    #[test]
    fn the_glyphs_have_a_limit_of_their_own() {
        // Dots without a box, each of which takes 6 bytes here and 16 there.
        let count = 200;
        let parts = [[0, 1].repeat(count), vec![1; count], vec![1; count], vec![0; 2 * count], vec![], vec![0; 28], vec![]];
        let table = glyf(0, count as u8, true, &parts);
        let of = |room: usize| {
            let mut out = Vec::new();
            (rebuild(&table, true, 0, &mut out, room).is_some(), out.len())
        };
        assert_eq!([3200, 3199, 100].map(of), [(true, 3200), (false, 3200), (false, 112)]);
    }

    #[test]
    fn any_change_ends() {
        for good in [read("parts.woff2"), file(&font())] {
            for at in 0..good.len() {
                for value in [0, 1, 0x7F, 0x80, 0xFF] {
                    let mut data = good.clone();
                    data[at] = value;
                    if let Some(font) = unpacked(&data)
                        && let Ok(face) = Face::parse(font)
                    {
                        face.check(&mut { 1 << 20 });
                    }
                }
                assert_eq!(unpacked(&good[..at]), None);
                let mut cut = good[..at].to_vec();
                if at >= 12 {
                    put(&mut cut, 8, at);
                    assert_eq!(unpacked(&cut), None, "{at}");
                }
            }
        }
    }
}
