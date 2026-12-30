use crate::PathSeg::{self, Close, LineTo, MoveTo, QuadTo};
use crate::{Extent, Face, FaceError};

const ON: u8 = 1;
const OFF: u8 = 0;

fn words(values: &[i32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|&value| (value as u16).to_be_bytes())
        .collect()
}

fn longs(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|&value| value.to_be_bytes())
        .collect()
}

type Table = ([u8; 4], Vec<u8>);

fn file(tables: &[Table]) -> Vec<u8> {
    let mut directory = longs(&[0x0001_0000]);
    directory.extend(words(&[tables.len() as i32, 0, 0, 0]));
    let mut body: Vec<u8> = Vec::new();
    for (tag, bytes) in tables {
        directory.extend_from_slice(tag);
        let start = 12 + tables.len() * 16 + body.len();
        directory.extend(longs(&[0, start as u32, bytes.len() as u32]));
        body.extend_from_slice(bytes);
    }
    directory.extend(body);
    directory
}

/// Maps A..C to 1..3 by delta, and a and b to 2 and 0 by offset.
fn cmap4() -> Vec<u8> {
    words(&[
        4,
        0,
        0,
        6,
        0,
        0,
        0, // three segments
        0x43,
        0x62,
        0xFFFF,
        0, // ends
        0x41,
        0x61,
        0xFFFF, // starts
        1 - 0x41,
        0,
        1, // deltas
        0,
        4,
        0, // offsets
        2,
        0, // glyphs of a and b
    ])
}

fn cmap(subtables: &[(i32, i32, Vec<u8>)]) -> Vec<u8> {
    let mut records = words(&[0, subtables.len() as i32]);
    let mut body: Vec<u8> = Vec::new();
    for (platform, encoding, bytes) in subtables {
        records.extend(words(&[*platform, *encoding]));
        records.extend(longs(&[(4 + subtables.len() * 8 + body.len()) as u32]));
        body.extend_from_slice(bytes);
    }
    records.extend(body);
    records
}

fn tables(glyphs: &[Vec<u8>]) -> Vec<Table> {
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    head[51] = 1;
    let mut hhea = vec![0; 36];
    hhea[4..10].copy_from_slice(&words(&[800, -200, 90]));
    hhea[35] = 2;
    let mut maxp = longs(&[0x0001_0000]);
    maxp.extend(words(&[glyphs.len() as i32]));
    let mut offsets = vec![0];
    let mut glyf: Vec<u8> = Vec::new();
    for glyph in glyphs {
        glyf.extend_from_slice(glyph);
        offsets.push(glyf.len() as u32);
    }
    vec![
        (*b"cmap", cmap(&[(3, 1, cmap4())])),
        (*b"glyf", glyf),
        (*b"head", head),
        (*b"hhea", hhea),
        (*b"hmtx", words(&[500, 0, 600, 0])),
        (*b"loca", longs(&offsets)),
        (*b"maxp", maxp),
    ]
}

fn face(glyphs: &[Vec<u8>]) -> Face {
    Face::parse(file(&tables(glyphs))).ok().unwrap()
}

fn simple(contours: &[&[(u8, i32, i32)]]) -> Vec<u8> {
    let mut glyph = words(&[contours.len() as i32, 0, 0, 0, 0]);
    let mut points: Vec<(u8, i32, i32)> = Vec::new();
    for contour in contours {
        points.extend_from_slice(contour);
        glyph.extend(words(&[points.len() as i32 - 1]));
    }
    glyph.extend(words(&[0]));
    glyph.extend(points.iter().map(|point| point.0));
    let (mut xs, mut ys, mut last) = (Vec::new(), Vec::new(), (0, 0));
    for &(_, x, y) in &points {
        xs.push(x - last.0);
        ys.push(y - last.1);
        last = (x, y);
    }
    glyph.extend(words(&xs));
    glyph.extend(words(&ys));
    glyph
}

fn composite(components: &[&[i32]]) -> Vec<u8> {
    let mut glyph = words(&[-1, 0, 0, 0, 0]);
    for (index, component) in components.iter().enumerate() {
        let more = if index + 1 < components.len() {
            0x20
        } else {
            0
        };
        glyph.extend(words(&[component[0] | more]));
        glyph.extend(words(&component[1..]));
    }
    glyph
}

