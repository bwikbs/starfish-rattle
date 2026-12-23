// Ported from starfish-rs crates/paint/src/display.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// It leaves the fill of a round box between pixels, but its border is on whole ones. Here both are, as in Chrome.
//! What an element's box paints: its shadow, background and border. And the markers of lists.

use starfish_font::FontDb;
use starfish_layout::{EdgeSizes, LayoutBox, Rect, marker_symbol};
use starfish_style::{ComputedStyle, Length, ListStyleType, Rgba};

use crate::display::{Corners, PaintCmd};
use crate::raster::{round_half_up, snapped};

/// `background`: not if it is that of the canvas.
pub(crate) fn emit_box(b: &LayoutBox, style: &ComputedStyle, background: bool, out: &mut Vec<PaintCmd>) {
    let border_box = b.dimensions.border_box();
    // Whole pixels, so that the sides of the border meet each other and what is inside.
    let outer = snapped(&border_box);
    let corners = used_corners(&style.border_radius, &border_box, &outer);
    let edges = b.dimensions.border;
    let widths = [edges.top, edges.right, edges.bottom, edges.left];
    // shortcut: a round border has one color, that of its widest side; CSS joins the sides on diagonals.
    let ring = (1..4).fold(0, |widest, i| if widths[i] > widths[widest] { i } else { widest });
    let (inner, inner_corners) = inside(&outer, &corners, &edges);

    if let Some(s) = style.box_shadow.filter(|s| s.color.a != 0) {
        let offset = (s.offset_x, s.offset_y);
        out.push(PaintCmd::Shadow { rect: outer, corners, color: s.color, blur: s.blur, spread: s.spread, offset });
    }
    if background {
        let color = style.background_color;
        if color.a != 0 && corners.is_square() {
            out.push(PaintCmd::FillRect { rect: border_box, color });
        } else if color.a != 0 {
            // Under an opaque border it would show along the outer edge.
            let is_covered = style.border_color[ring].a == 255;
            let (rect, corners) = if is_covered { (inner, inner_corners) } else { (outer, corners) };
            out.push(PaintCmd::FillRound { rect, corners, color });
        }
        // shortcut: nothing under the border, where CSS repeats the gradient; that shows only if the
        // border is translucent. Draw tiles there when images have them.
        if let Some(gradient) = style.background_image.as_deref().filter(|_| inner.width > 0.0 && inner.height > 0.0) {
            out.push(PaintCmd::Gradient { rect: inner, corners: inner_corners, gradient: gradient.clone() });
        }
    }

    if corners.is_square() {
        emit_sides(&outer, &edges, &style.border_color, out);
    } else if widths[ring] > 0.0 && style.border_color[ring].a != 0 {
        let color = style.border_color[ring];
        out.push(PaintCmd::FillRing { outer, outer_corners: corners, inner, inner_corners, color });
    }
}

/// The corners of the box `of`, scaled down until they fit into `r`, which is that box on whole pixels
/// (CSS Backgrounds 3 §5.5).
fn used_corners(radii: &[Length; 4], of: &Rect, r: &Rect) -> Corners {
    let resolve = |side: f32| {
        radii.map(|radius| match radius {
            Length::Px(v) => v,
            Length::Percent(v) => v / 100.0 * side,
            Length::Calc { percent, px } => (percent / 100.0 * side + px).max(0.0),
            Length::Auto => 0.0,
        })
    };
    let (x, y) = (resolve(of.width), resolve(of.height));
    let fit = |side: f32, a: f32, b: f32| if a + b > side { side / (a + b) } else { 1.0 };
    let across = fit(r.width, x[0], x[1]).min(fit(r.width, x[3], x[2]));
    let scale = across.min(fit(r.height, y[0], y[3])).min(fit(r.height, y[1], y[2]));
    Corners { x: x.map(|v| v * scale), y: y.map(|v| v * scale) }
}

