// Ported from starfish-rs crates/paint/src/display.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
// The canvas background and the rounding of borders are from the same file @ 8866dd1.
//! The display list: the backgrounds and borders of all blocks, then all text, each in tree order
//! (CSS 2 Appendix E, for a page without floats, positioning and inline boxes that paint).

use starfish_dom::{Document, NodeId};
use starfish_font::FontDb;
use starfish_layout::{BoxKind, BoxTree, LayoutBox, Rect};
use starfish_style::{BorderStyle, ComputedStyle, Display, FontWeight, Rgba, StyledTree};

use crate::raster::round_half_up;

/// A paint command in page coordinates, which the rasterizer rounds. Colors are straight.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintCmd {
    /// A background or one side of a border.
    FillRect { rect: Rect, color: Rgba },
    /// `origin` is the top left of the content area. The baseline is at `origin.1 + ascent`.
    GlyphRun { origin: (f32, f32), text: String, font_size: f32, weight: FontWeight, color: Rgba, ascent: f32 },
}

/// The canvas background, then all backgrounds and borders, then all text. `canvas` is the (width, height) of the image.
pub fn build_display_list(
    tree: &BoxTree,
    doc: &Document,
    styled: &StyledTree,
    fonts: &FontDb,
    canvas: (f32, f32),
) -> Vec<PaintCmd> {
    let mut out = Vec::new();
    let source = canvas_source(doc, styled, tree.get(tree.root()).style.node());
    if let Some(style) = source.and_then(|n| styled.get(n)) {
        let rect = Rect { x: 0.0, y: 0.0, width: canvas.0, height: canvas.1 };
        out.push(PaintCmd::FillRect { rect, color: style.background_color });
    }
    let mut texts = Vec::new();
    for id in tree.preorder() {
        let b = tree.get(id);
        let Some(style) = styled.get(b.style.node()) else { continue };
        match b.kind {
            BoxKind::TextRun => emit_text(b, style, fonts, &mut texts),
            BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image => {
                if source != Some(b.style.node()) {
                    emit_background(b, style, &mut out);
                }
                emit_borders(b, style, &mut out);
            }
            // The style is that of the element around them, which has a box of its own.
            // shortcut: no markers; the package FX draws them.
            BoxKind::InlineBox | BoxKind::AnonymousBlock | BoxKind::LineBox | BoxKind::Marker => {}
        }
    }
    out.extend(texts);
    out
}

/// The element whose background is the canvas's (CSS Backgrounds 3 §2.11.2):
/// the root, or the `<body>` of an HTML root that has none.
fn canvas_source(doc: &Document, styled: &StyledTree, root: NodeId) -> Option<NodeId> {
    let shown = |n: NodeId| styled.get(n).filter(|s| s.display != Display::None);
    if shown(root)?.background_color.a != 0 {
        return Some(root);
    }
    if doc.tag_name(root) != Some("html") {
        return None;
    }
    let body = doc.children(root).into_iter().find(|&n| doc.tag_name(n) == Some("body"))?;
    if shown(body)?.background_color.a != 0 { Some(body) } else { None }
}

fn emit_background(b: &LayoutBox, style: &ComputedStyle, out: &mut Vec<PaintCmd>) {
    if style.background_color.a != 0 {
        out.push(PaintCmd::FillRect { rect: b.dimensions.border_box(), color: style.background_color });
    }
}

