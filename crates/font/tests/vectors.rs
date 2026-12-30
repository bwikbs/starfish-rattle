// Compares with what starfish-rs shapes, measures and draws (tests/vectors, format in PLAN appendix D).

use starfish_font::{DEFAULT_BOLD_PATH, DEFAULT_REGULAR_PATH, FaceId, Families, FontDb, FontSpec};

const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/vectors/");

/// Rebuilds every record of a file with `ours`, and compares it with the line in the file.
fn check(name: &str, records: usize, ours: impl Fn(&FontDb, &[&str]) -> String) {
    let read = |path: &str| std::fs::read(path).expect("the DejaVu fonts are installed");
    let db = FontDb::from_bytes(read(DEFAULT_REGULAR_PATH), Some(read(DEFAULT_BOLD_PATH))).unwrap();
    let text = std::fs::read_to_string(format!("{VECTORS}{name}")).expect("the vectors are in the repository");
    let mut checked = 0;
    for line in text.lines().filter(|line: &&str| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(' ').collect();
        assert_eq!(ours(&db, &fields), line);
        checked += 1;
    }
    assert_eq!(checked, records);
}

fn font(weight: u16, size: f32) -> FontSpec {
    FontSpec { families: Families::SANS, weight, italic: false, size, letter_spacing: 0.0 }
}

fn float(field: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(field, 16).unwrap())
}

#[test]
fn line_metrics_match_the_reference() {
    check("metrics.txt", 62, |db, fields| {
        let m = db.line_metrics(&font(fields[1].parse().unwrap(), float(fields[2])));
        let [ascent, descent, line_gap] = [m.ascent, m.descent, m.line_gap].map(f32::to_bits);
        format!("M {} {} {ascent:08x} {descent:08x} {line_gap:08x}", fields[1], fields[2])
    });
}

/// The words of the demo (`S`), and every pair and ligature of ASCII that is kerned or replaced (`P`).
#[test]
fn shaped_runs_match_the_reference() {
    check("shape-regular.txt", 277, |db, fields| {
        let bytes = (0..fields[2].len()).step_by(2).map(|i| u8::from_str_radix(&fields[2][i..i + 2], 16).unwrap());
        let text = String::from_utf8(bytes.collect()).unwrap();
        let shaped = db.shape(&text, &font(400, float(fields[1])));
        let mut line = format!("{} {} {} {}", fields[0], fields[1], fields[2], shaped.len());
        for g in shaped {
            let [advance, x, y] = [g.x_advance, g.x_offset, g.y_offset].map(f32::to_bits);
            line.push_str(&format!(" {} {} {advance:08x} {x:08x} {y:08x}", g.glyph_id, g.cluster));
        }
        line
    });
}

#[test]
fn masks_match_the_reference() {
    check("glyph-regular.txt", 408, |db, fields| {
        let g = db.rasterize_indexed_glyph(FaceId::Regular, false, fields[2].parse().unwrap(), float(fields[1]));
        let mut coverage: String = g.coverage.iter().map(|c| format!("{c:02x}")).collect();
        if coverage.is_empty() {
            coverage.push('-');
        }
        let place = format!("{} {} {} {}", g.width, g.height, g.left, g.top);
        format!("G {} {} {place} {:08x} {coverage}", fields[1], fields[2], g.advance.to_bits())
    });
}