/// The padding box of the border box `outer`, and its corners (CSS Backgrounds 3 §5.3).
fn inside(outer: &Rect, corners: &Corners, edges: &EdgeSizes) -> (Rect, Corners) {
    let rect = Rect {
        x: outer.x + edges.left,
        y: outer.y + edges.top,
        width: outer.width - edges.left - edges.right,
        height: outer.height - edges.top - edges.bottom,
    };
    let across = [edges.left, edges.right, edges.right, edges.left];
    let down = [edges.top, edges.top, edges.bottom, edges.bottom];
    let less = |radii: &[f32; 4], widths: &[f32; 4]| std::array::from_fn(|i| (radii[i] - widths[i]).max(0.0));
    (rect, Corners { x: less(&corners.x, &across), y: less(&corners.y, &down) })
}

/// The border of a square box, with `colors` from the top on. A side without a style has no width.
// shortcut: the corners belong to the top and the bottom, where CSS joins the sides on diagonals.
fn emit_sides(outer: &Rect, edges: &EdgeSizes, colors: &[Rgba; 4], out: &mut Vec<PaintCmd>) {
    let Rect { x, y, width, height } = *outer;
    let (right, bottom, side) = (x + width, y + height, height - edges.top - edges.bottom);
    let sides = [
        (edges.top, colors[0], Rect { x, y, width, height: edges.top }),
        (edges.bottom, colors[2], Rect { x, y: bottom - edges.bottom, width, height: edges.bottom }),
        (edges.left, colors[3], Rect { x, y: y + edges.top, width: edges.left, height: side }),
        (edges.right, colors[1], Rect { x: right - edges.right, y: y + edges.top, width: edges.right, height: side }),
    ];
    for (side_width, color, rect) in sides {
        if side_width > 0.0 && color.a != 0 {
            out.push(PaintCmd::FillRect { rect, color });
        }
    }
}