fn emit_borders(b: &LayoutBox, style: &ComputedStyle, out: &mut Vec<PaintCmd>) {
    let color = style.border_color;
    if style.border_style != BorderStyle::Solid || color.a == 0 {
        return;
    }
    let edges = b.dimensions.border;
    let bb = b.dimensions.border_box();
    // The outer box goes to whole pixels first, so that the sides meet.
    let (l, t) = (round_half_up(bb.x), round_half_up(bb.y));
    let (r, bot) = (round_half_up(bb.x + bb.width), round_half_up(bb.y + bb.height));
    let (width, height) = (r - l, bot - t);
    let side_height = height - edges.top - edges.bottom;
    let sides = [
        (edges.top, Rect { x: l, y: t, width, height: edges.top }),
        (edges.bottom, Rect { x: l, y: bot - edges.bottom, width, height: edges.bottom }),
        (edges.left, Rect { x: l, y: t + edges.top, width: edges.left, height: side_height }),
        (edges.right, Rect { x: r - edges.right, y: t + edges.top, width: edges.right, height: side_height }),
    ];
    for (side_width, rect) in sides {
        if side_width > 0.0 {
            out.push(PaintCmd::FillRect { rect, color });
        }
    }
}

fn emit_text(b: &LayoutBox, style: &ComputedStyle, fonts: &FontDb, out: &mut Vec<PaintCmd>) {
    let text = b.text.as_deref().unwrap_or("");
    if text.is_empty() {
        return;
    }
    let content = b.dimensions.content;
    out.push(PaintCmd::GlyphRun {
        origin: (content.x, content.y),
        text: text.to_string(),
        font_size: style.font_size,
        weight: style.font_weight,
        color: style.color,
        ascent: fonts.line_metrics(style.font_weight.0, style.font_size).ascent,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page};

    const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
    const BLUE: Rgba = Rgba { r: 0, g: 0, b: 255, a: 255 };

    fn list(html: &str, css: &str) -> Vec<PaintCmd> {
        let fonts = fonts();
        let (doc, styled, tree) = page(html, css, 800.0, &fonts);
        build_display_list(&tree, &doc, &styled, &fonts, (800.0, 600.0))
    }

    fn fills(cmds: &[PaintCmd]) -> Vec<(Rect, Rgba)> {
        let fill = |c: &PaintCmd| match c {
            PaintCmd::FillRect { rect, color } => Some((*rect, *color)),
            _ => None,
        };
        cmds.iter().filter_map(fill).collect()
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }

    #[test]
    fn background_before_border_before_text() {
        let cmds = list(
            "<html><body><div id='d'><p>hi</p></div></body></html>",
            "body{margin:0} #d{background:#ff0000;border:2px solid #0000ff}",
        );
        let is_fill = |c: &PaintCmd, of: Rgba| matches!(c, PaintCmd::FillRect { color, .. } if *color == of);
        let background = cmds.iter().position(|c| is_fill(c, RED)).expect("background");
        let border = cmds.iter().position(|c| is_fill(c, BLUE)).expect("border");
        let glyphs = cmds.iter().position(|c| matches!(c, PaintCmd::GlyphRun { .. })).expect("glyphs");
        assert!(background < border && border < glyphs, "{cmds:?}");
    }

    #[test]
    fn a_later_background_goes_below_earlier_text() {
        let cmds = list(
            "<p>under</p><div>over</div>",
            "body{margin:0} p{margin:0} div{margin-top:-10px;background:#ff0000}",
        );
        assert_eq!(fills(&cmds[..1]), [(rect(0.0, 9.0, 800.0, 19.0), RED)]);
        let texts: Vec<&str> = cmds[1..]
            .iter()
            .map(|c| match c {
                PaintCmd::GlyphRun { text, .. } => text.as_str(),
                PaintCmd::FillRect { .. } => "a fill",
            })
            .collect();
        assert_eq!(texts, ["under", "over"]);
    }

    #[test]
    fn div_with_bg_emits_fillrect_at_its_rect() {
        let cmds = list(
            "<html><body><div id='d'>x</div></body></html>",
            "body{margin:0} #d{width:100px;height:50px;background:#ff0000}",
        );
        assert_eq!(fills(&cmds), [(rect(0.0, 0.0, 100.0, 50.0), RED)]);
    }

    #[test]
    fn transparent_no_border_emits_no_fillrect() {
        let cmds = list("<html><body><p>hi</p></body></html>", "body{margin:0}");
        assert_eq!(fills(&cmds), []);
        assert!(cmds.iter().any(|c| matches!(c, PaintCmd::GlyphRun { .. })));
    }

    #[test]
    fn text_run_carries_parent_color_and_size() {
        let cmds = list(
            "<html><body><p>hi</p></body></html>",
            "body{margin:0} p{margin:0;color:#0000ff;font-size:20px}",
        );
        let ascent = fonts().line_metrics(400, 20.0).ascent;
        let run = PaintCmd::GlyphRun {
            origin: (0.0, 0.0),
            text: "hi".to_string(),
            font_size: 20.0,
            weight: FontWeight(400),
            color: BLUE,
            ascent,
        };
        assert_eq!(cmds, [run]);
    }

    #[test]
    fn body_background_covers_the_canvas_once() {
        let cmds = list("<body><p>hi</p></body>", "body{margin:16px;background:#ff0000}");
        assert_eq!(fills(&cmds), [(rect(0.0, 0.0, 800.0, 600.0), RED)]);
        assert!(matches!(cmds[0], PaintCmd::FillRect { .. }));
    }

    #[test]
    fn root_background_wins_and_body_keeps_its_own() {
        let cmds = list("<body></body>", "html{background:#0000ff} body{margin:10px;height:30px;background:#ff0000}");
        assert_eq!(fills(&cmds), [(rect(0.0, 0.0, 800.0, 600.0), BLUE), (rect(10.0, 10.0, 780.0, 30.0), RED)]);
    }

    #[test]
    fn hidden_elements_give_no_canvas_background() {
        assert_eq!(list("<body>x</body>", "body{display:none;background:#ff0000}"), []);
        let hidden_root = list("<body>x</body>", "html{display:none;background:#ff0000}");
        assert!(!fills(&hidden_root).contains(&(rect(0.0, 0.0, 800.0, 600.0), RED)));
    }

    #[test]
    fn border_sides_are_on_whole_pixels() {
        let cmds = list(
            "<div></div>",
            "body{margin:0} div{margin:10.52px 0 0 5.4px;width:20.3px;height:9px;border:4px solid #0000ff}",
        );
        // The border box is (5.4, 10.52) to (33.7, 27.52).
        let sides = [
            rect(5.0, 11.0, 29.0, 4.0),
            rect(5.0, 24.0, 29.0, 4.0),
            rect(5.0, 15.0, 4.0, 9.0),
            rect(30.0, 15.0, 4.0, 9.0),
        ];
        assert_eq!(fills(&cmds), sides.map(|r| (r, BLUE)));
    }

    #[test]
    fn a_border_half_a_pixel_off_the_page_is_on_it() {
        let border = |margin: &str| {
            let css = format!("body{{margin:0}} div{{margin:{margin};width:9px;height:5px;border:2px solid #0000ff}}");
            fills(&list("<div></div>", &css))[0].0
        };
        // As Chrome draws them.
        assert_eq!(border("-0.5px 0 0 -0.5px"), rect(0.0, 0.0, 13.0, 2.0));
        assert_eq!(border("-1.5px 0 0 -1.5px"), rect(-1.0, -1.0, 13.0, 2.0));
        assert_eq!(border("-0.75px 0 0 -0.75px"), rect(-1.0, -1.0, 13.0, 2.0));
    }

    #[test]
    fn sides_without_width_or_color_are_left_out() {
        let css = "body{margin:0} div{height:9px;border:0 solid #0000ff;border-left-width:3px}";
        assert_eq!(fills(&list("<div></div>", css)), [(rect(0.0, 0.0, 3.0, 9.0), BLUE)]);
        assert_eq!(list("<div></div>", "div{border:4px solid transparent}"), []);
        assert_eq!(list("<div></div>", "div{border:4px none #0000ff}"), []);
    }
}
