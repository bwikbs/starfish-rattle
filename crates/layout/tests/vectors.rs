//! The demo page against `tests/vectors/demo-layout.txt`, and that against what starfish-rs lays out, which
//! does not cut lengths to 1/64 px.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport, layout};
use starfish_style::style_tree;

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../tests/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The widths of the vector's words, with the metrics of DejaVu Sans.
struct Recorded(Vec<(String, f32)>);

impl TextMeasurer for Recorded {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        if text == " " {
            return 651.0 / 2048.0 * font.size;
        }
        // A part of a word, where a line could end, is not in the vector.
        self.0.iter().find(|w| w.0 == text).map_or(0.0, |w| w.1)
    }

    /// All at the first one, so that the parts of a word are as wide as that.
    fn char_widths(&self, text: &str, font: &FontQuery) -> Vec<f32> {
        let mut widths = vec![0.0; text.chars().count()];
        widths[0] = self.measure(text, font);
        widths
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        let (ascent, descent) = if font.size == 28.0 {
            (26.0, 7.0)
        } else {
            (15.0, 4.0)
        };
        LineMetrics {
            ascent,
            descent,
            line_gap: 0.0,
            x_height: 0.0,
        }
    }
}

fn unhex(s: &str) -> String {
    let byte = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap();
    String::from_utf8((0..s.len()).step_by(2).map(byte).collect()).unwrap()
}

#[test]
fn demo_boxes_equal_the_vector_to_the_bit() {
    let vector = read("vectors/demo-layout.txt");
    let want: Vec<&str> = vector
        .lines()
        .filter(|l: &&str| l.starts_with("B "))
        .collect();
    let mut words = Vec::new();
    for line in &want {
        let f: Vec<&str> = line.split(' ').collect();
        if f[7] != "-" {
            let width = f32::from_bits(u32::from_str_radix(f[5], 16).unwrap());
            words.push((unhex(f[7]), width));
        }
    }

    let html = read("../docs/examples/demo.html");
    let css = html
        .split("<style>")
        .nth(1)
        .unwrap()
        .split("</style>")
        .next()
        .unwrap();
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(css)]);
    let tree = layout(
        &doc,
        &styled,
        Viewport::from_width(800.0),
        &ImageSizes::new(),
        &Recorded(words),
    );

    let mut got = Vec::new();
    let mut stack = vec![(tree.root(), 0)];
    while let Some((id, depth)) = stack.pop() {
        let b = tree.get(id);
        let r = b.dimensions.content;
        let [x, y, w, h] = [r.x, r.y, r.width, r.height].map(f32::to_bits);
        let text = b.text.as_deref().unwrap_or_default();
        let hex: String = text.bytes().map(|c| format!("{c:02x}")).collect();
        let text = if hex.is_empty() { "-" } else { &hex };
        got.push(format!(
            "B {depth} {:?} {x:08x} {y:08x} {w:08x} {h:08x} {text}",
            b.kind
        ));
        stack.extend(b.children.iter().rev().map(|c| (*c, depth + 1)));
    }
    assert_eq!(got, want);
}

#[test]
fn demo_boxes_are_near_the_reference() {
    let [ours, reference] = ["vectors/demo-layout.txt", "vectors/demo-layout-ref.txt"].map(read);
    assert_eq!(ours.lines().count(), reference.lines().count());
    let lines = ours.lines().zip(reference.lines());
    for (a, b) in lines.filter(|l| l.0.starts_with("B ")) {
        let [a, b] = [a, b].map(|l: &str| l.split(' ').collect::<Vec<&str>>());
        for (i, (a, b)) in a.iter().zip(&b).enumerate() {
            let number = |s: &str| f32::from_bits(u32::from_str_radix(s, 16).unwrap());
            let near = (3..7).contains(&i) && (number(a) - number(b)).abs() <= 1.0 / 16.0;
            assert!(a == b || near, "{a} {b}");
        }
    }
}
