use starfish_ttf::{Face, PathSeg};

/// Rebuilds every record from the font, and compares it with the line in the file.
fn check(vectors: &str, font: &str, records: usize) {
    let vectors = std::fs::read_to_string(vectors).unwrap();
    let face = Face::parse(std::fs::read(font).unwrap()).ok().unwrap();
    let mut checked = 0;
    for line in vectors.lines().filter(|line: &&str| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(' ').collect();
        let ours = match fields[0] {
            "H" => format!(
                "H {} {} {} {} {}",
                face.units_per_em(),
                face.ascender(),
                face.descender(),
                face.line_gap(),
                face.number_of_glyphs()
            ),
            "C" => {
                let c = char::from_u32(u32::from_str_radix(fields[1], 16).unwrap()).unwrap();
                format!("C {} {}", fields[1], face.glyph_index(c).unwrap_or(0))
            }
            "A" => {
                let advance = face.glyph_hor_advance(fields[1].parse().unwrap()).unwrap();
                format!("A {} {advance}", fields[1])
            }
            "O" => outline(&face, fields[1]),
            other => panic!("unknown record {other}"),
        };
        assert_eq!(ours, line);
        checked += 1;
    }
    assert_eq!(checked, records);
}

fn outline(face: &Face, id: &str) -> String {
    let segments = face.outline_glyph(id.parse().unwrap()).unwrap_or_default();
    let mut line = format!("O {id} {}", segments.len());
    for segment in segments {
        let (name, values) = match segment {
            PathSeg::MoveTo { x, y } => ("M", vec![x, y]),
            PathSeg::LineTo { x, y } => ("L", vec![x, y]),
            PathSeg::QuadTo { x1, y1, x, y } => ("Q", vec![x1, y1, x, y]),
            PathSeg::Close => ("Z", vec![]),
        };
        line.push(' ');
        line.push_str(name);
        for value in values {
            line.push_str(&format!(" {:08x}", value.to_bits()));
        }
    }
    line
}

#[test]
fn regular_face_matches_the_reference() {
    check(
        "../../tests/vectors/face-regular.txt",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        302,
    );
}

#[test]
fn bold_face_matches_the_reference() {
    check(
        "../../tests/vectors/face-bold.txt",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        302,
    );
}
