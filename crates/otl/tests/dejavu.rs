// The DejaVu fonts of the system. The expected values are the output of rustybuzz 0.20.1.

use starfish_otl::{GlyphInfo, GlyphPosition, position, substitute};

struct Tables {
    gsub: Vec<u8>,
    gpos: Vec<u8>,
}

fn load(name: &str) -> Tables {
    let font = std::fs::read(format!("/usr/share/fonts/truetype/dejavu/{name}.ttf")).expect("the DejaVu fonts are installed");
    Tables { gsub: table(&font, b"GSUB"), gpos: table(&font, b"GPOS") }
}

fn table(font: &[u8], tag: &[u8; 4]) -> Vec<u8> {
    let number = |at: usize| u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize;
    let mut record = 12;
    while &font[record..record + 4] != tag {
        record += 16;
    }
    font[number(record + 8)..number(record + 8) + number(record + 12)].to_vec()
}

/// Shapes `ids` and gives each glyph's id, cluster and change of advance.
fn shape(tables: &Tables, ids: &[u16]) -> Vec<(u16, u32, i32)> {
    let mut glyphs: Vec<GlyphInfo> =
        ids.iter().enumerate().map(|(i, id)| GlyphInfo { glyph_id: *id, cluster: i as u32 }).collect();
    substitute(&tables.gsub, &mut glyphs, false);
    let mut positions = vec![GlyphPosition::default(); glyphs.len()];
    position(&tables.gpos, &glyphs, &mut positions, false);
    glyphs.iter().zip(&positions).map(|(g, p)| (g.glyph_id, g.cluster, p.x_advance)).collect()
}

// In both fonts the glyph id of an ASCII character is its code minus 29.
fn ids(text: &str) -> Vec<u16> {
    text.bytes().map(|byte| u16::from(byte) - 29).collect()
}

#[test]
fn regular() {
    let font = load("DejaVuSans");
    assert_eq!(shape(&font, &ids("office")), [(82, 0, 0), (5044, 1, 0), (70, 4, 0), (72, 5, 0)]);
    assert_eq!(shape(&font, &ids("fluffy")), [(5043, 0, 0), (88, 2, 0), (5041, 3, 0), (92, 5, 0)]);
    assert_eq!(shape(&font, &ids("AVAST")), [(36, 0, -131), (57, 1, -131), (36, 2, 0), (54, 3, 0), (55, 4, 0)]);
    assert_eq!(shape(&font, &ids("To")), [(55, 0, -348), (82, 1, 0)]);
    assert_eq!(shape(&font, &ids("nn")), [(81, 0, 0), (81, 1, 0)]);
}

#[test]
fn bold() {
    let font = load("DejaVuSans-Bold");
    assert_eq!(shape(&font, &ids("office")), [(82, 0, 0), (5040, 1, 0), (70, 4, 0), (72, 5, 0)]);
    assert_eq!(shape(&font, &ids("fluffy")), [(5039, 0, 0), (88, 2, 0), (5037, 3, 0), (92, 5, 0)]);
    assert_eq!(shape(&font, &ids("AVAST")), [(36, 0, -139), (57, 1, -139), (36, 2, 0), (54, 3, 0), (55, 4, 0)]);
    assert_eq!(shape(&font, &ids("To")), [(55, 0, -272), (82, 1, 0)]);
}

#[test]
fn random_damage_does_not_panic() {
    let font = load("DejaVuSans");
    let text = ids("The quick, fluffy AVATAR of office LTA.");
    let mut state: u32 = 1;
    let mut random = |limit: usize| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as usize % limit
    };
    for round in 0..300 {
        let mut damaged = Tables { gsub: font.gsub.clone(), gpos: font.gpos.clone() };
        for bytes in [&mut damaged.gsub, &mut damaged.gpos] {
            // Half of the damage goes to the first bytes, which hold most of the offsets.
            for _ in 0..8 {
                let reach = if round % 2 == 0 { 700 } else { bytes.len() };
                let at = random(reach);
                bytes[at] = random(256) as u8;
            }
            if round % 3 == 0 {
                bytes.truncate(random(bytes.len()));
            }
        }
        assert!(shape(&damaged, &text).len() <= text.len());
    }
}
