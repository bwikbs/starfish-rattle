// Ported from starfish-rs crates/paint/src/display.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// It leaves the fill of a round box between pixels, but its border is on whole ones. Here both are, as in Chrome.
//! What an element's box paints: its shadow, background and border. And the markers of lists.

use starfish_font::FontDb;
use starfish_layout::{BoxStyleRef, BoxTree, EdgeSizes, LayoutBox, Rect, TablePart, marker_symbol};
use starfish_style::{BoxShadow, ComputedStyle, Length, ListStyleType, Rgba};

use crate::clip::overlap;
use crate::display::{Corners, PaintCmd};
use crate::font_of;
use crate::raster::{round_half_up, snapped};

/// `background`: not if it is that of the canvas. `clip` is the last `PaintCmd::Clip`. `tree` is for the parts of
/// tables, which look at other boxes.
pub(crate) fn emit_box(
    tree: &BoxTree,
    b: &LayoutBox,
    style: &ComputedStyle,
    background: bool,
    clip: &PaintCmd,
    out: &mut Vec<PaintCmd>,
) {
    // An anonymous table in a line has the style of the element around it.
    if matches!(b.style, BoxStyleRef::Anonymous(_)) {
        return;
    }
    let mut border_box = b.dimensions.border_box();
    if b.part == Some(TablePart::Table) {
        // The captions are in the box, but above the border.
        let captions = b.children.iter().map(|c| tree.get(*c)).filter(|c| c.part == Some(TablePart::Caption));
        let height: f32 = captions.map(|c| c.dimensions.margin_box().height).sum();
        border_box.y += height;
        border_box.height -= height;
    }
    let joined = b.borders.as_deref();
    // Whole pixels, so that the sides of the border meet each other and what is inside.
    let outer = snapped(&border_box);
    let mut radii = style.border_radius;
    // Where an inline element goes on in another line, it is cut straight.
    for (has_end, corners) in b.ends.iter().zip([[0, 3], [1, 2]]) {
        if !has_end {
            corners.iter().for_each(|&i| radii[i] = Length::Px(0.0));
        }
    }
    let corners = used_corners(&radii, &border_box, &outer);
    let mut edges = b.dimensions.border;
    // Negative margins in an inline element can leave it narrower than its border.
    edges.left = edges.left.min(outer.width);
    edges.right = edges.right.min(outer.width);
    // Joined borders are not those of a box, but `emit_lines` has them.
    let shown = if joined.is_some() { EdgeSizes::default() } else { edges };
    let sides = Side::all(&shown, &style.border_color);
    let (inner, inner_corners) = inside(&outer, &corners, &edges);

    if let Some(s) = style.box_shadow.as_deref().filter(|s| s.color.a != 0) {
        emit_shadow(s, outer, corners, b.ends, clip, out);
    }
    if matches!(b.part, Some(TablePart::Group | TablePart::Row)) {
        emit_cells(tree, b, style, out);
        return;
    }
    if background {
        let color = style.background_color;
        let cell = cell_background(b);
        if color.a != 0 && (corners.is_square() || cell.is_some()) {
            out.push(PaintCmd::FillRect { rect: cell.unwrap_or(border_box), color });
        } else if color.a != 0 {
            // Under an opaque border it would show along the outer edge.
            let shown = sides.iter().find(|side| side.width > 0.0);
            let is_covered = sides.iter().all(|s| s.width == 0.0 || shown.is_some_and(|t| t.color == s.color))
                && shown.is_none_or(|side| side.color.a == 255);
            let (rect, corners) = if is_covered && joined.is_none() { (inner, inner_corners) } else { (outer, corners) };
            out.push(PaintCmd::FillRound { rect, corners, color });
        }
        // shortcut: nothing under the border, where CSS repeats the gradient; that shows only if the
        // border is translucent. Draw tiles there when images have them.
        // shortcut: each line of an inline element has the gradient anew, where in Chrome one goes through all of
        // them; that shows if it is not vertical. Lay the lines side by side if a page needs it.
        if let Some(gradient) = style.background_image.as_deref().filter(|_| inner.width > 0.0 && inner.height > 0.0) {
            out.push(PaintCmd::Gradient { rect: inner, corners: inner_corners, gradient: gradient.clone() });
        }
    }

    if corners.is_square() {
        emit_sides(&outer, &sides, out);
        return;
    }
    // One ring for each color, with only the sides that have it.
    // shortcut: where two of them meet, both get thinner around the corner, while CSS parts them on its diagonal;
    // upgrade with a clip.
    for (i, side) in sides.iter().enumerate() {
        let color = side.color;
        if side.is_hidden() || sides[..i].iter().any(|s| !s.is_hidden() && s.color == color) {
            continue;
        }
        let width = |of: usize| if sides[of].color == color { sides[of].width } else { 0.0 };
        let edges = EdgeSizes { top: width(0), right: width(1), bottom: width(2), left: width(3) };
        let (inner, inner_corners) = inside(&outer, &corners, &edges);
        out.push(PaintCmd::FillRing { outer, outer_corners: corners, inner, inner_corners, color });
    }
}