fn triangle() -> Vec<u8> {
    simple(&[&[(ON, 10, 0), (ON, 110, 0), (ON, 60, 100)]])
}

fn m(x: f32, y: f32) -> PathSeg {
    MoveTo { x, y }
}

fn l(x: f32, y: f32) -> PathSeg {
    LineTo { x, y }
}

fn q(x1: f32, y1: f32, x: f32, y: f32) -> PathSeg {
    QuadTo { x1, y1, x, y }
}

#[test]
fn reads_metrics_and_tables() {
    let face = face(&[triangle(), triangle(), triangle()]);
    assert_eq!(face.units_per_em(), 1000);
    assert_eq!(
        (face.ascender(), face.descender(), face.line_gap()),
        (800, -200, 90)
    );
    assert_eq!(face.number_of_glyphs(), 3);
    let advances = [0, 1, 2, 3, u16::MAX].map(|id| face.glyph_hor_advance(id));
    assert_eq!(advances, [Some(500), Some(600), Some(600), None, None]);
    assert_eq!(face.table(*b"hmtx"), Some(&words(&[500, 0, 600, 0])[..]));
    assert_eq!(face.table(*b"GSUB"), None);
}

#[test]
fn maps_characters_with_format_4() {
    let face = face(&[triangle()]);
    let glyphs =
        ['@', 'A', 'C', 'D', 'a', 'b', '\u{FFFF}', '\u{10041}'].map(|c| face.glyph_index(c));
    assert_eq!(
        glyphs,
        [None, Some(1), Some(3), None, Some(2), None, None, None]
    );
}

#[test]
fn prefers_format_12() {
    let mut format12 = words(&[12, 0]);
    format12.extend(longs(&[
        0, 0, 3, 0x41, 0x42, 7, 0x50, 0x50, 0, 0x1F600, 0x1F601, 0xFFFF,
    ]));
    let mut tables = tables(&[triangle()]);
    tables[0].1 = cmap(&[(3, 1, cmap4()), (3, 10, format12)]);
    let face = Face::parse(file(&tables)).ok().unwrap();
    let glyphs = ['A', 'B', 'C', 'P', '\u{1F600}', '\u{1F601}'].map(|c| face.glyph_index(c));
    assert_eq!(glyphs, [Some(7), Some(8), None, None, Some(0xFFFF), None]);
}

#[test]
fn outlines_every_way_a_contour_can_start() {
    let face = face(&[
        simple(&[&[
            (ON, 0, 0),
            (OFF, 10, 0),
            (OFF, 10, 10),
            (ON, 0, 10),
            (OFF, -5, 5),
        ]]),
        simple(&[&[(OFF, 0, 0), (ON, 10, 0), (ON, 10, 10)]]),
        simple(&[&[(OFF, 0, 0), (OFF, 10, 0), (OFF, 10, 10), (OFF, 0, 10)]]),
        simple(&[&[(ON, 1, 2)], &[(OFF, 3, 4)], &[(ON, 0, 0), (ON, 5, 0)]]),
        vec![],
        simple(&[]),
        simple(&[&[(ON, 1, 2)]]),
        simple(&[&[(OFF, 3, 4)], &[(OFF, 3, 4)]]),
    ]);
    assert_eq!(
        face.outline_glyph(0).unwrap(),
        [
            m(0., 0.),
            q(10., 0., 10., 5.),
            q(10., 10., 0., 10.),
            q(-5., 5., 0., 0.),
            Close
        ]
    );
    assert_eq!(
        face.outline_glyph(1).unwrap(),
        [m(10., 0.), l(10., 10.), q(0., 0., 10., 0.), Close]
    );
    assert_eq!(
        face.outline_glyph(2).unwrap(),
        [
            m(5., 0.),
            q(10., 0., 10., 5.),
            q(10., 10., 5., 10.),
            q(0., 10., 0., 5.),
            q(0., 0., 5., 0.),
            Close
        ]
    );
    assert_eq!(
        face.outline_glyph(3).unwrap(),
        [
            m(1., 2.),
            l(1., 2.),
            Close,
            Close,
            m(0., 0.),
            l(5., 0.),
            l(0., 0.),
            Close
        ]
    );
    for id in 4..10 {
        assert_eq!(face.outline_glyph(id), None, "glyph {id}");
    }
}

