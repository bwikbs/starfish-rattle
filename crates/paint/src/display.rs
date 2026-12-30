// Ported from starfish-rs crates/paint/src/display.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
// The canvas background and the rounding of borders are from the same file @ 8866dd1.
// Images are from the same file @ 1a56606, and the order is in order.rs. What is not a plain rect or
// text is in effects.rs.
//! The display list: what to paint, from back to front.

use starfish_dom::{Document, NodeId};
use starfish_font::{FontDb, FontSpec};
use starfish_layout::{BoxKind, BoxTree, LayoutBox, Rect};
use starfish_style::{ComputedStyle, Display, LinearGradient, Rgba, StyledTree};

use crate::clip::Clips;
use crate::decoration::{Decorations, OVER_TEXT, UNDER_TEXT};
use crate::effects::{content_corners, emit_box, emit_lines, emit_marker};
use crate::font_of;
use crate::images::{ImageId, ImageStore};
use crate::order::{Step, own_style, walk};
use crate::svg::{Budget, emit_svg};

/// The radii of the corners in px, `x` across and `y` down: top left, top right, bottom right, bottom
/// left. Those of an element fit its sides: who makes a command scales them down as `RoundRect` does.
/// Those inside its border are what is left of them there, and may not.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Corners {
    pub x: [f32; 4],
    pub y: [f32; 4],
}

impl Corners {
    /// A corner is square if either of its radii is 0 or less. Whether all are.
    pub fn is_square(&self) -> bool {
        self.x.iter().zip(&self.y).all(|(x, y)| *x <= 0.0 || *y <= 0.0)
    }
}

/// A paint command in page coordinates, which the rasterizer rounds. Colors are straight.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintCmd {
    /// A background or one side of a border.
    FillRect { rect: Rect, color: Rgba },
    /// `origin` is the top left of the content area. The baseline is at `origin.1 + ascent`.
    GlyphRun { origin: (f32, f32), text: String, font: FontSpec, color: Rgba, ascent: f32 },
    /// Not for square corners: those take `FillRect`.
    FillRound { rect: Rect, corners: Corners, color: Rgba },
    /// `outer` without `inner`: a round border, or the marker `circle`. An empty `inner` is no hole.
    FillRing { outer: Rect, outer_corners: Corners, inner: Rect, inner_corners: Corners, color: Rgba },
    Gradient { rect: Rect, corners: Corners, gradient: LinearGradient },
    /// The shadow of the border box `rect`. Nothing is painted where that box is.
    Shadow { rect: Rect, corners: Corners, color: Rgba, blur: f32, spread: f32, offset: (f32, f32) },
    /// `corners` are those of `dest`, which is inside the border and the padding.
    Image { dest: Rect, corners: Corners, image: ImageId },
    /// A shape of an `<svg>`: closed contours as lines `[x0, y0, x1, y1]` on the page, cut to `clip`, which is on whole
    /// pixels. Nothing is rounded to them but the clip.
    FillPath { lines: Vec<[f32; 4]>, even_odd: bool, color: Rgba, clip: Rect },
    /// What follows is painted only inside `rect`, if there is one, and inside all of `round`, up to the next `Clip`.
    /// It has no end of its own, and layers do not matter to it. `rect` is on whole pixels and in all of `round`.
    Clip { rect: Option<Rect>, round: Vec<(Rect, Corners)> },
    /// What follows up to its `PopLayer` is painted as one picture, and that with this opacity.
    PushLayer { opacity: f32 },
    PopLayer,
}