/// The background of a row or a group of rows is only behind its cells (CSS 2.1 §17.5.1).
// shortcut: each cell has the whole gradient, where CSS has one for all of the row; upgrade with a clip.
fn emit_cells(tree: &BoxTree, b: &LayoutBox, style: &ComputedStyle, out: &mut Vec<PaintCmd>) {
    let color = style.background_color;
    let gradient = style.background_image.as_deref();
    if color.a == 0 && gradient.is_none() {
        return;
    }
    for c in b.children.iter().map(|c| tree.get(*c)) {
        if c.part == Some(TablePart::Row) {
            emit_cells(tree, c, style, out);
            continue;
        }
        let rect = cell_background(c).unwrap_or(c.dimensions.border_box());
        if color.a != 0 {
            out.push(PaintCmd::FillRect { rect, color });
        }
        if let Some(gradient) = gradient.filter(|_| rect.width > 0.0 && rect.height > 0.0) {
            let (rect, corners) = (snapped(&rect), Corners::default());
            out.push(PaintCmd::Gradient { rect, corners, gradient: gradient.clone() });
        }
    }
}

/// Where the background of a cell is, if it is not all of it: above the lines of its table, none is on them.
fn cell_background(b: &LayoutBox) -> Option<Rect> {
    b.borders.as_ref().filter(|borders| borders.is_raised && borders.width != [0.0; 4])?;
    Some(b.dimensions.padding_box())
}

/// The joined borders of the table `b`.
pub(crate) fn emit_lines(b: &LayoutBox, out: &mut Vec<PaintCmd>) {
    let content = b.dimensions.content;
    for line in b.borders.iter().flat_map(|borders| &borders.lines) {
        let mut rect = line.rect;
        if rect.width > 0.0 && rect.height > 0.0 {
            rect.x += content.x;
            rect.y += content.y;
            out.push(PaintCmd::FillRect { rect, color: line.color });
        }
    }
}

/// `ends`: whether the box `rect` has its left and its right end, as in `LayoutBox`. The shadow is cut where it has not.
fn emit_shadow(
    s: &BoxShadow,
    mut rect: Rect,
    corners: Corners,
    ends: [bool; 2],
    clip: &PaintCmd,
    out: &mut Vec<PaintCmd>,
) {
    let offset = (s.offset_x, s.offset_y);
    let shadow = |rect| PaintCmd::Shadow { rect, corners, color: s.color, blur: s.blur, spread: s.spread, offset };
    if ends == [true; 2] {
        out.push(shadow(rect));
        return;
    }
    let PaintCmd::Clip { rect: around, round } = clip else { return };
    // Further than the shadow goes, but not so far that it would lose the pixel.
    let reach = |by: f32| (by.abs() + s.offset_x.abs() + 2.0 * s.blur).ceil().min(65_536.0);
    let mut cut = Rect { y: rect.y - reach(s.spread) - s.offset_y.abs().ceil(), ..rect };
    cut.height += 2.0 * (rect.y - cut.y);
    // The box goes on there, so that there is no corner of its shadow.
    let (wide, more) = (reach(s.spread), reach(0.0));
    if ends[0] {
        cut.x -= wide;
        cut.width += wide;
    } else {
        rect.x -= more;
        rect.width += more;
    }
    if ends[1] {
        cut.width += wide;
    } else {
        rect.width += more;
    }
    let cut = around.as_ref().map_or(cut, |r| overlap(r, &cut));
    out.push(PaintCmd::Clip { rect: Some(cut), round: round.clone() });
    out.push(shadow(rect));
    out.push(clip.clone());
}