#[test]
fn reads_repeated_flags_and_short_deltas() {
    let mut glyph = words(&[1, 0, 0, 0, 0, 3, 0]);
    // On the curve, x short and positive, y short and negative, for four points.
    glyph.extend([
        0x01 | 0x02 | 0x04 | 0x08 | 0x10,
        3,
        1,
        2,
        3,
        4,
        10,
        20,
        30,
        255,
    ]);
    let outline = face(&[glyph]).outline_glyph(0).unwrap();
    assert_eq!(
        outline,
        [
            m(1., -10.),
            l(3., -30.),
            l(6., -60.),
            l(10., -315.),
            l(1., -10.),
            Close
        ]
    );
}

#[test]
fn flattens_composites() {
    let face = face(&[
        triangle(),
        // Moved by words, and half as large without a move. A missing glyph is skipped.
        composite(&[
            &[0x0003, 0, 100, -5],
            &[0x0003, 99, 0, 0],
            &[0x000B, 0, 0, 0, 0x2000],
        ]),
        // A quarter turn of the glyph above, moved by bytes (1, -1).
        composite(&[&[0x0082, 1, 0x01FF, 0, 0x4000, -0x4000, 0]]),
    ]);
    assert_eq!(
        face.outline_glyph(1).unwrap(),
        [
            m(110., -5.),
            l(210., -5.),
            l(160., 95.),
            l(110., -5.),
            Close,
            m(5., 0.),
            l(55., 0.),
            l(30., 50.),
            l(5., 0.),
            Close
        ]
    );
    let turned = face.outline_glyph(2).unwrap();
    assert_eq!(turned[..3], [m(6., 109.), l(6., 209.), l(-94., 159.)]);
    assert_eq!(turned.len(), 10);
}

#[test]
fn a_coordinate_outside_i16_leaves_no_outline() {
    let face = face(&[
        simple(&[&[(ON, 0, 0), (ON, 30000, 0), (ON, 0, 9)]]),
        composite(&[&[0x0003, 0, 2767, 0]]),
        composite(&[&[0x0003, 0, 2768, 0]]),
    ]);
    assert!(face.outline_glyph(1).is_some());
    assert_eq!(face.outline_glyph(2), None);
}

#[test]
fn refuses_unusable_files() {
    let error = |data: Vec<u8>| Face::parse(data).err();
    assert_eq!(error(vec![]), Some(FaceError::Truncated));
    assert_eq!(
        error(b"OTTO\0\0\0\0\0\0\0\0".to_vec()),
        Some(FaceError::BadMagic)
    );
    let good = tables(&[triangle()]);
    assert_eq!(error(file(&good)), None);
    for index in 0..good.len() {
        let mut tables = good.clone();
        let tag = tables[index].0;
        tables.remove(index);
        assert_eq!(error(file(&tables)), Some(FaceError::MissingTable(tag)));

        // Any `glyf` and `loca` will do: they are checked glyph by glyph.
        if tag != *b"glyf" && tag != *b"loca" {
            let mut tables = good.clone();
            tables[index].1.clear();
            assert_eq!(error(file(&tables)), Some(FaceError::BadTable(tag)));
        }
    }
    let mut cut = file(&good);
    cut.pop();
    assert_eq!(error(cut), Some(FaceError::Truncated));
    let mut no_units = good.clone();
    no_units[2].1[18..20].fill(0);
    assert_eq!(error(file(&no_units)), Some(FaceError::BadTable(*b"head")));
}

#[test]
fn bounds_the_work_for_nested_components() {
    let twice = |id: i32| composite(&[&[0x0003, id, 0, 0], &[0x0003, id, 0, 0]]);
    // Glyph n has 2^n triangles, and the last one refers to itself.
    let mut glyphs = vec![triangle()];
    glyphs.extend((0..30).map(twice));
    glyphs.push(twice(31));
    let face = face(&glyphs);
    assert_eq!(face.outline_glyph(10).unwrap().len(), 5 << 10);
    assert_eq!(face.outline_glyph(30), None);
    assert_eq!(face.outline_glyph(31), None);

    // The same without a single point, so only the components count.
    glyphs[0] = simple(&[]);
    let face = self::face(&glyphs);
    assert_eq!(face.outline_glyph(30), None);
}