/// What `walk` goes over, after the background of the canvas. `canvas` is the (width, height) of the image.
pub fn build_display_list(
    tree: &BoxTree,
    doc: &Document,
    styled: &StyledTree,
    fonts: &FontDb,
    images: &ImageStore,
    canvas: (f32, f32),
) -> Vec<PaintCmd> {
    let mut out = Vec::new();
    let mut decorations = Decorations::new(tree, fonts, canvas);
    let mut left = Budget::new();
    let source = canvas_source(doc, styled, tree.get(tree.root()).style.node());
    let clips = Clips::new(tree, doc, styled);
    let mut clip = PaintCmd::Clip { rect: None, round: Vec::new() };
    let is_visible = |b: &LayoutBox| styled.get(b.style.node()).is_none_or(|s| s.visible);
    walk(tree, doc, styled, &clips, |step| match step {
        Step::Clip(by) => {
            // Nothing was painted with the one before.
            if matches!(out.last(), Some(PaintCmd::Clip { .. })) {
                out.pop();
            }
            clip = clips.command(by);
            out.push(clip.clone());
        }
        Step::Open(opacity) => out.push(PaintCmd::PushLayer { opacity }),
        Step::Close => out.push(PaintCmd::PopLayer),
        Step::Lines(id) => {
            let b = tree.get(id);
            if is_visible(b) {
                emit_lines(b, &mut out);
            }
        }
        Step::Picture(id) => {
            let b = tree.get(id);
            // Of other elements only the box is painted.
            // shortcut: Chrome also has a gray page for an <iframe> without a connection, and the controls of a
            // <video>; draw them when pages need it.
            match (own_style(b, styled), doc.tag_name(b.style.node())) {
                (Some(style), Some("img")) if style.visible => emit_image(b, style, images, &mut out),
                // What is in one that is hidden can show.
                (_, Some("svg")) => emit_svg(b, doc, styled, &mut left, &mut out),
                _ => {}
            }
        }
        Step::Paint(id, opacity) => {
            let b = tree.get(id);
            // Here, as the opacity of the root is that of the canvas, too.
            if let (true, Some(style)) = (id == tree.root(), source.and_then(|n| styled.get(n))) {
                let rect = Rect { x: 0.0, y: 0.0, width: canvas.0, height: canvas.1 };
                if style.background_color.a != 0 {
                    out.push(PaintCmd::FillRect { rect, color: style.background_color });
                }
                // shortcut: one gradient over all of the canvas, where CSS repeats that of the root
                // element's box; repeat it when a page has a root that is lower than the canvas.
                if let Some(gradient) = style.background_image.as_deref() {
                    let corners = Corners::default();
                    out.push(PaintCmd::Gradient { rect, corners, gradient: gradient.clone() });
                }
            }
            if !is_visible(b) {
                return;
            }
            if let Some(style) = own_style(b, styled) {
                emit_box(tree, b, style, source != Some(b.style.node()), &clip, &mut out);
            } else if let Some(style) = styled.get(b.style.node()) {
                match b.kind {
                    BoxKind::InlineBox => emit_box(tree, b, style, source != Some(b.style.node()), &clip, &mut out),
                    BoxKind::TextRun => {
                        decorations.draw(id, style, opacity, &UNDER_TEXT, &mut out);
                        emit_text(b, style, opacity, fonts, &mut out);
                        decorations.draw(id, style, opacity, &OVER_TEXT, &mut out);
                    }
                    BoxKind::Marker if !emit_marker(b, style, fonts, &mut out) => {
                        emit_text(b, style, opacity, fonts, &mut out)
                    }
                    _ => {}
                }
            }
        }
    });
    out
}

/// The element whose background is the canvas's (CSS Backgrounds 3 §2.11.2):
/// the root, or the `<body>` of an HTML root that has none.
fn canvas_source(doc: &Document, styled: &StyledTree, root: NodeId) -> Option<NodeId> {
    let shown = |n: NodeId| styled.get(n).filter(|s| s.display != Display::None);
    let paints = |s: &ComputedStyle| s.background_color.a != 0 || s.background_image.is_some();
    if paints(shown(root)?) {
        return Some(root);
    }
    if doc.tag_name(root) != Some("html") {
        return None;
    }
    let body = doc.children(root).into_iter().find(|&n| doc.tag_name(n) == Some("body"))?;
    if paints(shown(body)?) { Some(body) } else { None }
}