/// The padding box of `b` on whole pixels, and its corners: what `overflow` cuts to.
pub(crate) fn padding_shape(b: &LayoutBox, style: &ComputedStyle) -> (Rect, Corners) {
    if b.borders.is_some() && b.part == Some(TablePart::Table) {
        // As Chrome has it: a table does not cut to its lines, but a round one to the borders that it asks for.
        let width = |of: f32| if style.border_radius == [Length::Px(0.0); 4] { 0.0 } else { of };
        let edges = EdgeSizes {
            top: width(style.border_top_width),
            right: width(style.border_right_width),
            bottom: width(style.border_bottom_width),
            left: width(style.border_left_width),
        };
        return inner_shape(b, style, &edges);
    }
    let (mut rect, corners) = inner_shape(b, style, &b.dimensions.border);
    if b.borders.is_some() {
        // Half a line can be half a pixel.
        rect = snapped(&b.dimensions.padding_box());
    }
    (rect, corners)
}

/// The content box, as an image has it.
pub(crate) fn content_corners(b: &LayoutBox, style: &ComputedStyle) -> Corners {
    let EdgeSizes { top, right, bottom, left } = b.dimensions.padding;
    let border = &b.dimensions.border;
    let edges = EdgeSizes {
        top: border.top + top,
        right: border.right + right,
        bottom: border.bottom + bottom,
        left: border.left + left,
    };
    inner_shape(b, style, &edges).1
}

fn inner_shape(b: &LayoutBox, style: &ComputedStyle, edges: &EdgeSizes) -> (Rect, Corners) {
    let border_box = b.dimensions.border_box();
    let outer = snapped(&border_box);
    inside(&outer, &used_corners(&style.border_radius, &border_box, &outer), edges)
}

/// One side of a border. Without a style it has no width.
struct Side {
    width: f32,
    color: Rgba,
}

impl Side {
    /// Top, right, bottom, left.
    fn all(edges: &EdgeSizes, colors: &[Rgba; 4]) -> [Side; 4] {
        let widths = [edges.top, edges.right, edges.bottom, edges.left];
        std::array::from_fn(|i| Side { width: widths[i], color: colors[i] })
    }

    fn is_hidden(&self) -> bool {
        self.width <= 0.0 || self.color.a == 0
    }

