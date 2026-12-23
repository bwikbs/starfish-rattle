//! Writes what starfish-rs makes of the demo page and of its fonts as test vectors, or prints the
//! display list of any page. The file format is appendix D of docs/PLAN.md and 2.2 of docs/PLAN-M2.md.
//!
//! tool/ref-setup.sh puts this into out/ref-src/crates/paint/examples/. Then, in out/ref-src:
//! cargo run --locked -p starfish-paint --no-default-features --example refdump \
//!   --target-dir ../ref-target -- ../../tests/vectors
//! For one page: .. -- PAGE.html WIDTH

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use rustybuzz::ttf_parser::{Face, GlyphId, OutlineBuilder};
use starfish_layout::{
    layout, BoxKind, FontKerning, FontQuery, FontStyle, FontWeight, LayoutBox, Rect,
};
use starfish_paint::display::{build_display_list, Radii};
use starfish_paint::{
    BlendMode, Document, FontDb, FontMeasurer, ImageStore, LocalLoader, NodeId, NodeKind, PaintCmd,
    ShapedGlyph, Url,
};
use starfish_style::{GradientStop, GradientStopPos, LinearGradient, Rgba, Viewport};

const REGULAR: u16 = 400;
const BOLD: u16 = 700;
const LIGATURES: [&str; 5] = ["ff", "fi", "fl", "ffi", "ffl"];
const GLYPH_SIZES: [f32; 4] = [16.0, 28.0, 32.0, 13.0];
const WORD_SIZES: [f32; 2] = [16.0, 28.0];
/// A power of two times 1/2048 em, so that these positions are exact.
const PAIR_SIZE: f32 = 16.0;
const DEMO_WIDTH: f32 = 800.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match &args[..] {
        [out] => out,
        [page, width] => {
            let width = width.parse().expect("a width");
            print!(
                "{}",
                dump_page(Path::new(page), width, &FontDb::vendored_only()).display
            );
            return;
        }
        _ => panic!("usage: refdump OUTPUT_FOLDER | refdump PAGE.html WIDTH"),
    };
    let write =
        |name: &str, text: String| std::fs::write(Path::new(out).join(name), text).expect(name);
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

    let page = dump_page(
        &root.join("../../docs/examples/demo.html"),
        DEMO_WIDTH,
        &fonts,
    );
    write("demo-layout-ref.txt", page.boxes);
    write(
        "shape-regular.txt",
        dump_shapes(&regular, &fonts, &page.words),
    );
    write("demo-ref.txt", page.display);
}

struct PageDump {
    boxes: String,
    words: BTreeSet<String>,
    display: String,
}

fn dump_page(path: &Path, width: f32, fonts: &FontDb) -> PageDump {
    let path = path.canonicalize().expect("the page");
    let doc = starfish_html::parse(&std::fs::read_to_string(&path).expect("a page of UTF-8"));
    let mut css = String::new();
    collect_css(&doc, doc.root(), &mut css);
    let styled = starfish_style::style_tree_vp(
        &doc,
        &[starfish_css::parse_stylesheet(&css)],
        Viewport::from_width(width),
    );
    let base = Url::from_file_path(&path).expect("the URL of the page");
    let mut images = ImageStore::new(base, &LocalLoader);
    load_images(&doc, doc.root(), &mut images);
    let page = layout(&doc, &styled, width, &FontMeasurer(fonts), &images);
    let mut boxes = String::new();
    let mut words = BTreeSet::from([" ".to_string()]);
    dump_box(&page, 0, &mut boxes, &mut words);
    let canvas = (width, page.page_extent(&styled, (width, 0.0)).1.round());
    let list = build_display_list(&page, &styled, fonts, &images, &doc, canvas);
    let display = dump_display(&list, canvas, &images);
    PageDump {
        boxes,
        words,
        display,
    }
}