/// The image, or a thin gray frame for a broken one.
fn emit_image(b: &LayoutBox, style: &ComputedStyle, images: &ImageStore, out: &mut Vec<PaintCmd>) {
    let dest = b.dimensions.content;
    if dest.width <= 0.0 || dest.height <= 0.0 {
        return;
    }
    if let Some(image) = images.of_node(b.style.node()) {
        out.push(PaintCmd::Image { dest, corners: content_corners(b, style), image });
        return;
    }
    let (right, bottom) = (dest.x + dest.width - 1.0, dest.y + dest.height - 1.0);
    for rect in [
        Rect { height: 1.0, ..dest },
        Rect { y: bottom, height: 1.0, ..dest },
        Rect { width: 1.0, ..dest },
        Rect { x: right, width: 1.0, ..dest },
    ] {
        out.push(PaintCmd::FillRect { rect, color: Rgba { r: 128, g: 128, b: 128, a: 255 } });
    }
}

/// `opacity` is that of the inline elements around the word. Its color takes it, as a layer for each
/// word would take too long.
fn emit_text(b: &LayoutBox, style: &ComputedStyle, opacity: f32, fonts: &FontDb, out: &mut Vec<PaintCmd>) {
    let text = b.text.as_deref().unwrap_or("");
    if text.is_empty() {
        return;
    }
    let content = b.dimensions.content;
    let font = font_of(style, fonts);
    out.push(PaintCmd::GlyphRun {
        origin: (content.x, content.y),
        text: text.to_string(),
        font,
        color: faded(style.color, opacity),
        ascent: fonts.line_metrics(&font).ascent,
    });
}

