//! Writes what starfish-rs makes of the demo page and of its fonts as test vectors.
//! The file format is appendix D of docs/PLAN.md.
//!
//! tool/ref-setup.sh puts this into out/ref-src/crates/paint/examples/. Then, in out/ref-src:
//! cargo run --locked -p starfish-paint --no-default-features --example refdump \
//!   --target-dir ../ref-target -- ../../tests/vectors

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use rustybuzz::ttf_parser::{Face, GlyphId, OutlineBuilder};
use starfish_layout::{layout, BoxKind, FontKerning, FontQuery, FontStyle, FontWeight, LayoutBox};
use starfish_paint::display::build_display_list;
use starfish_paint::{
    BlendMode, Document, FontDb, FontMeasurer, ImageStore, LocalLoader, NodeId, NodeKind, PaintCmd,
    ShapedGlyph, Url,
};

const REGULAR: u16 = 400;
const BOLD: u16 = 700;
const LIGATURES: [&str; 5] = ["ff", "fi", "fl", "ffi", "ffl"];
const GLYPH_SIZES: [f32; 4] = [16.0, 28.0, 32.0, 13.0];
const WORD_SIZES: [f32; 2] = [16.0, 28.0];
/// A power of two times 1/2048 em, so that these positions are exact.
const PAIR_SIZE: f32 = 16.0;
const DEMO_WIDTH: f32 = 800.0;

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: refdump OUTPUT_FOLDER");
    let write =
        |name: &str, text: String| std::fs::write(Path::new(&out).join(name), text).expect(name);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fonts = FontDb::vendored_only();

    let [regular, bold] = ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf"]
        .map(|f| std::fs::read(root.join("assets").join(f)).expect(f));
    let [regular, bold] = [&regular, &bold].map(|bytes| Face::parse(bytes, 0).expect("a font"));
    let used = glyphs(&regular, &fonts, REGULAR);
    write("face-regular.txt", dump_face(&regular, &used));
    write(
        "face-bold.txt",
        dump_face(&bold, &glyphs(&bold, &fonts, BOLD)),
    );
    write("glyph-regular.txt", dump_masks(&fonts, &used));
    write("metrics.txt", dump_metrics(&fonts));

    let html =
        std::fs::read_to_string(root.join("../../docs/examples/demo.html")).expect("demo.html");
    let doc = starfish_html::parse(&html);
    let mut css = String::new();
    collect_css(&doc, doc.root(), &mut css);
    let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(&css)]);
    let images = ImageStore::new(Url::parse("file:///").unwrap(), &LocalLoader);
    let page = layout(&doc, &styled, DEMO_WIDTH, &FontMeasurer(&fonts), &images);
    let mut boxes = String::new();
    let mut words = BTreeSet::from([" ".to_string()]);
    dump_box(&page, 0, &mut boxes, &mut words);
    write("demo-layout.txt", boxes);
    write("shape-regular.txt", dump_shapes(&regular, &fonts, &words));

    let canvas = (
        DEMO_WIDTH,
        page.page_extent(&styled, (DEMO_WIDTH, 0.0)).1.round(),
    );
    let list = build_display_list(&page, &styled, &fonts, &images, &doc, canvas);
    write("demo-display.txt", dump_display(&list, canvas));
}