fn points(count: usize) -> Vec<u8> {
    let points: Vec<_> = (0..count as i32).map(|i| (ON, i % 2, i % 3)).collect();
    simple(&[&points])
}

fn is_sound(glyphs: &[Vec<u8>]) -> bool {
    face(glyphs).check(&mut 1_000_000).is_some()
}

#[test]
fn check_limits_the_points_and_components_of_a_glyph() {
    assert!(is_sound(&[triangle(), points(16384)]));
    assert!(!is_sound(&[triangle(), points(16385)]));
    let twice = composite(&[&[0x0003, 0, 0, 0], &[0x0003, 0, 5, 0]]);
    assert!(is_sound(&[points(8191), twice.clone()]));
    assert!(!is_sound(&[points(8192), twice]));
    // Components of a glyph without points.
    let empty = |count| composite(&vec![&[0x0003, 0, 0, 0][..]; count]);
    assert!(is_sound(&[vec![], empty(16384)]));
    assert!(!is_sound(&[vec![], empty(16385)]));
}

#[test]
fn check_limits_the_length_and_the_box() {
    // Down and up 1 em, 256 times. The way to the first point does not count.
    let comb = |last| {
        let mut points: Vec<_> = (1..=256).map(|i| (ON, 0, i % 2 * 1000)).collect();
        points.push((ON, last, 0));
        simple(&[&points])
    };
    assert!(is_sound(&[comb(0)]));
    assert!(!is_sound(&[comb(1)]));
    let area = |width, height| {
        let box_ = [(ON, 0, 0), (ON, width, 0), (ON, width, height), (ON, 0, height)];
        face(&[triangle(), simple(&[&box_]), vec![]]).check(&mut 100).map(|all| all[1..].iter().map(|e| (e.area, e.points)).collect::<Vec<_>>())
    };
    // A quarter of the height is what a slanted one is wider.
    assert_eq!(area(15000, 4000), Some(vec![([0.0, 0.0, 15000.0, 4000.0], 4), ([0.0; 4], 0)]));
    assert_eq!(area(15001, 4000), None);
    assert!(area(0, 16000).is_some());
    assert_eq!(area(0, 16001), None);
    // The control points of curves count.
    let bent = |y| simple(&[&[(ON, 0, 0), (OFF, 0, y), (ON, 1, 0)]]);
    assert!(is_sound(&[bent(15000)]));
    assert!(!is_sound(&[bent(16001)]));
}

#[test]
fn check_counts_what_it_reads_for_all_faces() {
    let after = |glyphs: &[Vec<u8>], mut left: usize| {
        let is_sound = face(glyphs).check(&mut left).is_some();
        (is_sound, left)
    };
    // Each triangle has five segments, and a contour of a point three.
    let three = [triangle(), triangle(), composite(&[&[0x0003, 0, 0, 0]])];
    assert_eq!(after(&three, 100), (true, 85));
    assert_eq!(after(&three, 15), (true, 0));
    assert_eq!(after(&three, 14), (false, 0));
    assert_eq!(after(&[simple(&[&[(ON, 0, 0)][..]; 20])], 100), (true, 40));
    // A refused glyph, and one that ends too early, which is not drawn but does no harm.
    assert_eq!(after(&[triangle(), points(16385)], 100_000), (false, 83_610));
    let mut cut = points(50);
    cut.truncate(80);
    assert_eq!(after(&[triangle(), cut], 100), (true, 45));
    // 32 times into itself, with one component each.
    assert_eq!(after(&[composite(&[&[0x0003, 0, 0, 0]])], 100), (true, 68));
    assert_eq!(face(&[vec![]]).check(&mut 0), Some(vec![Extent { area: [0.0; 4], points: 0 }]));
    // Components without an outline of their own.
    let parts = composite(&[&[0x0003, 0, 0, 0], &[0x0003, 0, 0, 0], &[0x0003, 1, 0, 0]]);
    assert_eq!(face(&[vec![], triangle(), parts]).check(&mut 100).map(|all| all[2].points), Some(6));
}

