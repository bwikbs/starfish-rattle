// Compares with the masks of starfish-rs (tests/vectors, format in PLAN appendix D).

use starfish_glyph::{Outline, rasterize};
use std::collections::BTreeMap;

const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/vectors/");

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{VECTORS}{name}")).expect("the vectors are in the repository")
}

fn float(field: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(field, 16).unwrap())
}

/// The segments of an `O` line.
fn outline(units_per_em: u16, segments: &[&str]) -> Outline {
    let mut o = Outline::new(units_per_em);
    let mut i = 0;
    while i < segments.len() {
        let at = |n: usize| float(segments[i + n]);
        i += match segments[i] {
            "M" => { o.move_to(at(1), at(2)); 3 }
            "L" => { o.line_to(at(1), at(2)); 3 }
            "Q" => { o.quad_to(at(1), at(2), at(3), at(4)); 5 }
            "Z" => { o.close(); 1 }
            other => panic!("unknown segment {other}"),
        };
    }
    o
}

#[test]
fn the_masks_are_those_of_the_reference() {
    let face = read("face-regular.txt");
    let mut units_per_em = 0;
    let mut advances = BTreeMap::new();
    let mut outlines = BTreeMap::new();
    for line in face.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        match fields[0] {
            "H" => units_per_em = fields[1].parse().unwrap(),
            "A" => { advances.insert(fields[1], fields[2].parse().unwrap()); }
            "O" => { outlines.insert(fields[1], fields[3..].to_vec()); }
            _ => {}
        }
    }

    let masks = read("glyph-regular.txt");
    let mut checked = 0;
    for line in masks.lines().filter(|line: &&str| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split(' ').collect();
        let (size, id) = (fields[1], fields[2]);
        let g = rasterize(outline(units_per_em, &outlines[id]), float(size), advances[id]);
        let mut coverage: String = g.coverage.iter().map(|c| format!("{c:02x}")).collect();
        if coverage.is_empty() {
            coverage.push('-');
        }
        let advance = g.advance.to_bits();
        let ours = format!("G {size} {id} {} {} {} {} {advance:08x} {coverage}", g.width, g.height, g.left, g.top);
        assert_eq!(ours, line);
        checked += 1;
    }
    assert_eq!(checked, 408);
}
