//! The stages of the pipeline as text, to compare two builds of the engine, or one with starfish-rs.
//! Fields are separated by spaces. An `f32` is the 8 hex digits of its bits, and a text is the hex of its UTF-8.

use starfish_dom::Document;
use starfish_layout::{BoxTree, layout};
use starfish_paint::{FontMeasurer, PaintCmd, build_display_list};
use starfish_style::{ComputedStyle, Length, LineHeight, Rgba, StyledTree};

use crate::{FontDb, image_size, style_page};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpStage { Dom, Style, Layout, Display }

/// One stage of rendering a page, with the arguments of `render`. Every line ends with a newline.
pub fn dump(stage: DumpStage, html: &str, css: Option<&str>, viewport_width: f32, fonts: &FontDb) -> String {
    let (doc, styled) = style_page(html, css);
    match stage {
        DumpStage::Dom => return doc.serialize(doc.root()) + "\n",
        DumpStage::Style => return dump_styles(&doc, &styled),
        DumpStage::Layout | DumpStage::Display => {}
    }
    let tree = layout(&doc, &styled, viewport_width, &FontMeasurer(fonts));
    if stage == DumpStage::Layout {
        return dump_boxes(&tree);
    }
    let (width, height) = image_size(viewport_width, &tree);
    dump_commands(&build_display_list(&tree, &doc, &styled, fonts, (width as f32, height as f32)))
}

/// `S <node> <tag> <property>=<value>..`, by node index.
fn dump_styles(doc: &Document, styled: &StyledTree) -> String {
    let mut out = String::new();
    for i in 0..doc.len() {
        let id = starfish_dom::NodeId::from_index(i);
        if let (Some(tag), Some(style)) = (doc.tag_name(id), styled.get(id)) {
            out.push_str(&format!("S {i} {tag} {}\n", style_fields(style)));
        }
    }
    out
}

fn style_fields(s: &ComputedStyle) -> String {
    let families: Vec<String> = s.font_family.iter().map(|f| text(f)).collect();
    let line_height = match s.line_height {
        LineHeight::Normal => "normal".to_string(),
        LineHeight::Number(n) => format!("{}em", bits(n)),
        LineHeight::Px(px) => format!("{}px", bits(px)),
    };
    [
        format!("display={:?}", s.display),
        format!("width={} height={}", length(s.width), length(s.height)),
        format!("margin={}", sides([s.margin_top, s.margin_right, s.margin_bottom, s.margin_left].map(length))),
        format!("padding={}", sides([s.padding_top, s.padding_right, s.padding_bottom, s.padding_left].map(length))),
        format!(
            "border={}",
            sides([s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width].map(bits))
        ),
        format!("border-style={:?} border-color={}", s.border_style, color(s.border_color)),
        format!("color={} background-color={}", color(s.color), color(s.background_color)),
        format!("font-size={} font-weight={} line-height={line_height}", bits(s.font_size), s.font_weight.0),
        format!("text-align={:?} font-family={}", s.text_align, families.join(",")),
    ]
    .join(" ")
}

/// `B <depth> <kind> <x> <y> <width> <height> <text>` of the content areas, in pre-order.
fn dump_boxes(tree: &BoxTree) -> String {
    let mut out = String::new();
    let mut stack = vec![(tree.root(), 0_usize)];
    while let Some((id, depth)) = stack.pop() {
        let b = tree.get(id);
        let c = b.dimensions.content;
        let area = [c.x, c.y, c.width, c.height].map(bits).join(" ");
        out.push_str(&format!("B {depth} {:?} {area} {}\n", b.kind, text(b.text.as_deref().unwrap_or(""))));
        stack.extend(b.children.iter().rev().map(|&c| (c, depth + 1)));
    }
    out
}

/// `F <x> <y> <width> <height> <color>` and `T <x> <y> <font size> <weight> <ascent> <color> <text>`.
fn dump_commands(cmds: &[PaintCmd]) -> String {
    let mut out = String::new();
    for cmd in cmds {
        let line = match cmd {
            PaintCmd::FillRect { rect: r, color: c } => {
                format!("F {} {}\n", [r.x, r.y, r.width, r.height].map(bits).join(" "), color(*c))
            }
            PaintCmd::GlyphRun { origin, text: t, font_size, weight, color: c, ascent } => format!(
                "T {} {} {} {} {} {} {}\n",
                bits(origin.0),
                bits(origin.1),
                bits(*font_size),
                weight.0,
                bits(*ascent),
                color(*c),
                text(t)
            ),
        };
        out.push_str(&line);
    }
    out
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn length(l: Length) -> String {
    match l {
        Length::Px(v) => format!("{}px", bits(v)),
        Length::Percent(v) => format!("{}%", bits(v)),
        Length::Auto => "auto".to_string(),
    }
}

/// Top, right, bottom, left.
fn sides(values: [String; 4]) -> String {
    values.join(",")
}

fn color(c: Rgba) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

fn text(s: &str) -> String {
    if s.is_empty() {
        return "-".to_string();
    }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load_fonts;

    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/vectors/demo-display.txt");
    const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/demo.html");

    fn dump_page(stage: DumpStage, html: &str) -> String {
        let fonts = load_fonts(starfish_font::DEFAULT_REGULAR_PATH, None).unwrap();
        dump(stage, html, None, 800.0, &fonts)
    }

    #[test]
    fn stages_of_a_small_page() {
        let html = "<style>body{margin:0;background:#010203}</style><body><p style=''>é</p>";
        assert_eq!(
            dump_page(DumpStage::Display, html),
            "F 00000000 00000000 44480000 424c0000 010203ff\n\
             T 00000000 41800000 41800000 400 41700000 000000ff c3a9\n"
        );
        let boxes = dump_page(DumpStage::Layout, html);
        assert!(boxes.starts_with("B 0 BlockContainer 00000000 "), "{boxes}");
        assert!(boxes.ends_with(" c3a9\n"), "{boxes}");
        let styles = dump_page(DumpStage::Style, html);
        assert!(styles.contains(" body display=Block "), "{styles}");
        assert!(styles.contains(" background-color=010203ff "), "{styles}");
        assert!(dump_page(DumpStage::Dom, html).ends_with(")\n"));
    }

    #[test]
    fn dumps_are_deterministic() {
        let html = std::fs::read_to_string(DEMO).unwrap();
        for stage in [DumpStage::Dom, DumpStage::Style, DumpStage::Layout, DumpStage::Display] {
            let first = dump_page(stage, &html);
            assert!(!first.is_empty());
            assert_eq!(first, dump_page(stage, &html));
        }
    }

    #[test]
    fn the_demo_has_the_display_list_of_starfish_rs() {
        let vectors = std::fs::read_to_string(VECTORS).unwrap();
        let expected: Vec<&str> = vectors.lines().filter(|l| !l.starts_with('#')).collect();
        let actual = dump_page(DumpStage::Display, &std::fs::read_to_string(DEMO).unwrap());
        assert_eq!(actual.lines().collect::<Vec<&str>>(), expected);
    }
}