#[test]
fn check_of_nested_components_ends_soon() {
    let twice = |id: i32| composite(&[&[0x0003, id, 0, 0], &[0x0003, id, 0, 0]]);
    let mut glyphs = vec![triangle()];
    glyphs.extend((0..30).map(twice));
    let mut left = 1_000_000;
    assert_eq!(face(&glyphs).check(&mut left), None);
    // Up to 2^11 triangles that are drawn, and the first glyph with more.
    assert!(left > 950_000, "{left}");
}

#[test]
fn takes_up_to_64_tables() {
    let with = |count: usize| {
        let mut all = tables(&[triangle()]);
        all.resize(count - 1, (*b"AAAA", vec![]));
        all.push((*b"GSUB", vec![7]));
        Face::parse(file(&all))
    };
    assert_eq!(with(64).ok().unwrap().table(*b"GSUB"), Some(&[7][..]));
    assert_eq!(with(65).err(), Some(FaceError::TooManyTables));
}

#[test]
fn x_height_is_the_top_of_x() {
    let with = |code: u32, glyph: Vec<u8>| {
        let mut format12 = words(&[12, 0]);
        format12.extend(longs(&[0, 0, 1, code, code, 1]));
        let mut tables = tables(&[vec![], glyph]);
        tables[0].1 = cmap(&[(3, 10, format12)]);
        Face::parse(file(&tables)).ok().unwrap().x_height()
    };
    assert_eq!(with(0x78, simple(&[&[(ON, 0, -9), (OFF, 5, 70), (ON, 9, 60)]])), 70.0);
    assert_eq!(with(0x78, vec![]), 0.0);
    assert_eq!(with(0x79, triangle()), 0.0);
}

/// Calls every method. The results do not matter, only that it returns.
fn use_all(data: Vec<u8>, glyph_step: usize) {
    let Ok(face) = Face::parse(data) else { return };
    let _ = (
        face.units_per_em(),
        face.ascender(),
        face.descender(),
        face.line_gap(),
    );
    let last = face.number_of_glyphs();
    for id in (0..last)
        .step_by(glyph_step)
        .chain([last - 1, last, u16::MAX])
    {
        let _ = (face.glyph_hor_advance(id), face.outline_glyph(id));
    }
    for c in [
        '\0',
        'A',
        'C',
        'a',
        'b',
        '\u{3b1}',
        '\u{FFFF}',
        '\u{1F600}',
        '\u{10FFFF}',
    ] {
        face.glyph_index(c);
    }
    let _ = (face.x_height(), face.check(&mut 100_000));
    for tag in [*b"GSUB", *b"GPOS", *b"glyf"] {
        face.table(tag);
    }
}