/// The display list and the layout only look at what is loaded before.
fn load_images(doc: &Document, node: NodeId, images: &mut ImageStore) {
    if let (Some("img"), Some(src)) = (doc.tag_name(node), doc.get_attribute(node, "src")) {
        images.get(src);
    }
    for child in doc.children(node) {
        load_images(doc, child, images);
    }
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

fn rect_field(r: &Rect) -> String {
    floats(&[r.x, r.y, r.width, r.height])
}

/// `corners` with the width first: TL TR BR BL, then the heights.
fn corners_field(r: &Radii) -> String {
    floats(&r.x) + &floats(&r.y)
}

fn color_field(c: &Rgba) -> String {
    format!(" {}", hex(&[c.r, c.g, c.b, c.a]))
}

/// The line and the stops of a gradient, or `None` for one this port does not have.
fn gradient_field(g: &LinearGradient) -> Option<String> {
    if g.repeating || g.mix != starfish_css::ColorMix::SRGB {
        return None;
    }
    let mut out = match g.corner {
        None => floats(&[g.angle_deg]),
        Some((x, y)) => {
            let (vertical, side) = (
                if y < 0.0 { 't' } else { 'b' },
                if x < 0.0 { 'l' } else { 'r' },
            );
            format!(" corner-{vertical}{side}")
        }
    };
    write!(out, " {}", g.stops.len()).unwrap();
    for GradientStop { color, pos, hint } in &g.stops {
        let pos = match pos {
            None => " -".to_string(),
            Some(GradientStopPos::Px(v)) => floats(&[*v]) + "px",
            Some(GradientStopPos::Frac(v)) => floats(&[*v]) + "%",
            Some(GradientStopPos::Calc { .. }) => return None,
        };
        if hint.is_some() {
            return None;
        }
        out += &(color_field(color) + &pos);
    }
    Some(out)
}

/// `None`: something that this port does not have, or a plain command with an extra that it does not have.
fn dump_command(cmd: &PaintCmd, images: &ImageStore) -> Option<String> {
    Some(match cmd {
        PaintCmd::FillRect {
            rect,
            color,
            radius,
            blend: BlendMode::Normal,
        } => {
            let color = color_field(color);
            if radius.is_zero() {
                format!("F{}{color}", rect_field(rect))
            } else {
                format!("R{}{}{color}", rect_field(rect), corners_field(radius))
            }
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
        } if features.is_empty() && variations.is_empty() => format!(
            "T{} {}{}{} {}",
            floats(&[origin.0, origin.1, *font_size]),
            weight.0,
            floats(&[*ascent]),
            color_field(color),
            hex(text.as_bytes())
        ),
        PaintCmd::FillRing {
            outer,
            outer_radius,
            inner,
            inner_radius,
            color,
        } => format!(
            "O{}{}{}{}{}",
            rect_field(outer),
            corners_field(outer_radius),
            rect_field(inner),
            corners_field(inner_radius),
            color_field(color)
        ),
        PaintCmd::GradientRect {
            rect,
            gradient,
            radius,
            blend: BlendMode::Normal,
        } => {
            format!(
                "G{}{}{}",
                rect_field(rect),
                corners_field(radius),
                gradient_field(gradient)?
            )
        }
        PaintCmd::BoxShadow {
            rect,
            radius,
            color,
            blur,
            spread,
            offset,
            inset: false,
        } => format!(
            "S{}{}{}{}",
            rect_field(rect),
            corners_field(radius),
            color_field(color),
            floats(&[*blur, *spread, offset.0, offset.1])
        ),
        PaintCmd::ImageBlit {
            dest,
            src,
            src_crop,
            smooth: _,
            blend: BlendMode::Normal,
        } => {
            let image = images.peek(src)?;
            let whole = Rect {
                x: 0.0,
                y: 0.0,
                width: image.width as f32,
                height: image.height as f32,
            };
            if *src_crop != whole {
                return None;
            }
            format!("I{} {} {}", rect_field(dest), image.width, image.height)
        }
        PaintCmd::PushLayer {
            opacity,
            filter,
            blend: BlendMode::Normal,
            mask: None,
        } if filter.is_empty() => {
            format!("L{}", floats(&[*opacity]))
        }
        PaintCmd::PopLayer => "P".to_string(),
        _ => return None,
    })
}

fn dump_display(list: &[PaintCmd], (width, height): (f32, f32), images: &ImageStore) -> String {
    let mut out = format!("# canvas {width} {height}\n");
    let mut kinds = BTreeSet::new();
    let mut lines = String::new();
    for cmd in list {
        let line = dump_command(cmd, images).unwrap_or_else(|| {
            let name = format!("{cmd:?}");
            format!("X {}", name.split([' ', '(']).next().unwrap())
        });
        kinds.insert(line.as_bytes()[0]);
        writeln!(lines, "{line}").unwrap();
    }
    // Always the first two, as the demo's file had them before the others existed.
    for (kind, fields) in [
        (b'F', "x y width height color"),
        (b'T', "x y font_size weight ascent color text"),
        (b'R', "x y width height (corner width)*4 (corner height)*4 color; corners are TL TR BR BL"),
        (b'O', "outer: x y width height corners*8, inner: the same, color"),
        (b'G', "x y width height corners*8 degrees-or-corner count (color position)..; 3f800000% is all of the line"),
        (b'S', "x y width height corners*8 color blur spread dx dy"),
        (b'I', "x y width height image_width image_height"),
        (b'L', "opacity, for all until its P"),
    ] {
        if b"FT".contains(&kind) || kinds.contains(&kind) {
            writeln!(out, "# {} {fields}", kind as char).unwrap();
        }
    }
    out + &lines
}