/// A marker that is a shape. `false` for one that is text. No inline element is around a marker, as its
/// item has a box, so there is no opacity to take from one.
pub(crate) fn emit_marker(b: &LayoutBox, style: &ComputedStyle, fonts: &FontDb, out: &mut Vec<PaintCmd>) -> bool {
    let ascent = fonts.line_metrics(style.font_weight.0, style.font_size).ascent;
    let Some((offset, size)) = marker_symbol(style.list_style_type, ascent) else { return false };
    let content = b.dimensions.content;
    let top = (3.0 * (ascent.round() - offset) / 2.0).floor();
    let (x, y) = (round_half_up(content.x), round_half_up(content.y + top));
    let rect = Rect { x, y, width: size, height: size };
    let color = style.color;
    let round = |r: f32| Corners { x: [r; 4], y: [r; 4] };
    out.push(match style.list_style_type {
        ListStyleType::Square => PaintCmd::FillRect { rect, color },
        ListStyleType::Circle => PaintCmd::FillRing {
            outer: rect,
            outer_corners: round(size / 2.0),
            inner: Rect { x: x + 1.0, y: y + 1.0, width: size - 2.0, height: size - 2.0 },
            inner_corners: round(size / 2.0 - 1.0),
            color,
        },
        _ => PaintCmd::FillRound { rect, corners: round(size / 2.0), color },
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page};
    use crate::{ImageStore, build_display_list};

    fn list(html: &str, css: &str) -> Vec<PaintCmd> {
        let fonts = fonts();
        let (doc, styled, tree) = page(html, &format!("body{{margin:0}} {css}"), 800.0, &fonts);
        build_display_list(&tree, &doc, &styled, &fonts, &ImageStore::new(), (800.0, 600.0))
    }

    /// The letter, rect and corners of each command.
    fn shapes(css: &str) -> Vec<(char, Rect, Corners)> {
        let shape = |c: &PaintCmd| match c {
            PaintCmd::FillRect { rect, .. } => ('F', *rect, Corners::default()),
            PaintCmd::FillRound { rect, corners, .. } => ('R', *rect, *corners),
            PaintCmd::FillRing { inner, inner_corners, .. } => ('O', *inner, *inner_corners),
            PaintCmd::Gradient { rect, corners, .. } => ('G', *rect, *corners),
            PaintCmd::Shadow { rect, corners, .. } => ('S', *rect, *corners),
            other => panic!("{other:?}"),
        };
        list("<div></div>", &format!("div{{{css}}}")).iter().map(shape).collect()
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }

    fn round(r: f32) -> Corners {
        Corners { x: [r; 4], y: [r; 4] }
    }

    #[test]
    fn percent_radii_are_of_both_sides_and_fit() {
        let corners = |css: &str| shapes(&format!("width:100px;height:50px;background:red;border-radius:{css}"))[0];
        let all = rect(0.0, 0.0, 100.0, 50.0);
        assert_eq!(corners("10%"), ('R', all, Corners { x: [10.0; 4], y: [5.0; 4] }));
        assert_eq!(corners("100px"), ('R', all, round(25.0)));
        assert_eq!(corners("80%"), ('R', all, Corners { x: [50.0; 4], y: [25.0; 4] }));
        // 200 on 100 px across, and 90 on 50 px down.
        let of = |v: f32| [v, 50.0, 0.0, 0.0];
        assert_eq!(corners("150px 50px 0 0"), ('R', all, Corners { x: of(150.0), y: of(150.0) }.scaled(1.0 / 3.0)));
        assert_eq!(corners("0"), ('F', all, round(0.0)));
        let calc = Length::Calc { percent: 50.0, px: -30.0 };
        let radii = [calc, Length::Px(0.0), Length::Px(0.0), Length::Px(0.0)];
        let sum = Corners { x: [20.0, 0.0, 0.0, 0.0], y: [0.0; 4] };
        assert_eq!(used_corners(&radii, &all, &all), sum);
        // A box without a size has no round corners.
        let empty = shapes("width:0;height:50px;background:red;border-radius:50%");
        assert_eq!(empty, [('F', rect(0.0, 0.0, 0.0, 50.0), round(0.0))]);
    }

    impl Corners {
        fn scaled(self, by: f32) -> Corners {
            Corners { x: self.x.map(|v| v * by), y: self.y.map(|v| v * by) }
        }
    }

    #[test]
    fn the_background_of_a_round_box_ends_at_an_opaque_border() {
        let size = "width:96px;height:46px;border-radius:10px;background:linear-gradient(red,blue) green";
        let (all, inner) = (rect(0.0, 0.0, 100.0, 50.0), rect(2.0, 2.0, 96.0, 46.0));
        let with = |border: &str| shapes(&format!("{size};border:2px {border}"));
        let ring = ('O', inner, round(8.0));
        let gradient = ('G', inner, round(8.0));
        assert_eq!(with("solid red"), [('R', inner, round(8.0)), gradient, ring]);
        assert_eq!(with("solid #ff000080"), [('R', all, round(10.0)), gradient, ring]);
        assert_eq!(with("solid transparent"), [('R', all, round(10.0)), gradient]);
        assert_eq!(shapes(size)[0], ('R', rect(0.0, 0.0, 96.0, 46.0), round(10.0)));
    }

    #[test]
    fn a_border_takes_its_widths_off_the_radii() {
        let css = "width:98px;height:24px;border:1px solid red;border-top-width:35px;border-radius:30px 5% 30px 0";
        // Of 60 px down: 5% are 3 px, and 5 px across.
        let [(_, inner, corners)] = shapes(css)[..] else { panic!() };
        assert_eq!(inner, rect(1.0, 35.0, 98.0, 24.0));
        assert_eq!(corners, Corners { x: [29.0, 4.0, 29.0, 0.0], y: [0.0, 0.0, 29.0, 0.0] });
    }

    #[test]
    fn each_side_has_its_color() {
        let (red, green, blue, black) = (0xff0000, 0x008000, 0x0000ff, 0);
        let sides = |css: &str| -> Vec<(Rect, u32)> {
            let side = |c: &PaintCmd| match c {
                PaintCmd::FillRect { rect, color: c } => {
                    (*rect, u32::from(c.r) << 16 | u32::from(c.g) << 8 | u32::from(c.b))
                }
                other => panic!("{other:?}"),
            };
            let html = "<div></div>";
            list(html, &format!("div{{width:20px;height:10px;{css}}}")).iter().map(side).collect()
        };
        assert_eq!(sides("border:solid;border-width:1px 2px 3px 4px;border-color:red green blue black"), [
            (rect(0.0, 0.0, 26.0, 1.0), red),
            (rect(0.0, 11.0, 26.0, 3.0), blue),
            (rect(0.0, 1.0, 4.0, 10.0), black),
            (rect(24.0, 1.0, 2.0, 10.0), green),
        ]);
        assert_eq!(sides("border-left:4px solid red"), [(rect(0.0, 0.0, 4.0, 10.0), red)]);
        assert_eq!(sides("border:1px solid red;border-bottom-color:transparent;border-left-style:none"), [
            (rect(0.0, 0.0, 21.0, 1.0), red),
            (rect(20.0, 1.0, 1.0, 10.0), red),
        ]);
    }

    #[test]
    fn a_round_border_has_the_color_of_its_widest_side() {
        let ring = |css: &str| {
            let css = format!("div{{width:20px;height:10px;border-radius:5px;border:1px solid;{css}}}");
            let cmds = list("<div></div>", &css);
            cmds.iter().rev().find_map(|c| match c {
                PaintCmd::FillRing { color, .. } => Some((color.r, color.g, color.b)),
                _ => None,
            })
        };
        assert_eq!(ring("border-color:red blue"), Some((255, 0, 0)));
        assert_eq!(ring("border-color:red blue;border-left-width:2px"), Some((0, 0, 255)));
        assert_eq!(ring("border-color:red;border-right:2px solid transparent"), None);
        assert_eq!(ring("border:0 solid red"), None);
        // The background goes under a border that shows it.
        let css = "background:red;border:2px solid #00f8;border-top-color:lime;border-left:3px solid blue";
        assert_eq!(shapes(&format!("width:20px;height:10px;border-radius:5px;{css}"))[0].1, rect(3.0, 2.0, 20.0, 10.0));
        let css = "background:red;border:2px solid blue;border-left:3px solid #00f8";
        assert_eq!(shapes(&format!("width:20px;height:10px;border-radius:5px;{css}"))[0].1, rect(0.0, 0.0, 25.0, 14.0));
    }

    #[test]
    fn effects_are_on_whole_pixels() {
        let css = "margin:10.52px 0 0 5.4px;width:20.3px;height:9px;border-radius:4px;box-shadow:0 0 red;background:";
        let at = |rest: &str| shapes(&format!("{css}{rest}"));
        // The box is (5.4, 10.52) to (25.7, 19.52).
        let whole = rect(5.0, 11.0, 21.0, 9.0);
        assert_eq!(at("red"), [('S', whole, round(4.0)), ('R', whole, round(4.0))]);
        // As in M1, the raster rounds what is only a rect. Layout cut it to 1/64 px.
        let cut = rect(5.390625, 10.515625, 20.296875, 9.0);
        assert_eq!(at("red;border-radius:0")[1], ('F', cut, round(0.0)));
        assert_eq!(at("linear-gradient(red,blue);border-radius:0")[1], ('G', whole, round(0.0)));
    }

    #[test]
    fn what_does_not_show_is_left_out() {
        assert_eq!(shapes("height:9px;box-shadow:0 0 9px transparent;border:3px solid transparent"), []);
        assert_eq!(shapes("height:9px;border-radius:9px;border:0 solid red"), []);
        assert_eq!(shapes("background:linear-gradient(red,blue)"), []);
    }

    #[test]
    fn markers_stand_on_the_first_line() {
        // The number is as high as the item's font, and on the baseline of the large word.
        let cmds = list("<ol><li><b>x</b></li></ol>", "ol{margin:0} b{font-size:40px}");
        let tops: Vec<(&str, f32)> = cmds
            .iter()
            .map(|c| match c {
                PaintCmd::GlyphRun { text, origin, ascent, .. } => (text.as_str(), origin.1 + ascent),
                other => panic!("{other:?}"),
            })
            .collect();
        assert!(tops[0].0 == "1." && tops[1].0 == "x" && tops[0].1 == tops[1].1, "{tops:?}");
        let disc = |css: &str| match list("<ul><li><b>x</b></li></ul>", &format!("ul{{margin:0}} {css}"))[0] {
            PaintCmd::FillRound { rect, .. } => rect.y,
            _ => panic!(),
        };
        let fonts = fonts();
        let lower = fonts.line_metrics(400, 40.0).ascent - fonts.line_metrics(400, 16.0).ascent;
        assert_eq!(disc("b{font-size:40px}"), disc("") + lower);
    }
}
