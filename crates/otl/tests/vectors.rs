// Compares with what starfish-rs shapes (tests/vectors, format in PLAN appendix D).

use starfish_otl::{GlyphInfo, GlyphPosition, position, substitute};
use std::collections::BTreeMap;

const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/vectors/");

struct Face {
    units_per_em: f32,
    glyph_ids: BTreeMap<char, u16>,
    advances: BTreeMap<u16, i32>,
    gsub: Vec<u8>,
    gpos: Vec<u8>,
}

fn load_face() -> Face {
    let font = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").expect("DejaVu Sans is installed");
    let mut face = Face {
        units_per_em: 0.0,
        glyph_ids: BTreeMap::new(),
        advances: BTreeMap::new(),
        gsub: table(&font, b"GSUB"),
        gpos: table(&font, b"GPOS"),
    };
    let text = std::fs::read_to_string(format!("{VECTORS}face-regular.txt")).expect("the vectors are in the repository");
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        match fields[0] {
            "H" => face.units_per_em = fields[1].parse().unwrap(),
            "C" => {
                let code = u32::from_str_radix(fields[1], 16).unwrap();
                face.glyph_ids.insert(char::from_u32(code).unwrap(), fields[2].parse().unwrap());
            }
            "A" => {
                face.advances.insert(fields[1].parse().unwrap(), fields[2].parse().unwrap());
            }
            _ => {}
        }
    }
    face
}

fn table(font: &[u8], tag: &[u8; 4]) -> Vec<u8> {
    let number = |at: usize| u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize;
    let mut record = 12;
    while &font[record..record + 4] != tag {
        record += 16;
    }
    font[number(record + 8)..number(record + 8) + number(record + 12)].to_vec()
}

fn unshaped(face: &Face, text: &str) -> Vec<GlyphInfo> {
    text.char_indices().map(|(i, c)| GlyphInfo { glyph_id: face.glyph_ids[&c], cluster: i as u32 }).collect()
}

fn natural(face: &Face, glyphs: &[GlyphInfo]) -> Vec<GlyphPosition> {
    glyphs
        .iter()
        .map(|glyph| GlyphPosition { x_advance: face.advances[&glyph.glyph_id], x_offset: 0, y_offset: 0 })
        .collect()
}

/// The fields of a vector line after its text.
fn format_run(face: &Face, glyphs: &[GlyphInfo], positions: &[GlyphPosition], size: f32) -> String {
    let pixels = |units: i32| (units as f32 * size / face.units_per_em).to_bits();
    let mut out = glyphs.len().to_string();
    for (glyph, p) in glyphs.iter().zip(positions) {
        let (advance, x, y) = (pixels(p.x_advance), pixels(p.x_offset), pixels(p.y_offset));
        out.push_str(&format!(" {} {} {advance:08x} {x:08x} {y:08x}", glyph.glyph_id, glyph.cluster));
    }
    out
}

fn shape(face: &Face, text: &str, size: f32) -> String {
    let mut glyphs = unshaped(face, text);
    substitute(&face.gsub, &mut glyphs, false);
    let mut positions = natural(face, &glyphs);
    position(&face.gpos, &glyphs, &mut positions, false);
    format_run(face, &glyphs, &positions, size)
}

/// The lines of one kind, as the size, the text and the expected run.
fn expected(kind: &str) -> Vec<(f32, String, String)> {
    let file = std::fs::read_to_string(format!("{VECTORS}shape-regular.txt")).expect("the vectors are in the repository");
    let mut out = Vec::new();
    for line in file.lines() {
        let fields: Vec<&str> = line.splitn(4, ' ').collect();
        if fields[0] == kind {
            let size = f32::from_bits(u32::from_str_radix(fields[1], 16).unwrap());
            out.push((size, decode(fields[2]), fields[3].to_string()));
        }
    }
    out
}

fn decode(hex: &str) -> String {
    let bytes = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn demo_words() {
    let face = load_face();
    let words = expected("S");
    assert_eq!(words.len(), 52);
    for (size, text, run) in words {
        assert_eq!(shape(&face, &text, size), run, "{text:?}");
    }
}

#[test]
fn every_ascii_pair_and_ligature() {
    let face = load_face();
    let mut adjusted = BTreeMap::new();
    for (size, text, run) in expected("P") {
        assert_eq!(size, 16.0);
        adjusted.insert(text, run);
    }
    assert_eq!(adjusted.len(), 225);

    let mut texts = vec!["ffi".to_string(), "ffl".to_string()];
    for first in '!'..='~' {
        for second in '!'..='~' {
            texts.push(format!("{first}{second}"));
        }
    }
    let mut met = 0;
    for text in &texts {
        let run = match adjusted.get(text) {
            Some(run) => {
                met += 1;
                run.clone()
            }
            // A pair the file does not list is only mapped and measured.
            None => {
                let glyphs = unshaped(&face, text);
                format_run(&face, &glyphs, &natural(&face, &glyphs), 16.0)
            }
        };
        assert_eq!(shape(&face, text, 16.0), run, "{text:?}");
    }
    assert_eq!(met, adjusted.len());
}