fn query(weight: u16, size: f32) -> FontQuery<'static> {
    FontQuery {
        family: &[],
        style: FontStyle::Normal,
        weight: FontWeight(weight),
        size,
        letter_spacing: 0.0,
        word_spacing: 0.0,
        features: &[],
        kerning: FontKerning::Auto,
        variations: &[],
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_string();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The fields of a line that are floats, each after a space.
fn floats(values: &[f32]) -> String {
    values
        .iter()
        .map(|v| format!(" {:08x}", v.to_bits()))
        .collect()
}

fn chars() -> impl Iterator<Item = char> {
    (' '..='~').chain(['\u{a0}', '\u{2014}'])
}

/// The glyphs of `chars` and of the ligatures.
fn glyphs(face: &Face, fonts: &FontDb, weight: u16) -> BTreeSet<u16> {
    let mapped = chars().map(|c| face.glyph_index(c).expect("the face has every character").0);
    let shaped = LIGATURES
        .iter()
        .flat_map(|s| fonts.shape(s, &query(weight, PAIR_SIZE)).to_vec());
    mapped.chain(shaped.map(|g| g.glyph_id)).collect()
}

#[derive(Default)]
struct Segments {
    count: usize,
    text: String,
}

impl Segments {
    fn add(&mut self, name: char, points: &[f32]) {
        self.count += 1;
        write!(self.text, " {name}{}", floats(points)).unwrap();
    }
}

impl OutlineBuilder for Segments {
    fn move_to(&mut self, x: f32, y: f32) {
        self.add('M', &[x, y]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.add('L', &[x, y]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.add('Q', &[x1, y1, x, y]);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
        unreachable!("TrueType outlines have no cubic curves");
    }
    fn close(&mut self) {
        self.add('Z', &[]);
    }
}

fn dump_face(face: &Face, glyphs: &BTreeSet<u16>) -> String {
    let mut out = String::from("# H upem ascender descender line_gap num_glyphs\n");
    let (upem, count) = (face.units_per_em(), face.number_of_glyphs());
    writeln!(
        out,
        "H {upem} {} {} {} {count}",
        face.ascender(),
        face.descender(),
        face.line_gap()
    )
    .unwrap();
    out += "# C code_point glyph\n";
    for c in chars() {
        writeln!(out, "C {:04x} {}", c as u32, face.glyph_index(c).unwrap().0).unwrap();
    }
    out += "# A glyph advance\n";
    for &g in glyphs {
        writeln!(out, "A {g} {}", face.glyph_hor_advance(GlyphId(g)).unwrap()).unwrap();
    }
    out += "# O glyph count segment..\n";
    for &g in glyphs {
        let mut segments = Segments::default();
        face.outline_glyph(GlyphId(g), &mut segments);
        writeln!(out, "O {g} {}{}", segments.count, segments.text).unwrap();
    }
    out
}

fn dump_masks(fonts: &FontDb, glyphs: &BTreeSet<u16>) -> String {
    let mut out = String::from("# G size glyph width height left top advance coverage\n");
    let face = fonts.shape(" ", &query(REGULAR, PAIR_SIZE))[0].face;
    for size in GLYPH_SIZES {
        for &g in glyphs {
            let m = fonts.rasterize_indexed_glyph(face, g, &query(REGULAR, size));
            let place = format!("{} {} {} {}", m.width, m.height, m.left, m.top);
            writeln!(
                out,
                "G{} {g} {place}{} {}",
                floats(&[size]),
                floats(&[m.advance]),
                hex(&m.coverage)
            )
            .unwrap();
        }
    }
    out
}

fn dump_metrics(fonts: &FontDb) -> String {
    let mut out = String::from("# M weight size ascent descent line_gap\n");
    for weight in [REGULAR, BOLD] {
        for size in 10..=40 {
            let m = fonts.line_metrics(&query(weight, size as f32));
            writeln!(
                out,
                "M {weight}{}",
                floats(&[size as f32, m.ascent, m.descent, m.line_gap])
            )
            .unwrap();
        }
    }
    out
}

fn dump_run(kind: char, size: f32, text: &str, glyphs: &[ShapedGlyph]) -> String {
    let mut out = format!(
        "{kind}{} {} {}",
        floats(&[size]),
        hex(text.as_bytes()),
        glyphs.len()
    );
    for g in glyphs {
        write!(
            out,
            " {} {}{}",
            g.glyph_id,
            g.cluster,
            floats(&[g.x_advance, g.x_offset, g.y_offset])
        )
        .unwrap();
    }
    out + "\n"
}

fn dump_shapes(face: &Face, fonts: &FontDb, words: &BTreeSet<String>) -> String {
    let scale = PAIR_SIZE / face.units_per_em() as f32;
    let mut out =
        String::from("# S size text count (glyph cluster x_advance x_offset y_offset)..\n");
    for size in WORD_SIZES {
        for word in words {
            out += &dump_run('S', size, word, &fonts.shape(word, &query(REGULAR, size)));
        }
    }
    out += "# P: as S, for the pairs of U+0021..=U+007E and the ligatures that are not what cmap and hmtx say\n";
    let pairs = ('!'..='~').flat_map(|a| ('!'..='~').map(move |b| format!("{a}{b}")));
    // The ligatures of two characters are among the pairs.
    for text in pairs.chain(
        LIGATURES
            .iter()
            .filter(|s| s.len() > 2)
            .map(|s| s.to_string()),
    ) {
        let shaped = fonts.shape(&text, &query(REGULAR, PAIR_SIZE));
        let plain = text.char_indices().map(|(cluster, c)| {
            let glyph = face.glyph_index(c).unwrap();
            let x_advance = face.glyph_hor_advance(glyph).unwrap() as f32 * scale;
            ShapedGlyph {
                face: shaped[0].face,
                glyph_id: glyph.0,
                x_advance,
                x_offset: 0.0,
                y_offset: 0.0,
                cluster,
            }
        });
        if shaped.to_vec() != plain.collect::<Vec<_>>() {
            out += &dump_run('P', PAIR_SIZE, &text, &shaped);
        }
    }
    out
}

fn collect_css(doc: &Document, node: NodeId, css: &mut String) {
    for child in doc.children(node) {
        match doc.kind(child) {
            NodeKind::Text(text) if doc.tag_name(node) == Some("style") => {
                css.push_str(text);
                css.push('\n');
            }
            _ => collect_css(doc, child, css),
        }
    }
}

fn dump_box(b: &LayoutBox, depth: usize, out: &mut String, words: &mut BTreeSet<String>) {
    if depth == 0 {
        out.push_str("# B depth kind x y width height text\n");
    }
    let (r, text) = (b.dimensions().content, b.text().unwrap_or(""));
    let place = floats(&[r.x, r.y, r.width, r.height]);
    writeln!(
        out,
        "B {depth} {:?}{place} {}",
        b.kind(),
        hex(text.as_bytes())
    )
    .unwrap();
    if b.kind() == BoxKind::TextRun {
        words.insert(text.to_string());
    }
    for child in b.children() {
        dump_box(child, depth + 1, out, words);
    }
}

fn dump_display(list: &[PaintCmd], (width, height): (f32, f32)) -> String {
    let mut out = format!("# canvas {width} {height}\n# F x y width height color\n");
    out += "# T x y font_size weight ascent color text\n";
    for cmd in list {
        let line = match cmd {
            PaintCmd::FillRect {
                rect,
                color,
                radius,
                blend: BlendMode::Normal,
            } if *radius == Default::default() => {
                let place = floats(&[rect.x, rect.y, rect.width, rect.height]);
                format!("F{place} {}", hex(&[color.r, color.g, color.b, color.a]))
            }
            PaintCmd::GlyphRun {
                origin,
                text,
                font_size,
                weight,
                style: FontStyle::Normal,
                family: _,
                color,
                ascent,
                letter_spacing: 0.0,
                word_spacing: 0.0,
                features,
                kerning: FontKerning::Auto,
                variations,
            } if features.is_empty() && variations.is_empty() => {
                let place = format!(
                    "{} {}{}",
                    floats(&[origin.0, origin.1, *font_size]),
                    weight.0,
                    floats(&[*ascent])
                );
                format!(
                    "T{place} {} {}",
                    hex(&[color.r, color.g, color.b, color.a]),
                    hex(text.as_bytes())
                )
            }
            // Also a rectangle or text with something that this port does not have.
            other => {
                let name = format!("{other:?}");
                format!("X {}", name.split([' ', '(']).next().unwrap())
            }
        };
        writeln!(out, "{line}").unwrap();
    }
    out
}