    fn fill(&self, rect: Rect, out: &mut Vec<PaintCmd>) {
        if self.color.a != 0 && rect.width > 0.0 && rect.height > 0.0 {
            out.push(PaintCmd::FillRect { rect, color: self.color });
        }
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

/// The most strips of one corner, and from how many commands on corners are not parted. A few bytes of a page
/// can have a border of any width, on any number of boxes.
// shortcut: wider corners have steps of several px, and those of pages with more commands go to the top and
// the bottom; raise them if a page needs it.
const MAX_STRIPS: f32 = 256.0;
const MAX_COMMANDS: usize = 300_000;

/// The border of a square box. A corner where two colors meet is parted along its diagonal.
fn emit_sides(outer: &Rect, sides: &[Side; 4], out: &mut Vec<PaintCmd>) {
    let Rect { x, y, width, height } = *outer;
    let (right, bottom) = (x + width, y + height);
    let [top_side, right_side, bottom_side, left_side] = sides;
    let is_full = out.len() > MAX_COMMANDS;
    let parts = |a: &Side, b: &Side| {
        a.width > 0.0 && b.width > 0.0 && a.color != b.color && a.width.max(b.width) > 1.0 && !is_full
    };
    // The corners that are whole belong to the top and the bottom.
    for (side, y) in [(top_side, y), (bottom_side, bottom - bottom_side.width)] {
        let from = if parts(side, left_side) { x + left_side.width } else { x };
        let to = if parts(side, right_side) { right - right_side.width } else { right };
        side.fill(Rect { x: from, y, width: to - from, height: side.width }, out);
    }
    let between = height - top_side.width - bottom_side.width;
    for (side, x) in [(left_side, x), (right_side, right - right_side.width)] {
        side.fill(Rect { x, y: y + top_side.width, width: side.width, height: between }, out);
    }
    for (is_top, is_left) in [(true, true), (true, false), (false, true), (false, false)] {
        let down = if is_top { top_side } else { bottom_side };
        let across = if is_left { left_side } else { right_side };
        if !parts(down, across) {
            continue;
        }
        // `u` and `v` are how far a part of the corner is from the edges of the box.
        let mut fill = |side: &Side, u: [f32; 2], v: [f32; 2]| {
            let x = if is_left { x + u[0] } else { right - u[1] };
            let y = if is_top { y + v[0] } else { bottom - v[1] };
            side.fill(Rect { x, y, width: u[1] - u[0], height: v[1] - v[0] }, out);
        };
        let (w, h) = (across.width, down.width);
        let count = w.min(h).min(MAX_STRIPS).max(1.0);
        for i in 0..count as usize {
            let strip = |of: f32| [i, i + 1].map(|i| (of * i as f32 / count).floor());
            let middle = (i as f32 + 0.5) / count;
            // Chrome has a mix of both colors on the diagonal; here each pixel has one.
            if h <= w {
                let (rows, at) = (strip(h), (w * middle).round());
                fill(across, [0.0, at], rows);
                fill(down, [at, w], rows);
            } else {
                let (columns, at) = (strip(w), (h * middle).round());
                fill(down, columns, [0.0, at]);
                fill(across, columns, [at, h]);
            }
        }
    }
}

/// A marker that is a shape. `false` for one that is text. No inline element is around a marker, as its
/// item has a box, so there is no opacity to take from one.
pub(crate) fn emit_marker(b: &LayoutBox, style: &ComputedStyle, fonts: &FontDb, out: &mut Vec<PaintCmd>) -> bool {
    let ascent = fonts.line_metrics(&font_of(style, fonts)).ascent;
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
    use crate::tests::{fonts, page, plain};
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

    /// The rects of the fills with the color `#0000ff`.
    fn blue(html: &str, css: &str) -> Vec<Rect> {
        let is_blue = |c: &PaintCmd| match c {
            PaintCmd::FillRect { rect, color } if (color.r, color.b) == (0, 255) => Some(*rect),
            _ => None,
        };
        let css = format!("table{{border-spacing:4px}} td{{padding:0}} i{{display:block;width:10px;height:9px}} {css}");
        list(html, &css).iter().filter_map(is_blue).collect()
    }

    #[test]
    fn rows_are_painted_behind_their_cells() {
        let html = "<table><tbody id=g><tr id=r><td rowspan=2><i></i><td><i></i><tr><td><i></i></table>";
        let (first, second, below) =
            (rect(4.0, 4.0, 10.0, 22.0), rect(18.0, 4.0, 10.0, 9.0), rect(18.0, 17.0, 10.0, 9.0));
        assert_eq!(blue(html, "#r{background:blue}"), [first, second]);
        assert_eq!(blue(html, "#g{background:blue}"), [first, second, below]);
        // A row has no border of its own if those of the cells do not collapse.
        assert_eq!(blue(html, "tr,tbody{border:3px solid blue}"), []);
        let gradients = list(html, "tr{background:linear-gradient(red,blue)}");
        let count = gradients.iter().filter(|c| matches!(c, PaintCmd::Gradient { .. })).count();
        assert_eq!(count, 3);
    }

    #[test]
    fn joined_borders_as_in_chrome() {
        // Rows of one letter for each px: red, green (`lime`), blue.
        let pages = [
            (
                "<table><tr><td style='border:2px solid red'><i></i><td style='border:2px solid blue'><i></i><tr><td><i></i><td style='border:2px solid lime'><i></i></table>",
                "rrrrrrrrbbbbbb rrrrrrrrbbbbbb rr....rr....bb rr....rr....bb rrrrrrrrbbbbbb rrrrrrrrbbbbbb ......gg....gg ......gg....gg ......gggggggg ......gggggggg",
            ),
            (
                "<table style='border:2px solid blue'><tr style='border:2px solid lime'><td><i></i><td style='border:2px solid red'><i></i></table>",
                "ggggggrrrrrrrr ggggggrrrrrrrr gg....rr....rr gg....rr....rr ggggggrrrrrrrr ggggggrrrrrrrr",
            ),
            (
                "<table><tr><td style='border:4px solid red'><i></i><td style='border:2px solid lime'><i></i><tr><td style='border:2px solid blue'><i></i><td><i></i></table>",
                "rrrrrrrrrrrr...... rrrrrrrrrrrrgggggg rrrrrrrrrrrrgggggg rrrrrrrrrrrr....gg rrrr....rrrr....gg rrrr....rrrr....gg rrrrrrrrrrrr....gg rrrrrrrrrrrrgggggg rrrrrrrrrrrrgggggg rrrrrrrrrrrr...... .bb......bb....... .bb......bb....... .bbbbbbbbbb....... .bbbbbbbbbb.......",
            ),
            (
                "<table style='background:lime'><tr><td colspan=2 style='border:2px solid red'><i></i><tr><td style='border:2px solid blue'><i></i><td><i></i></table>",
                "rrrrrrrrrrrrr rrrrrrrrrrrrr rrgggggggggrr rrgggggggggrr rrrrrrrrrrrrr rrrrrrrrrrrrr bbggggbbggggg bbggggbbggggg bbbbbbbbggggg bbbbbbbbggggg",
            ),
            (
                "<table><tr style='border:4px solid lime'><td style='border-right:2px solid red'><i></i><td><i></i><tr><td><i></i></table>",
                "gggggggggggggggggg gggggggggggggggggg gggggggggggggggggg gggggggggggggggggg gggg....rr....gggg gggg....rr....gggg gggggggggggggggggg gggggggggggggggggg gggggggggggggggggg gggggggggggggggggg",
            ),
            (
                "<table><tr style='border:2px solid lime'><td rowspan=2 colspan=2><i></i><td><i></i><tr style='border:2px solid blue'><td><i></i></table>",
                "gggggggggggg gggggggggggg gg........gg gg........gg gg....gggggg bb....gggggg bb........bb bb........bb bbbbbbbbbbbb bbbbbbbbbbbb",
            ),
            (
                "<table><col style='border-right:4px solid lime'><tr><td><i></i><td style='border-bottom:2px solid red'><i></i><tr><td><i></i><td><i></i></table>",
                "....gggg.... ....gggg.... ....ggggrrrr ....ggggrrrr ....gggg.... ....gggg....",
            ),
            (
                "<table><col style='border:2px solid red'><col style='border:2px solid lime'><tr><td><i></i><td><i></i></table>",
                "rrrrrrgggggggg rrrrrrgggggggg rr....rr....gg rr....rr....gg rrrrrrgggggggg rrrrrrgggggggg",
            ),
            (
                "<table><tr><td style='border:2px solid red;border-top-color:blue'><i></i></table>",
                "bbbbbbrr bbbbbbrr rr....rr rr....rr rrrrrrrr rrrrrrrr",
            ),
            (
                "<table><tr><td style='border-right:4px solid lime'><i></i><td><i></i><tr><td style='border:2px solid red'><i></i></table>",
                ".....gggg .....gggg rrrrrgggg rrrrrgggg rr....rr. rr....rr. rrrrrrrr. rrrrrrrr.",
            ),
            (
                "<table border=1 style='color:blue'><tr><td><i></i><td><i></i></table>",
                "bbbbbbbbbbb b....b....b b....b....b bbbbbbbbbbb",
            ),
            (
                "<table border=1 style='border:2px solid lime'><tr><td><i></i><td><i></i></table>",
                "ggggggggggggg ggggggggggggg gg....g....gg gg....g....gg ggggggggggggg ggggggggggggg",
            ),
        ];
        for (html, want) in pages {
            let css = "table{border-collapse:collapse} td{padding:0} i{display:block;width:4px;height:2px}";
            let mut got: Vec<Vec<char>> = want.split(' ').map(|row| vec!['.'; row.len()]).collect();
            for command in list(html, css) {
                let PaintCmd::FillRect { rect: r, color } = command else { panic!("{command:?}") };
                let letter = if color.r > 0 { 'r' } else if color.g > 0 { 'g' } else { 'b' };
                for (y, row) in got.iter_mut().enumerate() {
                    for (x, at) in row.iter_mut().enumerate() {
                        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                        if x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height {
                            *at = letter;
                        }
                    }
                }
            }
            let got: Vec<String> = got.iter().map(|row| row.iter().collect()).collect();
            assert_eq!(got.join("\n"), want.replace(' ', "\n"), "{html}");
        }
    }

    #[test]
    fn the_background_of_a_cell_above_the_lines_is_not_on_them() {
        let css = "table{border-collapse:collapse} td{border:2px solid red}";
        let cells = |cell: &str, row: &str| {
            let html = format!("<table><tr style='{row}'><td style='{cell}'><i></i></table>");
            blue(&html, css)
        };
        let (all, inside) = (rect(1.0, 1.0, 12.0, 11.0), rect(2.0, 2.0, 10.0, 9.0));
        assert_eq!(cells("background:blue", ""), [all]);
        assert_eq!(cells("", "background:blue"), [all]);
        for raised in ["position:relative", "opacity:.5", "overflow:hidden"] {
            assert_eq!(cells(&format!("background:blue;{raised}"), ""), [inside], "{raised}");
            assert_eq!(cells(raised, "background:blue"), [inside], "{raised}");
        }
        assert_eq!(cells("background:blue", "position:relative"), [inside]);
        let in_group = "<table><tbody style='opacity:.5'><tr><td style='background:blue'><i></i></table>";
        assert_eq!(blue(in_group, css), [inside]);
        // A radius is not taken from what is inside of the lines, and does nothing above them.
        assert_eq!(cells("background:blue;border-radius:3px;position:relative", ""), [inside]);
        let round = |c: &PaintCmd| matches!(c, PaintCmd::FillRound { rect, corners, .. } if (*rect, *corners) == (all, round(3.0)));
        let css = format!("td{{padding:0}} i{{display:block;width:10px;height:9px}} {css}");
        let html = "<table><tr><td style='background:blue;border-radius:3px'><i></i></table>";
        assert!(list(html, &css).iter().any(round));
        let html = "<table><tr><td style='background:blue;border:0;border-radius:3px;position:relative'><i></i></table>";
        assert!(list(html, &css).iter().any(|c| matches!(c, PaintCmd::FillRound { .. })));
    }

    #[test]
    fn what_a_table_with_joined_borders_cuts() {
        // Not its lines, and nothing on them; but a round one cuts all within the border in its own style.
        let clips = |css: &str| -> Vec<(Option<Rect>, usize)> {
            let css = format!("table{{border-collapse:collapse;overflow:hidden;{css}}} td{{padding:0;border:4px solid blue}} i{{display:block;width:10px;height:9px;background:red}}");
            let clip = |c: &PaintCmd| match c {
                PaintCmd::Clip { rect, round } => Some((*rect, round.len())),
                PaintCmd::FillRect { color, .. } if color.b > 0 => Some((None, 9)),
                _ => None,
            };
            let mut out: Vec<_> = list("<table><tr><td><i></i></table>", &css).iter().filter_map(clip).collect();
            out.dedup();
            out
        };
        let all = rect(0.0, 0.0, 18.0, 17.0);
        assert_eq!(clips(""), [(Some(all), 0), (None, 0), (None, 9)]);
        assert_eq!(clips("border:2px solid red"), clips(""));
        // A cell cuts at its lines, of which it has half a px.
        let css = "table{border-collapse:collapse} td{padding:0;border:1px solid blue;overflow:hidden} i{display:block;width:10px;height:9px;background:red}";
        let of_cell = Some(rect(1.0, 1.0, 10.0, 9.0));
        let cuts = |c: &PaintCmd| matches!(c, PaintCmd::Clip { rect, .. } if *rect == of_cell);
        assert!(list("<table><tr><td><i></i></table>", css).iter().any(cuts));
        assert_eq!(clips("border-radius:5px"), [(Some(all), 1), (None, 9)]);
        assert_eq!(clips("border-radius:5px;border:2px solid red"), [(Some(rect(2.0, 2.0, 14.0, 13.0)), 1), (None, 9)]);
    }

    #[test]
    fn captions_are_above_the_border_of_the_table() {
        let html = "<table><caption><i></i></caption><caption><i></i></caption><tr><td><i></i></table>";
        let css = "table{background:blue} caption{margin:1px 0 2px}";
        assert_eq!(blue(html, css), [rect(0.0, 24.0, 18.0, 17.0)]);
    }

    #[test]
    fn anonymous_parts_paint_nothing() {
        // Neither that in a line nor those in a block repeat the background around them.
        let cell = "<u style='display:table-cell'><i></i></u>";
        let css = "p{margin:0;background:blue}";
        assert_eq!(blue(&format!("<p>{cell}</p>"), css).len(), 1);
        assert_eq!(blue(&format!("<p><b>a{cell}</b></p>"), css).len(), 1);
        let inline = blue(&format!("<p><b style='background:blue'>{cell}</b></p>"), "");
        assert!(inline.iter().all(|r| r.height != 9.0), "{inline:?}");
    }

    #[test]
    fn each_side_has_its_color() {
        let (red, green, blue) = (0xff0000, 0x008000, 0x0000ff);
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
        // A corner of 1 px, or of one color, is whole.
        assert_eq!(sides("border:solid;border-width:1px 1px 3px 4px;border-color:red green blue blue"), [
            (rect(4.0, 0.0, 21.0, 1.0), red),
            (rect(0.0, 11.0, 24.0, 3.0), blue),
            (rect(0.0, 1.0, 4.0, 10.0), blue),
            (rect(24.0, 1.0, 1.0, 10.0), green),
            // Top left, where the left side is wider, and bottom right.
            (rect(0.0, 0.0, 2.0, 1.0), blue),
            (rect(2.0, 0.0, 2.0, 1.0), red),
            (rect(24.0, 12.0, 1.0, 2.0), blue),
            (rect(24.0, 11.0, 1.0, 1.0), green),
        ]);
        assert_eq!(sides("border-left:4px solid red"), [(rect(0.0, 0.0, 4.0, 10.0), red)]);
        assert_eq!(sides("border:1px solid red;border-bottom-color:transparent;border-left-style:none"), [
            (rect(0.0, 0.0, 21.0, 1.0), red),
            (rect(20.0, 1.0, 1.0, 10.0), red),
        ]);
        // The arrow of a menu: a row for each px, each 2 px narrower.
        let arrow = sides("width:0;height:0;border:3px solid transparent;border-top-color:blue");
        let mut rows = [0.0; 3];
        for (r, color) in &arrow {
            assert_eq!((r.height, *color), (1.0, blue));
            rows[r.y as usize] += r.width;
        }
        assert_eq!(rows, [4.0, 2.0, 0.0]);
    }

    #[test]
    fn corners_of_any_size_are_parted_into_few_strips() {
        let area = |css: &str| {
            let cmds = list("<div></div>", &format!("div{{width:0;height:0;border:solid red;border-top-color:blue;{css}}}"));
            let (mut red, mut blue) = (0.0, 0.0);
            for c in &cmds {
                match c {
                    PaintCmd::FillRect { rect: r, color } if color.r == 255 => red += r.width as f64 * r.height as f64,
                    PaintCmd::FillRect { rect: r, .. } => blue += r.width as f64 * r.height as f64,
                    other => panic!("{other:?}"),
                }
            }
            (cmds.len(), red, blue)
        };
        let (count, red, blue) = area("border-width:10000px");
        assert!(count <= 4 + 4 * 256, "{count}");
        assert_eq!(red + blue, 4e8);
        assert!((blue / 1e8 - 1.0).abs() < 0.01, "{blue}");
        let (_, red, blue) = area("border-width:9px 5px 7px 2px");
        // Half of 9 x 7 px.
        assert_eq!((red + blue, blue), (7.0 * 16.0, 32.0));
        let (count, ..) = area("border-width:1e30px");
        assert!(count <= 4 + 4 * 256, "{count}");
    }

    #[test]
    fn a_page_of_many_corners_stops_parting_them() {
        let css = "i{display:block;border:20px solid red;border-top-color:blue}";
        let count = list(&"<i></i>".repeat(20_000), css).len();
        assert!(count < 20_000 * 4 + MAX_COMMANDS, "{count}");
        assert!(count > MAX_COMMANDS, "{count}");
    }

    #[test]
    fn a_round_border_has_a_ring_for_each_color() {
        let rings = |css: &str| -> Vec<((u8, u8, u8), Rect)> {
            let css = format!("div{{width:20px;height:10px;border-radius:5px;border:1px solid;{css}}}");
            let ring = |c: &PaintCmd| match c {
                PaintCmd::FillRing { color, inner, .. } => ((color.r, color.g, color.b), *inner),
                other => panic!("{other:?}"),
            };
            list("<div></div>", &css).iter().map(ring).collect()
        };
        assert_eq!(rings("border-color:red"), [((255, 0, 0), rect(1.0, 1.0, 20.0, 10.0))]);
        assert_eq!(rings("border-color:red blue;border-left-width:3px"), [
            ((255, 0, 0), rect(0.0, 1.0, 24.0, 10.0)),
            ((0, 0, 255), rect(3.0, 0.0, 20.0, 12.0)),
        ]);
        // What does not show takes no part.
        let css = "border-color:transparent transparent red;border-left-style:none";
        assert_eq!(rings(css), [((255, 0, 0), rect(0.0, 0.0, 21.0, 11.0))]);
        assert_eq!(rings("border:0 solid red"), []);
        // The background goes under a border that shows it.
        let background = |css: &str| {
            shapes(&format!("width:20px;height:10px;border-radius:5px;background:red;border:2px solid blue;{css}"))[0].1
        };
        let all = rect(0.0, 0.0, 24.0, 14.0);
        assert_eq!(background(""), rect(2.0, 2.0, 20.0, 10.0));
        assert_eq!(background("border-top:none"), rect(2.0, 0.0, 20.0, 10.0));
        assert_eq!(background("border-color:#00f8"), all);
        assert_eq!(background("border-top-color:lime"), all);
    }

    /// Of `<b>a<br>a</b>`, the first with its left end only, and the second with its right end.
    fn parts(css: &str) -> Vec<PaintCmd> {
        let css = format!("p{{margin:0}} b{{font-weight:400;color:transparent;{css}}}");
        let cmds = list("<p style=line-height:40px><b>a<br>a</b></p>", &css);
        cmds.into_iter().filter(|c| !matches!(c, PaintCmd::GlyphRun { .. })).collect()
    }

    // The letter is 9.8 px wide.
    #[test]
    fn an_inline_element_is_round_only_at_its_ends() {
        let [PaintCmd::FillRound { rect: a, corners: left, .. }, PaintCmd::FillRound { rect: b, corners: right, .. }] =
            parts("background:red;border-radius:4px;padding:0 3px")[..]
        else {
            panic!()
        };
        assert_eq!([a, b], [rect(0.0, 10.0, 13.0, 19.0), rect(0.0, 50.0, 13.0, 19.0)]);
        let of = |r: [f32; 4]| Corners { x: r, y: r };
        assert_eq!([left, right], [of([4.0, 0.0, 0.0, 4.0]), of([0.0, 4.0, 4.0, 0.0])]);
        // The other end takes no room from them.
        let cmds = parts("background:red;border-radius:9px 9px 0 0");
        let PaintCmd::FillRound { corners, .. } = cmds[0] else { panic!() };
        assert_eq!(corners, of([9.0, 0.0, 0.0, 0.0]));
        // Nor has it a border.
        let cmds = parts("border:2px solid red");
        let sides: Vec<Rect> = cmds.iter().map(|c| if let PaintCmd::FillRect { rect, .. } = c { *rect } else { panic!() }).collect();
        assert_eq!(sides[..3], [rect(0.0, 8.0, 12.0, 2.0), rect(0.0, 29.0, 12.0, 2.0), rect(0.0, 10.0, 2.0, 19.0)]);
        assert_eq!(sides[3..], [rect(0.0, 48.0, 12.0, 2.0), rect(0.0, 69.0, 12.0, 2.0), rect(10.0, 50.0, 2.0, 19.0)]);
    }

    #[test]
    fn the_border_of_an_inline_element_is_not_wider_than_it() {
        let widths = |margin: &str| -> Vec<f32> {
            let html = format!("<b><i style='margin-right:{margin}'></i></b>");
            let cmds = list(&html, "b{border:solid red;border-width:0 5px 0 1px}");
            cmds.iter().map(|c| if let PaintCmd::FillRect { rect, .. } = c { rect.width } else { panic!() }).collect()
        };
        assert_eq!([widths("0"), widths("-4px")], [[1.0, 5.0], [1.0, 2.0]]);
        assert!(widths("-9px").iter().all(|w| *w == 0.0));
    }

    #[test]
    fn a_shadow_is_cut_where_an_inline_element_goes_on() {
        let cmds = parts("box-shadow:3px 2px 4px 1px red;border-radius:4px");
        let [
            PaintCmd::Clip { rect: Some(first), .. },
            PaintCmd::Shadow { rect: a, corners, .. },
            PaintCmd::Clip { rect: None, .. },
            PaintCmd::Clip { rect: Some(last), .. },
            PaintCmd::Shadow { rect: b, .. },
            PaintCmd::Clip { rect: None, .. },
        ] = &cmds[..]
        else {
            panic!("{cmds:?}")
        };
        // 12 px at the end that is there: 3 + 1 and twice the blur. The box itself goes on by 11 px.
        assert_eq!([*first, *last], [rect(-12.0, -4.0, 22.0, 47.0), rect(0.0, 36.0, 22.0, 47.0)]);
        assert_eq!([*a, *b], [rect(0.0, 10.0, 21.0, 19.0), rect(-11.0, 50.0, 21.0, 19.0)]);
        assert_eq!(corners.x, [4.0, 0.0, 0.0, 4.0]);
        // In what cuts it anyway, which goes on after it.
        let html = "<div style='width:9px;height:60px;overflow:hidden'><b>a<br>a</b></div>";
        let cmds = list(html, "b{box-shadow:0 0 red}");
        let clips: Vec<Option<Rect>> =
            cmds.iter().filter_map(|c| if let PaintCmd::Clip { rect, .. } = c { Some(*rect) } else { None }).collect();
        let all = Some(rect(0.0, 0.0, 9.0, 60.0));
        assert_eq!(clips, [all, Some(rect(0.0, 0.0, 9.0, 19.0)), all, Some(rect(0.0, 19.0, 9.0, 19.0)), all]);
        // One that is whole is not cut.
        assert!(matches!(list("<b>a</b>", "b{box-shadow:0 0 red}")[..], [PaintCmd::Shadow { .. }, _]));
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
        let lower = fonts.line_metrics(&plain(40.0)).ascent - fonts.line_metrics(&plain(16.0)).ascent;
        assert_eq!(disc("b{font-size:40px}"), disc("") + lower);
    }
}