pub(crate) fn faded(color: Rgba, opacity: f32) -> Rgba {
    Rgba { a: (color.a as f32 * opacity).round() as u8, ..color }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page, plain};

    const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
    const BLUE: Rgba = Rgba { r: 0, g: 0, b: 255, a: 255 };
    const BLACK: Rgba = Rgba { r: 0, g: 0, b: 0, a: 255 };

    fn list(html: &str, css: &str) -> Vec<PaintCmd> {
        let fonts = fonts();
        let (doc, styled, tree) = page(html, css, 800.0, &fonts);
        build_display_list(&tree, &doc, &styled, &fonts, &ImageStore::new(), (800.0, 600.0))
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
    fn translate_matrix_is_origin_independent() {
        for origin in ["", "transform-origin:0 0;", "transform-origin:9px 100%;"] {
            let css = format!("body{{margin:0}} #d{{{origin}transform:translate(20px,10px);width:40px;height:40px;background:#ff0000}}");
            assert_eq!(fills(&list("<div id=d></div>", &css)), [(rect(20.0, 10.0, 40.0, 40.0), RED)]);
        }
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
                _ => "no text",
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
    fn an_svg_is_only_its_box() {
        // No frame, as that of an image that is not there, and nothing of the text in it.
        let page = "<svg width=20 height=10>text<desc>x</desc></svg>";
        assert_eq!(list(page, "body{margin:0}"), []);
        let cmds = list(page, "body{margin:0} svg{display:block;background:#ff0000;padding:1px}");
        assert_eq!(fills(&cmds), [(rect(0.0, 0.0, 22.0, 12.0), RED)]);
        assert_eq!(cmds.len(), 1);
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
        let ascent = fonts().line_metrics(&plain(20.0)).ascent;
        let run = PaintCmd::GlyphRun {
            origin: (0.0, 0.0),
            text: "hi".to_string(),
            font: plain(20.0),
            color: BLUE,
            ascent,
        };
        assert_eq!(cmds, [run]);
    }

    #[test]
    fn a_run_has_the_font_of_its_element() {
        let cmds = list("<code>a</code>", "code{font:italic bold 18.725px Foo,Consolas;letter-spacing:2px}");
        let [PaintCmd::GlyphRun { font, .. }] = &cmds[..] else { panic!("{cmds:?}") };
        // The size is not cut, as that of what is measured.
        let want = FontSpec { families: starfish_font::Families::MONO, weight: 700, italic: true, size: 18.725, letter_spacing: 2.0 };
        assert_eq!(*font, want);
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

    // From starfish-rs crates/paint/src/display.rs @ 1a56606.

    fn first_fill(cmds: &[PaintCmd], of: Rgba) -> usize {
        cmds.iter().position(|c| matches!(c, PaintCmd::FillRect { color, .. } if *color == of)).expect("a fill")
    }

    const GREEN: Rgba = Rgba { r: 0, g: 255, b: 0, a: 255 };

    #[test]
    fn inline_block_paints_its_background() {
        let cmds = list(
            "<html><body><div><span class='ib'>x</span></div></body></html>",
            "body{margin:0} div{margin:0} .ib{display:inline-block;width:50px;height:20px;background:#00ff00}",
        );
        assert!(fills(&cmds).iter().any(|(r, c)| *c == GREEN && r.width == 50.0), "{cmds:?}");
    }

    #[test]
    fn paint_order_inflow_then_float_then_positioned() {
        let cmds = list(
            "<html><body><div id='wrap'><div id='n'></div><div id='f'></div><div id='a'></div></div></body></html>",
            "body{margin:0} #wrap{position:relative} #n{background:#ff0000;height:20px} \
             #f{float:left;width:40px;height:20px;background:#00ff00} \
             #a{position:absolute;top:0;left:0;width:30px;height:20px;background:#0000ff}",
        );
        let (red, green, blue) = (first_fill(&cmds, RED), first_fill(&cmds, GREEN), first_fill(&cmds, BLUE));
        assert!(red < green, "in-flow {red} before float {green}");
        assert!(green < blue, "float {green} before positioned {blue}");
    }

    #[test]
    fn inflow_only_display_list_unchanged() {
        let cmds = list(
            "<html><body><div id='d'><p>hi</p></div></body></html>",
            "body{margin:0} #d{background:#ff0000;border:2px solid #0000ff}",
        );
        let glyphs = cmds.iter().position(|c| matches!(c, PaintCmd::GlyphRun { .. })).expect("glyphs");
        let (background, border) = (first_fill(&cmds, RED), first_fill(&cmds, BLUE));
        assert!(background < border && border < glyphs);
        // The background, 4 sides of the border and the text.
        assert_eq!(cmds.len(), 6, "{cmds:?}");
    }

    #[test]
    fn opacity_brackets_subtree_with_push_pop() {
        let html = "<html><body><div id='d'><p>x</p></div></body></html>";
        let css = "body{margin:0} #d{background:#ff0000;width:50px;height:50px}";
        let cmds = list(html, &format!("{css} #d{{opacity:0.5}}"));
        let is_push = |c: &PaintCmd| matches!(c, PaintCmd::PushLayer { opacity } if *opacity == 0.5);
        let push = cmds.iter().position(is_push).expect("PushLayer");
        let pop = cmds.iter().rposition(|c| *c == PaintCmd::PopLayer).expect("PopLayer");
        let glyphs = cmds.iter().position(|c| matches!(c, PaintCmd::GlyphRun { .. })).expect("glyphs");
        assert!(push < glyphs && glyphs < pop, "{cmds:?}");
        assert!(!list(html, css).iter().any(|c| matches!(c, PaintCmd::PushLayer { .. })));
    }

    // Not from there.

    #[test]
    fn the_opacity_of_the_root_is_that_of_the_canvas() {
        let canvas = PaintCmd::FillRect { rect: rect(0.0, 0.0, 800.0, 600.0), color: RED };
        let cmds = list("<body>", "html{opacity:.5} body{background:#ff0000}");
        assert_eq!(cmds, [PaintCmd::PushLayer { opacity: 0.5 }, canvas.clone(), PaintCmd::PopLayer]);
        // That of the body is not, as in Chrome.
        let cmds = list("<body>", "body{background:#ff0000;opacity:.5}");
        assert_eq!(cmds, [canvas, PaintCmd::PushLayer { opacity: 0.5 }, PaintCmd::PopLayer]);
    }

    #[test]
    fn words_take_the_opacity_of_inline_elements() {
        let cmds = list("<b><i>x</i></b>", "b{opacity:.5;color:#0000ff80} i{opacity:.5}");
        let colors: Vec<u8> = cmds
            .iter()
            .filter_map(|c| match c {
                PaintCmd::GlyphRun { color, .. } => Some(color.a),
                _ => None,
            })
            .collect();
        assert_eq!((colors, cmds.len()), (vec![32], 1));
    }

    #[test]
    fn images_whole_and_broken() {
        let html = "<img src=a width=20 height=10><img src=b width=20 height=10><img src=b width=0 height=10>\
                    <video width=20 height=10>";
        let css = "body{margin:0} img,video{display:block;padding:1px;background:#ff0000}";
        let fonts = fonts();
        let (doc, styled, tree) = page(html, css, 800.0, &fonts);
        let first = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("img")).unwrap();
        let mut images = ImageStore::new();
        let image = images.add(starfish_raster::Image::new(1, 1, vec![9; 4]).unwrap());
        images.assign(first, image);
        let cmds = build_display_list(&tree, &doc, &styled, &fonts, &images, (800.0, 600.0));
        let fill = |x, y, width, height, color| PaintCmd::FillRect { rect: rect(x, y, width, height), color };
        let gray = Rgba { r: 128, g: 128, b: 128, a: 255 };
        let expected = [
            fill(0.0, 0.0, 22.0, 12.0, RED),
            fill(0.0, 12.0, 22.0, 12.0, RED),
            fill(0.0, 24.0, 2.0, 12.0, RED),
            // Of a video there is only the box.
            fill(0.0, 36.0, 22.0, 12.0, RED),
            PaintCmd::Image { dest: rect(1.0, 1.0, 20.0, 10.0), corners: Corners::default(), image },
            fill(1.0, 13.0, 20.0, 1.0, gray),
            fill(1.0, 22.0, 20.0, 1.0, gray),
            fill(1.0, 13.0, 1.0, 10.0, gray),
            fill(20.0, 13.0, 1.0, 10.0, gray),
        ];
        assert_eq!(cmds, expected);
    }

    #[test]
    fn the_corners_of_an_image_are_inside_its_padding() {
        let fonts = fonts();
        let css = "img{border-radius:9px 9px 2px;border:3px solid;padding:2px 0 0}";
        let (doc, styled, tree) = page("<img src=a width=20 height=10>", css, 800.0, &fonts);
        let node = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("img")).unwrap();
        let mut images = ImageStore::new();
        let image = images.add(starfish_raster::Image::new(1, 1, vec![9; 4]).unwrap());
        images.assign(node, image);
        let cmds = build_display_list(&tree, &doc, &styled, &fonts, &images, (800.0, 600.0));
        let corners = cmds.iter().find_map(|c| if let PaintCmd::Image { corners, .. } = c { Some(*corners) } else { None });
        // The border box is 18 px high, so that 9 px fit twice.
        assert_eq!(corners, Some(Corners { x: [6.0, 6.0, 0.0, 6.0], y: [4.0, 4.0, 0.0, 6.0] }));
    }

    #[test]
    fn what_is_not_visible_is_not_painted_but_what_is_in_it() {
        let html = "<div id=a><u>one<b id=b>two</b></u><img src=x width=9 height=9><ul><li>three</ul></div>";
        let hidden = "#a{visibility:hidden;background:#ff0000;border:1px solid}";
        assert_eq!(list(html, hidden), []);
        // The line is that of the hidden <u>.
        let cmds = list(html, &format!("{hidden} #b{{visibility:visible}}"));
        assert!(matches!(&cmds[..], [PaintCmd::FillRect { .. }, PaintCmd::GlyphRun { text, .. }] if text == "two"), "{cmds:?}");
        // The canvas is not in the element that it takes its background from.
        let cmds = list("one", "body{visibility:hidden;background:#ff0000}");
        assert_eq!(fills(&cmds), [(rect(0.0, 0.0, 800.0, 600.0), RED)]);
        assert_eq!(cmds.len(), 1);
    }

    #[test]
    fn inline_elements_have_a_background_below_their_words() {
        let css = "body,p{margin:0} b{font-weight:400;background:#ff0000;padding:1px 2px}";
        let cmds = list("<p>a <b>b</b> <b style='visibility:hidden'>c</b></p>", css);
        let [PaintCmd::GlyphRun { .. }, PaintCmd::FillRect { rect: r, color: RED }, PaintCmd::GlyphRun { origin, .. }] = &cmds[..]
        else {
            panic!("{cmds:?}")
        };
        assert_eq!((r.y, r.height, r.x), (-1.0, 21.0, 14.890625));
        assert!((origin.0 - r.x - 2.0).abs() < 1.0 / 64.0);
        // That of the canvas is not painted twice.
        let cmds = list("<body>a", "body{display:inline;background:#ff0000}");
        assert_eq!(fills(&cmds), [(rect(0.0, 0.0, 800.0, 600.0), RED)]);
    }

    #[test]
    fn corners_with_a_radius_of_zero_are_square() {
        let corners = |x: f32, y: f32| Corners { x: [0.0, 0.0, x, 0.0], y: [5.0, 0.0, y, -1.0] };
        assert_eq!([corners(1.0, 0.0), corners(-1.0, 2.0), corners(1.0, 2.0)].map(|c| c.is_square()), [true, true, false]);
    }

    // From starfish-rs crates/paint/src/display.rs @ 1a56606.

    #[test]
    fn marker_emits_bullet_glyph() {
        // A shape and not a glyph, as in starfish-rs @ 8866dd1.
        let markers = |css: &str| {
            let cmds = list("<ul><li>a</li></ul>", &format!("body{{margin:0}} {css}"));
            assert!(matches!(&cmds[1], PaintCmd::GlyphRun { text, .. } if text == "a"), "{cmds:?}");
            assert_eq!(cmds.len(), 2);
            cmds[0].clone()
        };
        let at = rect(23.0, 23.0, 5.0, 5.0);
        let round = |r: f32| Corners { x: [r; 4], y: [r; 4] };
        assert_eq!(markers(""), PaintCmd::FillRound { rect: at, corners: round(2.5), color: BLACK });
        assert_eq!(markers("ul{list-style:square;color:#ff0000}"), PaintCmd::FillRect { rect: at, color: RED });
        let ring = PaintCmd::FillRing {
            outer: at,
            outer_corners: round(2.5),
            inner: rect(24.0, 24.0, 3.0, 3.0),
            inner_corners: round(1.5),
            color: BLACK,
        };
        assert_eq!(markers("ul{list-style:circle}"), ring);
        let PaintCmd::FillRound { rect, .. } = markers("li{font-size:32px}") else { panic!() };
        assert_eq!((rect.width, rect.height), (10.0, 10.0));
    }

    #[test]
    fn marker_is_not_decorated() {
        let html = "<html><body><ul><li>a</li></ul></body></html>";
        let css = "body{margin:0} ul{list-style:square;text-decoration:underline} li{text-decoration:underline}";
        let cmds = list(html, css);
        // The marker is a shape and not a glyph. The two lines are the same.
        assert_eq!(fills(&cmds), [(rect(23.0, 23.0, 5.0, 5.0), BLACK), (rect(40.0, 32.0, 9.8046875, 1.0), BLACK)]);
    }

    #[test]
    fn underline_emits_fillrect_below_baseline() {
        let cmds = list(
            "<html><body><p>hi</p></body></html>",
            "body{margin:0} p{margin:0;color:#000000;font-size:20px;text-decoration:underline}",
        );
        let [(line, color)] = fills(&cmds)[..] else { panic!("{cmds:?}") };
        // A tenth of the font size high.
        assert_eq!((line.x, line.y, line.height, color), (0.0, 20.0, 2.0, BLACK));
        assert!(line.width > 0.0);
    }

    #[test]
    fn combined_decoration_emits_three_rects() {
        let cmds = list(
            "<html><body><p>hi</p></body></html>",
            "body{margin:0} p{margin:0;font-size:20px;text-decoration-line:underline overline line-through}",
        );
        assert_eq!(fills(&cmds).len(), 3, "{cmds:?}");
        // The line through the text is over it.
        assert!(matches!(cmds[..], [_, _, PaintCmd::GlyphRun { .. }, _]), "{cmds:?}");
    }

    #[test]
    fn decimal_marker_emits_number_glyph() {
        let cmds = list("<html><body><ol><li>x</li></ol></body></html>", "body{margin:0}");
        assert!(cmds.iter().any(|c| matches!(c, PaintCmd::GlyphRun { text, .. } if text == "1.")), "{cmds:?}");
    }

    #[test]
    fn gradient_div_emits_gradient_rect_not_fillrect_bg() {
        let cmds = list(
            "<html><body><div id='d'></div></body></html>",
            "body{margin:0} #d{width:100px;height:50px;background:linear-gradient(to right, #ff0000, #0000ff)}",
        );
        let [PaintCmd::Gradient { rect: r, corners, gradient }] = &cmds[..] else { panic!("{cmds:?}") };
        assert_eq!((*r, corners.is_square(), gradient.stops.len()), (rect(0.0, 0.0, 100.0, 50.0), true, 2));
    }

    #[test]
    fn box_shadow_emitted_before_background() {
        let cmds = list(
            "<html><body><div id='d'></div></body></html>",
            "body{margin:0} #d{width:50px;height:50px;background:#ff0000;box-shadow:5px 5px 0 0 #000000}",
        );
        assert!(matches!(cmds[0], PaintCmd::Shadow { .. }), "{cmds:?}");
        assert_eq!((first_fill(&cmds, RED), cmds.len()), (1, 2));
    }

    #[test]
    fn rounded_bg_emits_fillrect_with_radius() {
        let cmds = list(
            "<html><body><div id='d'></div></body></html>",
            "body{margin:0} #d{width:50px;height:50px;background:#ff0000;border-radius:10px}",
        );
        let corners = Corners { x: [10.0; 4], y: [10.0; 4] };
        assert_eq!(cmds, [PaintCmd::FillRound { rect: rect(0.0, 0.0, 50.0, 50.0), corners, color: RED }]);
    }

    // Not from there.

    #[test]
    fn gradients_give_the_canvas_background() {
        let is_canvas = |c: &PaintCmd| matches!(c, PaintCmd::Gradient { rect: r, .. } if *r == rect(0.0, 0.0, 800.0, 600.0));
        let gradient = "linear-gradient(#ff0000,#0000ff)";
        let page = |css: &str| list("<body></body>", &format!("body{{margin:9px;height:30px;border-radius:5px}} {css}"));
        for of in ["html", "body"] {
            let cmds = page(&format!("{of}{{background:{gradient}}}"));
            assert!(is_canvas(&cmds[0]) && cmds.len() == 1, "{of}: {cmds:?}");
        }
        // Over the color, and the body keeps its own if the root has one.
        let cmds = page(&format!("body{{background:{gradient} #ff0000}}"));
        assert!(first_fill(&cmds, RED) == 0 && is_canvas(&cmds[1]) && cmds.len() == 2, "{cmds:?}");
        let cmds = page(&format!("html{{background:{gradient}}} body{{background:#ff0000}}"));
        assert!(is_canvas(&cmds[0]) && matches!(cmds[1], PaintCmd::FillRound { .. }), "{cmds:?}");
    }
}