fn next_random(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

#[test]
fn survives_random_bytes() {
    let mut state = 1;
    for round in 0..6500 {
        let mut data: Vec<u8> = (0..round % 65)
            .map(|_| next_random(&mut state) as u8)
            .collect();
        // Without the magic number no random file gets past the first check.
        if round % 2 == 0 && data.len() >= 6 {
            data[..6].copy_from_slice(&[0, 1, 0, 0, 0, 2]);
        }
        use_all(data, 1);
    }
}

#[test]
fn survives_every_changed_byte_of_a_small_font() {
    let mut format12 = words(&[12, 0]);
    format12.extend(longs(&[0, 0, 1, 0x41, 0x43, 1]));
    for with_12 in [false, true] {
        let mut tables = tables(&[
            triangle(),
            simple(&[
                &[(OFF, 0, 0), (OFF, 9, 0), (ON, 9, 9)],
                &[(ON, 0, 0), (OFF, 5, 0)],
            ]),
            composite(&[
                &[0x0003, 0, 1, 2],
                &[0x0083, 1, 0, 0, 0, 0x4000, -0x4000, 0],
            ]),
        ]);
        if with_12 {
            tables[0].1 = cmap(&[(3, 1, cmap4()), (0, 4, format12.clone())]);
        }
        let good = file(&tables);
        for at in 0..good.len() {
            use_all(good[..at].to_vec(), 1);
            for value in [0x00, 0x01, 0x7F, 0x80, 0xFF] {
                let mut data = good.clone();
                data[at] = value;
                // A changed count can make it 65535 glyphs.
                use_all(data, 97);
            }
        }
    }
}

fn dejavu() -> Vec<u8> {
    std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").unwrap()
}

/// As measured in Chrome.
#[test]
fn heights_of_lines() {
    let os2 = |flags: i32| [vec![0; 62], words(&[flags, 0, 0, 700, -300, 40])].concat();
    let (typo, plain, short) = (os2(0x80), os2(0x7f), vec![0xff; 70]);
    for (hhea, os2, want) in [
        ([800, -200, 90], &plain, [800, -200, 90]),
        ([800, -200, 90], &typo, [700, -300, 40]),
        ([0, 0, 90], &plain, [700, -300, 40]),
        ([0, -500, 0], &plain, [0, -500, 0]),
        ([800, -200, 90], &short, [800, -200, 90]),
        ([800, 200, -90], &plain, [800, -200, 0]),
        ([-300, i16::MIN, 0], &plain, [0, -i16::MAX, 0]),
    ] {
        assert_eq!(crate::line_heights(hhea, os2), want, "{hhea:?}");
    }
}

#[test]
fn reads_dejavu_sans() {
    let face = Face::parse(dejavu()).ok().unwrap();
    assert_eq!(face.units_per_em(), 2048);
    assert_eq!(
        (face.ascender(), face.descender(), face.line_gap()),
        (1901, -483, 0)
    );
    assert_eq!(face.number_of_glyphs(), 6253);
    // As ttf-parser 0.25.1 gives them.
    assert_eq!(face.glyph_index('l'), Some(79));
    assert_eq!(face.glyph_hor_advance(79), Some(569));
    assert_eq!(
        face.outline_glyph(79).unwrap(),
        [
            m(193., 1556.),
            l(377., 1556.),
            l(377., 0.),
            l(193., 0.),
            l(193., 1556.),
            Close
        ]
    );
    assert_eq!(face.outline_glyph(face.glyph_index(' ').unwrap()), None);
}

/// FNV-1a over 32-bit values.
fn mix(hash: &mut u64, values: &[u32]) {
    for &value in values {
        *hash = (*hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01B3);
    }
}

#[test]
fn every_dejavu_sans_glyph_equals_that_of_ttf_parser() {
    let face = Face::parse(dejavu()).ok().unwrap();
    let mut hash = 0xCBF2_9CE4_8422_2325;
    for c in '\0'..='\u{FFFF}' {
        mix(&mut hash, &[u32::from(face.glyph_index(c).unwrap_or(0))]);
    }
    for id in 0..face.number_of_glyphs() {
        mix(&mut hash, &[u32::from(face.glyph_hor_advance(id).unwrap())]);
        for segment in face.outline_glyph(id).unwrap_or_default() {
            match segment {
                MoveTo { x, y } => mix(&mut hash, &[0, x.to_bits(), y.to_bits()]),
                LineTo { x, y } => mix(&mut hash, &[1, x.to_bits(), y.to_bits()]),
                QuadTo { x1, y1, x, y } => {
                    mix(
                        &mut hash,
                        &[2, x1.to_bits(), y1.to_bits(), x.to_bits(), y.to_bits()],
                    );
                }
                Close => mix(&mut hash, &[3]),
            }
        }
    }
    // The same loops over ttf-parser 0.25.1 give this value.
    assert_eq!(hash, 0xD667_92C0_B56D_7710);
}

#[test]
fn survives_a_truncated_dejavu_sans() {
    let whole = dejavu();
    let directory = 12 + 16 * usize::from(whole[5]);
    for length in (0..directory + 4).chain((directory..whole.len()).step_by(4999)) {
        use_all(whole[..length].to_vec(), 101);
    }
}

#[test]
fn survives_a_damaged_dejavu_sans() {
    let whole = dejavu();
    let mut state = 7;
    for _ in 0..40 {
        let mut data = whole.clone();
        for _ in 0..4000 {
            let at = 512 + next_random(&mut state) as usize % (data.len() - 512);
            data[at] = next_random(&mut state) as u8;
        }
        use_all(data, 31);
    }
}
