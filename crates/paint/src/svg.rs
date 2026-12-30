// Ported from starfish-rs crates/paint/src/svg_viewport.rs and display.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// Properties are those of the cascade, not read from the attributes, and every shape is a path.
//! Draws the shapes of an inline `<svg>`.

use starfish_dom::{Document, NodeId};
use starfish_layout::{LayoutBox, Rect, ViewBox, view_box};
use starfish_style::{
    ComputedStyle, Display, Length, Matrix, Overflow, Rgba, StyledTree, SvgPaint, SvgStyle, multiply, svg_coordinate,
};

use crate::display::{PaintCmd, faded};
use crate::raster::round_half_up;
use crate::svg_path::{QUARTER, Seg, flatten, parse_path, parse_points};

/// The most lines that all the shapes of a page have, which take 16 MB in the display list.
pub(crate) const MAX_LINES: usize = 1 << 20;

/// The most bytes that are read to draw a page: its attributes, and this much for each element.
const MAX_BYTES: usize = 16 * 1024 * 1024;
const ELEMENT_BYTES: usize = 64;

/// What may still be drawn on this page. When one of them is used up, there is nothing left for what follows either.
pub(crate) struct Budget {
    bytes: usize,
    lines: usize,
}

impl Budget {
    pub(crate) fn new() -> Budget {
        Budget { bytes: MAX_BYTES, lines: MAX_LINES }
    }

    fn take_bytes(&mut self, count: usize) -> bool {
        take(&mut self.bytes, count)
    }

    pub(crate) fn take_lines(&mut self, count: usize) -> bool {
        take(&mut self.lines, count)
    }
}

fn take(left: &mut usize, count: usize) -> bool {
    let rest = left.checked_sub(count);
    *left = rest.unwrap_or(0);
    rest.is_some()
}

/// What an element has from those around it.
#[derive(Clone, Copy)]
struct Around {
    fill: SvgPaint,
    fill_opacity: f32,
    even_odd: bool,
    /// From its units to px of the page. In `f64`, so that a corner on a whole pixel stays there.
    matrix: [f64; 6],
}

impl Around {
    fn inherit(self, own: Option<&SvgStyle>) -> Around {
        let Some(own) = own else { return self };
        Around {
            fill: own.fill.unwrap_or(self.fill),
            fill_opacity: own.fill_opacity.unwrap_or(self.fill_opacity),
            even_odd: own.even_odd.unwrap_or(self.even_odd),
            ..self
        }
    }

    fn within(self, transform: Option<Matrix>) -> Around {
        let Some(m) = transform else { return self };
        Around { matrix: multiply(self.matrix, m.map(f64::from)), ..self }
    }
}

/// What is the same for all of an `<svg>`.
struct Picture<'a> {
    doc: &'a Document,
    styled: &'a StyledTree,
    clip: Rect,
    /// What percentages are of.
    size: (f32, f32),
    rem: f32,
}

/// Draws what is in the `<svg>` whose box is `b`.
pub(crate) fn emit_svg(b: &LayoutBox, doc: &Document, styled: &StyledTree, left: &mut Budget, out: &mut Vec<PaintCmd>) {
    let svg = b.style.node();
    let Some(style) = styled.get(svg) else { return };
    let (content, border) = (b.dimensions.content, b.dimensions.border_box());
    let view = doc.get_attribute(svg, "viewbox").and_then(view_box);
    if view.is_some_and(|v| v.width == 0.0 || v.height == 0.0) {
        return;
    }
    // As in Chrome: the border box moves to whole pixels, and the picture with it. Its size keeps its fraction.
    let at = |content: f32, border: f32| round_half_up(border) as f64 + (content as f64 - border as f64);
    let at = (at(content.x, border.x), at(content.y, border.y));
    let mut around: Vec<&SvgStyle> = Vec::new();
    let mut root = svg;
    let mut next = Some(svg);
    while let Some(node) = next.filter(|n| styled.get(*n).is_some()) {
        // Each `<svg>` climbs, so many that are deep count, too. A step takes some 10 ns.
        if !left.take_bytes(1) {
            return;
        }
        around.extend(styled.get(node).and_then(|s| s.svg.as_deref()));
        root = node;
        next = doc.parent(node);
    }
    let initial = Around {
        fill: SvgPaint::Color(Rgba { r: 0, g: 0, b: 0, a: 255 }),
        fill_opacity: 1.0,
        even_odd: false,
        matrix: fit(at, (content.width, content.height), view, doc.get_attribute(svg, "preserveaspectratio").unwrap_or("")),
    };
    let around = around.iter().rev().fold(initial, |all, own| all.inherit(Some(own)));
    // shortcut: with `border-radius` Chrome cuts the corners, too; add a `Clip` when a page needs it.
    let clip = if style.overflow == Overflow::Visible {
        Rect { x: -1e9, y: -1e9, width: 2e9, height: 2e9 }
    } else {
        let edge = |start: f32, size: f32| (round_half_up(start), round_half_up(start + size) - round_half_up(start));
        let ((x, width), (y, height)) = (edge(content.x, content.width), edge(content.y, content.height));
        Rect { x, y, width, height }
    };
    let size = view.map_or((content.width, content.height), |v| (v.width, v.height));
    let rem = styled.get(root).map_or(16.0, |s| s.font_size);
    Picture { doc, styled, clip, size, rem }.children(svg, around, left, out);
}

/// The matrix from a `viewBox` to a box of this `size` at `at`, as `preserveAspectRatio` says.
fn fit(at: (f64, f64), size: (f32, f32), view: Option<ViewBox>, ratio: &str) -> [f64; 6] {
    let Some(view) = view else { return [1.0, 0.0, 0.0, 1.0, at.0, at.1] };
    let ViewBox { x, y, width, height } = view;
    let (x, y, width, height) = (x as f64, y as f64, width as f64, height as f64);
    let (room_x, room_y) = (size.0 as f64, size.1 as f64);
    let (align, slices) = align_of(ratio).unwrap_or((Some((0.5, 0.5)), false));
    let (sx, sy) = (room_x / width, room_y / height);
    let Some((part_x, part_y)) = align else { return [sx, 0.0, 0.0, sy, at.0 - x * sx, at.1 - y * sy] };
    let scale = if slices { sx.max(sy) } else { sx.min(sy) };
    let place = |at: f64, room: f64, size: f64, start: f64, part: f64| at + (room - size * scale) * part - start * scale;
    [scale, 0.0, 0.0, scale, place(at.0, room_x, width, x, part_x), place(at.1, room_y, height, y, part_y)]
}

/// The part of the room that is left over which goes before the picture, across and down, `None` for `none`, and whether
/// it is `slice`. `None` if it is invalid.
fn align_of(value: &str) -> Option<(Option<(f64, f64)>, bool)> {
    let value = value.trim_matches(|c: char| c.is_ascii_whitespace());
    let words = [("Min", 0.0), ("Mid", 0.5), ("Max", 1.0)];
    let part = |s: &str| words.iter().find(|(word, _)| s.starts_with(word)).map(|(_, part)| *part);
    let (align, rest) = match value.strip_prefix("none") {
        Some(rest) => (None, rest),
        None => {
            let (across, rest) = value.strip_prefix('x')?.split_at_checked(3)?;
            let (down, rest) = rest.strip_prefix('Y')?.split_at_checked(3)?;
            (Some((part(across)?, part(down)?)), rest)
        }
    };
    match rest.trim_start_matches(|c: char| c.is_ascii_whitespace()) {
        "" | "meet" => Some((align, false)),
        "slice" => Some((align, true)),
        _ => None,
    }
}

impl Picture<'_> {
    /// Calls itself for each level, of which the parser of HTML makes 512 at most.
    fn children(&self, of: NodeId, around: Around, left: &mut Budget, out: &mut Vec<PaintCmd>) {
        let mut next = self.doc.first_child(of);
        while let Some(node) = next {
            next = self.doc.next_sibling(node);
            let Some(style) = self.styled.get(node).filter(|s| s.display != Display::None) else { continue };
            if !left.take_bytes(ELEMENT_BYTES) {
                return;
            }
            let svg = style.svg.as_deref();
            let around = around.inherit(svg).within(svg.and_then(|s| s.transform));
            match self.doc.tag_name(node) {
                Some("g" | "a") if style.opacity >= 1.0 => self.children(node, around, left, out),
                Some("g" | "a") if style.opacity > 0.0 => {
                    let start = out.len();
                    out.push(PaintCmd::PushLayer { opacity: style.opacity });
                    self.children(node, around, left, out);
                    if out.len() == start + 1 {
                        out.pop();
                    } else {
                        out.push(PaintCmd::PopLayer);
                    }
                }
                Some(tag) if style.visible => {
                    if let Some(path) = self.shape(node, tag, style, left) {
                        self.fill(&path, style, around, left, out);
                    }
                }
                _ => {}
            }
        }
    }

    fn fill(&self, path: &[Seg], style: &ComputedStyle, around: Around, left: &mut Budget, out: &mut Vec<PaintCmd>) {
        let color = match around.fill {
            SvgPaint::None => return,
            SvgPaint::CurrentColor => style.color,
            SvgPaint::Color(color) => color,
        };
        // A shape with one color needs no layer for its `opacity`.
        let color = faded(color, around.fill_opacity * style.opacity);
        if color.a == 0 {
            return;
        }
        let [a, b, c, d, e, f] = around.matrix;
        // The most that the matrix makes of a unit in any direction.
        let (sum, det) = (a * a + b * b + c * c + d * d, a * d - b * c);
        let scale = ((sum + (sum * sum - 4.0 * det * det).max(0.0).sqrt()) / 2.0).sqrt();
        let place = |(x, y): (f32, f32)| {
            let (x, y) = (x as f64, y as f64);
            ((a * x + c * y + e) as f32, (b * x + d * y + f) as f32)
        };
        let mut lines = Vec::new();
        for (points, _) in flatten(path, scale as f32, left) {
            let Some(mut from) = points.last().map(|p| place(*p)) else { continue };
            for point in points {
                let to = place(point);
                // One along a row covers nothing. NaN is not equal to itself.
                if from.1 != to.1 {
                    lines.push([from.0, from.1, to.0, to.1]);
                }
                from = to;
            }
        }
        // In the numbers of the page these are too large, or not even that.
        if !lines.is_empty() && lines.iter().flatten().all(|v| v.is_finite()) {
            out.push(PaintCmd::FillPath { lines, even_odd: around.even_odd, color, clip: self.clip });
        }
    }

    /// The outline of an element, `None` if it has none.
    fn shape(&self, node: NodeId, tag: &str, style: &ComputedStyle, left: &mut Budget) -> Option<Vec<Seg>> {
        let mut read = |name: &str| {
            let value = self.doc.get_attribute(node, name)?;
            left.take_bytes(value.len()).then_some(value)
        };
        let (w, h) = (self.size.0 as f64, self.size.1 as f64);
        let of_both = ((w * w + h * h) / 2.0).sqrt();
        let px = |value: &str, whole: f64| match svg_coordinate(value, style.font_size, self.rem) {
            Some(Length::Px(px)) => px,
            Some(Length::Percent(percent)) => (percent as f64 / 100.0 * whole) as f32,
            Some(Length::Calc { percent, px }) => (percent as f64 / 100.0 * whole) as f32 + px,
            _ => 0.0,
        };
        match tag {
            "path" => Some(parse_path(read("d")?)),
            "polyline" | "polygon" => {
                let points = parse_points(read("points")?);
                let segs = points.iter().enumerate().map(|(i, p)| if i == 0 { Seg::Move(*p) } else { Seg::Line(*p) });
                // One with more is not drawn at all.
                let mut path: Vec<Seg> = segs.take(MAX_LINES + 1).collect();
                if tag == "polygon" {
                    path.push(Seg::Close);
                }
                Some(path)
            }
            "rect" => {
                let mut of = |name: &str, whole: f64| read(name).map(|v| px(v, whole));
                let (x, y) = (of("x", w).unwrap_or(0.0), of("y", h).unwrap_or(0.0));
                let size = (of("width", w)?, of("height", h)?);
                let (rx, ry) = radii(of("rx", w), of("ry", h));
                (size.0 > 0.0 && size.1 > 0.0).then(|| round_rect((x, y), size, (rx, ry)))
            }
            "circle" | "ellipse" => {
                let mut of = |name: &str, whole: f64| read(name).map(|v| px(v, whole));
                let (x, y) = (of("cx", w).unwrap_or(0.0), of("cy", h).unwrap_or(0.0));
                let (rx, ry) = if tag == "circle" {
                    let r = of("r", of_both)?;
                    (r, r)
                } else {
                    radii(of("rx", w), of("ry", h))
                };
                let size = (2.0 * rx, 2.0 * ry);
                (rx > 0.0 && ry > 0.0).then(|| round_rect((x - rx, y - ry), size, (rx, ry)))
            }
            _ => None,
        }
    }
}

/// One that is not there, or is negative, is as the other one.
fn radii(rx: Option<f32>, ry: Option<f32>) -> (f32, f32) {
    let (rx, ry) = (rx.filter(|r| *r >= 0.0), ry.filter(|r| *r >= 0.0));
    (rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0))
}

fn round_rect((x, y): (f32, f32), (width, height): (f32, f32), (rx, ry): (f32, f32)) -> Vec<Seg> {
    let (rx, ry) = (rx.min(width / 2.0), ry.min(height / 2.0));
    let (right, bottom) = (x + width, y + height);
    if rx <= 0.0 || ry <= 0.0 {
        return vec![Seg::Move((x, y)), Seg::Line((right, y)), Seg::Line((right, bottom)), Seg::Line((x, bottom)), Seg::Close];
    }
    // From a control to the corner.
    let (kx, ky) = (rx * (1.0 - QUARTER), ry * (1.0 - QUARTER));
    vec![
        Seg::Move((x + rx, y)),
        Seg::Line((right - rx, y)),
        Seg::Cubic((right - kx, y), (right, y + ky), (right, y + ry)),
        Seg::Line((right, bottom - ry)),
        Seg::Cubic((right, bottom - ky), (right - kx, bottom), (right - rx, bottom)),
        Seg::Line((x + rx, bottom)),
        Seg::Cubic((x + kx, bottom), (x, bottom - ky), (x, bottom - ry)),
        Seg::Line((x, y + ry)),
        Seg::Cubic((x, y + ky), (x + kx, y), (x + rx, y)),
        Seg::Close,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page};
    use crate::{ImageStore, Pixmap, build_display_list, rasterize};

    fn list(html: &str, css: &str) -> Vec<PaintCmd> {
        let fonts = fonts();
        let css = format!("body {{ margin: 0 }} svg {{ display: block }} {css}");
        let (doc, styled, tree) = page(html, &css, 800.0, &fonts);
        build_display_list(&tree, &doc, &styled, &fonts, &ImageStore::new(), (800.0, 600.0))
    }

    fn draw(html: &str) -> Pixmap {
        rasterize(&list(html, ""), 100, 100, &fonts(), &ImageStore::new())
    }

    /// The box around each shape as `left top right bottom color`, and the layers.
    fn shapes_of(cmds: &[PaintCmd]) -> Vec<String> {
        let shape = |c: &PaintCmd| match c {
            PaintCmd::FillPath { lines, color: Rgba { r, g, b, a }, .. } => {
                let around = |at: usize, more: fn(f32, f32) -> f32| lines.iter().map(|l| more(l[at], l[at + 2])).reduce(more).unwrap();
                let (left, top) = (around(0, f32::min), around(1, f32::min));
                let (right, bottom) = (around(0, f32::max), around(1, f32::max));
                Some(format!("{left} {top} {right} {bottom} {r:02x}{g:02x}{b:02x}{a:02x}"))
            }
            PaintCmd::PushLayer { opacity } => Some(format!("layer {opacity}")),
            PaintCmd::PopLayer => Some("end".to_string()),
            _ => None,
        };
        cmds.iter().filter_map(shape).collect()
    }

    /// Those in an `<svg>` of 40 x 40.
    fn shapes(inside: &str) -> Vec<String> {
        shapes_of(&list(&format!("<svg width=40 height=40>{inside}</svg>"), ""))
    }

    const RED: &str = "ff0000ff";
    const BLACK: &str = "000000ff";

    // From starfish-rs crates/paint/src/display.rs @ 8866dd1. The shapes are lines on the page, and no more a kind with a
    // matrix.

    #[test]
    fn svg_rect_emits_red_fill_at_translated_coords() {
        let html = "<svg width='100' height='100'><rect x='10' y='10' width='80' height='80' fill='red'/></svg>";
        let clip = Rect { x: 5.0, y: 0.0, width: 100.0, height: 100.0 };
        let lines = vec![[15.0, 90.0, 15.0, 10.0], [95.0, 10.0, 95.0, 90.0]];
        let color = Rgba { r: 255, g: 0, b: 0, a: 255 };
        assert_eq!(list(html, "svg { margin-left: 5px }"), [PaintCmd::FillPath { lines, even_odd: false, color, clip }]);
    }

    #[test]
    fn svg_viewbox_scales_transform() {
        let html = "<svg width='100' height='100' viewBox='0 0 10 10'><rect x='1' y='1' width='8' height='8' fill='red'/></svg>";
        assert_eq!(shapes_of(&list(html, "")), [format!("10 10 90 90 {RED}")]);
    }

    #[test]
    fn svg_color_formats_all_parse() {
        let rects = "<rect x='0' y='0' width='10' height='10' fill='#00ff00'/>\
                     <rect x='10' y='0' width='10' height='10' fill='rgb(0,0,255)'/>\
                     <rect x='20' y='0' width='10' height='10' fill='blue'/>";
        assert_eq!(shapes(rects), ["0 0 10 10 00ff00ff", "10 0 20 10 0000ffff", "20 0 30 10 0000ffff"]);
    }

    #[test]
    fn svg_default_fill_is_black() {
        assert_eq!(shapes("<rect x='0' y='0' width='30' height='30'/>"), [format!("0 0 30 30 {BLACK}")]);
    }

    #[test]
    fn svg_fill_opacity_folds_into_alpha() {
        let of = |attributes: &str| shapes(&format!("<g fill-opacity=.5><rect width=9 height=9 fill=red {attributes} /></g>"));
        assert_eq!(of(""), ["0 0 9 9 ff000080"]);
        // Once for each shape, also with its `opacity` and the alpha of its color.
        assert_eq!(of("opacity=.5"), ["0 0 9 9 ff000040"]);
        assert_eq!(of("fill-opacity=1 style='fill: #ff000080' opacity=.5"), ["0 0 9 9 ff000040"]);
        assert_eq!([of("fill-opacity=0"), of("opacity=0"), of("style='fill: transparent'")], [[""; 0]; 3]);
    }

    #[test]
    fn svg_inline_style_overrides_presentation_attr() {
        assert_eq!(shapes("<rect width='9' height='9' fill='red' style='fill:blue'/>"), ["0 0 9 9 0000ffff"]);
    }

    #[test]
    fn svg_unknown_tag_skipped() {
        let rect = "<rect width='9' height='9' fill='red'/>";
        assert_eq!(shapes(&format!("<g></g><text>hi</text><path/>{rect}")), [format!("0 0 9 9 {RED}")]);
        // With all that is in it.
        for tag in ["defs", "symbol", "clipPath", "mask", "marker", "pattern", "title", "metadata", "bogus", "rect"] {
            assert_eq!(shapes(&format!("<{tag}>{rect}</{tag}>")), [""; 0], "{tag}");
        }
    }

    #[test]
    fn svg_empty_path_emits_no_command() {
        for path in ["<path d='' fill='red'/>", "<path fill='red'/>", "<path d='M1 1'/>", "<path d='M1 1H9'/>", "<polygon/>"] {
            assert_eq!(shapes(path), [""; 0], "{path}");
        }
    }

    #[test]
    fn svg_g_transform_composes_into_shape() {
        let rect = "<rect width='10' height='10' fill='red'/>";
        assert_eq!(shapes(&format!("<g transform='translate(50,0)'>{rect}</g>")), [format!("50 0 60 10 {RED}")]);
    }

    #[test]
    fn svg_nested_g_transform_composes() {
        let rect = "<rect width='10' height='10' fill='red' transform='scale(2)'/>";
        let inside = format!("<g transform='translate(50,0)'><g transform='rotate(90)'>{rect}</g></g>");
        assert_eq!(shapes(&inside), [format!("30 0 50 20 {RED}")]);
    }

    #[test]
    fn svg_g_fill_inherited_by_child() {
        let inside = "<g fill='red' fill-rule=evenodd><a><rect width='10' height='10'/></a></g>";
        assert_eq!(shapes(inside), [format!("0 0 10 10 {RED}")]);
        let cmds = list(&format!("<svg>{inside}</svg>"), "");
        assert!(matches!(cmds[..], [PaintCmd::FillPath { even_odd: true, .. }]));
    }

    #[test]
    fn svg_child_overrides_g_fill() {
        assert_eq!(shapes("<g fill='red'><rect width='10' height='10' fill='blue'/></g>"), ["0 0 10 10 0000ffff"]);
    }

    #[test]
    fn svg_inherit_keyword_takes_parent_value() {
        let rect = "<rect width='9' height='9' fill='inherit' style='fill-opacity: INHERIT; transform: inherit'/>";
        let inside = format!("<g fill=red fill-opacity=.5 transform=scale(2)>{rect}</g>");
        assert_eq!(shapes(&inside), ["0 0 36 36 ff000080"]);
    }

    // From starfish-rs crates/paint/src/lib.rs @ 8866dd1.

    #[test]
    fn svg_path_fill_rule_evenodd_makes_center_hole() {
        let star = "M50.0 5.0 L76.5 86.4 L7.2 36.1 L92.8 36.1 L23.5 86.4 Z";
        let center = |rule: &str| {
            let path = format!("<path d='{star}' fill='red' fill-rule='{rule}'/>");
            draw(&format!("<svg width='100' height='100'>{path}</svg>")).pixel(50, 50).unwrap()
        };
        assert_eq!((center("evenodd"), center("nonzero")), ([255; 4], [255, 0, 0, 255]));
    }

    #[test]
    fn svg_path_arc_renders_curved() {
        // Filled, as there are no strokes yet: the point (75, 75) is between the arc and its chord.
        let pm = draw("<svg width='100' height='100'><path d='M90 50 A40 40 0 0 1 50 90'/></svg>");
        assert_eq!([75, 81, 67].map(|at| pm.pixel(at, at).unwrap()[0]), [0, 255, 255]);
    }

    // From starfish-rs crates/paint/src/svg_viewport.rs @ 8866dd1.

    #[test]
    fn view_boxes_fit() {
        let view = Some(ViewBox { x: 0.0, y: 0.0, width: 10.0, height: 10.0 });
        let f = |ratio: &str| fit((10.0, 0.0), (200.0, 100.0), view, ratio);
        let meet = [10.0, 0.0, 0.0, 10.0, 60.0, 0.0];
        assert_eq!(f("xMinYMin"), [10.0, 0.0, 0.0, 10.0, 10.0, 0.0]);
        assert_eq!(f("xMaxYMid meet"), [10.0, 0.0, 0.0, 10.0, 110.0, 0.0]);
        assert_eq!(f("xMidYMax slice"), [20.0, 0.0, 0.0, 20.0, 10.0, -100.0]);
        assert_eq!(f(" xMidYMin  slice "), [20.0, 0.0, 0.0, 20.0, 10.0, 0.0]);
        assert_eq!([f("none"), f("none slice")], [[20.0, 0.0, 0.0, 10.0, 10.0, 0.0]; 2]);
        // Not from there: what is invalid, as in Chrome, is as nothing.
        for ratio in ["", "xMinYMin x", "defer xMinYMin", "slice", "xMinYMin SLICE", "xminymin", "xMinYMin,meet", "xMin YMin", "x\u{e9}"] {
            assert_eq!(f(ratio), meet, "{ratio}");
        }
        let view = Some(ViewBox { x: 5.0, y: -5.0, width: 10.0, height: 20.0 });
        assert_eq!(fit((0.0, 0.0), (100.0, 100.0), view, "xMaxYMax"), [5.0, 0.0, 0.0, 5.0, 25.0, 25.0]);
        assert_eq!(fit((1.0, 2.0), (9.0, 9.0), None, "none"), [1.0, 0.0, 0.0, 1.0, 1.0, 2.0]);
    }

    // Not from there. All as measured in Chrome 159.

    #[test]
    fn rects() {
        for (attributes, want) in [
            ("x=1 y=2 width=3 height=4", Some("1 2 4 6")),
            ("width=3px height=' 4 '", Some("0 0 3 4")),
            ("x=25% y=-25% width=50% height=100%", Some("10 -10 30 30")),
            ("x='calc(25% - 5px)' width=1em height=1rem", Some("5 0 25 16")),
            // What is invalid is 0.
            ("x='5 px' y=bogus width=9 height=9", Some("0 0 9 9")),
            ("width=9", None),
            ("width=9 height=x", None),
            ("width=auto height=9", None),
            ("width=-9 height=9", None),
            ("width=9 height=0", None),
        ] {
            let got = shapes(&format!("<rect style='font-size:20px' {attributes} />"));
            assert_eq!(got, want.map(|w| format!("{w} {BLACK}")).into_iter().collect::<Vec<_>>(), "{attributes}");
        }
    }

    #[test]
    fn percentages_are_of_the_view_box() {
        let html = "<svg width=40 height=80 viewBox='0 0 20 40'><rect width=50% height=50% /><circle r=10% /></svg>";
        let got = shapes_of(&list(html, ""));
        assert_eq!(got[0], format!("0 0 20 40 {BLACK}"));
        // 10% of sqrt((20^2 + 40^2) / 2), twice as large.
        assert!(got[1].starts_with("-6.32455") && got[1].contains(" 6.32455"), "{got:?}");
    }

    #[test]
    fn corners_and_ellipses() {
        let radii = |tag: &str| {
            let attributes = [
                "", "rx=4", "ry=4", "rx=4 ry=6", "rx=4 ry=-1", "rx=-1 ry=4", "rx=4 ry=bogus", "rx=4 ry=0", "rx=10%", "rx=99", "rx=99 ry=2",
            ];
            attributes.map(|a| {
                let html = format!("<svg width=40 height=80><{tag} {a} width=20 height=20 cx=20 cy=20 /></svg>");
                let list = list(&html, "");
                let Some(PaintCmd::FillPath { lines, .. }) = list.first() else { return None };
                let across = lines.iter().map(|l| l[0]).fold(f32::MIN, f32::max) - 20.0;
                // Where the round part of the right side starts.
                let down = lines.iter().filter(|l| l[0] == 20.0 && l[2] == 20.0).map(|l| l[1].min(l[3])).fold(f32::MAX, f32::min);
                Some(if tag == "rect" { down } else { across })
            })
        };
        let some = |v: [f32; 11]| v.map(Some);
        assert_eq!(radii("rect"), some([0.0, 4.0, 4.0, 6.0, 4.0, 4.0, 0.0, 0.0, 4.0, f32::MAX, 2.0]));
        // Those of an ellipse have no such limit, and it needs both.
        let [none, a, b, c, d, e, bogus, zero, percent, large, flat] = radii("ellipse");
        assert_eq!([none, bogus, zero], [None; 3]);
        assert_eq!([a, b, c, d, e, percent, large, flat], [4.0, 4.0, 4.0, 4.0, 4.0, 4.0, 99.0, 99.0].map(Some));
        assert_eq!([shapes("<circle/>"), shapes("<circle r=0 />"), shapes("<circle r=-5 />")], [[""; 0]; 3]);
        assert_eq!(shapes("<circle cx=10 cy=20 r=5 rx=9 />"), [format!("5 15 15 25 {BLACK}")]);
    }

    #[test]
    fn polygons_and_polylines_are_filled_alike() {
        for tag in ["polygon", "polyline"] {
            let shape = |points: &str| shapes(&format!("<{tag} points='{points}'/>"));
            assert_eq!(shape("1,1 5,1 5,9"), [format!("1 1 5 9 {BLACK}")]);
            assert_eq!(shape("1,1 5,1 5,9 x"), [""; 0]);
        }
    }

    #[test]
    fn what_hides_a_shape() {
        let rect = "<rect width=9 height=9 />";
        let shown = [format!("0 0 9 9 {BLACK}")];
        assert_eq!(shapes(&format!("<g display=none>{rect}</g>")), [""; 0]);
        assert_eq!(shapes("<rect width=9 height=9 display=none />"), [""; 0]);
        assert_eq!(shapes(&format!("<g visibility=hidden>{rect}</g>")), [""; 0]);
        assert_eq!(shapes("<g visibility=hidden><rect width=9 height=9 visibility=visible /></g>"), shown);
        assert_eq!(shapes(&format!("<g opacity=0>{rect}</g>")), [""; 0]);
        assert_eq!(shapes(&format!("<g hidden>{rect}</g>")), shown);
        // Also in an `<svg>` that is hidden itself.
        let html = format!("<svg visibility=hidden>{rect}<rect width=5 height=5 visibility=visible /></svg>");
        assert_eq!(shapes_of(&list(&html, "")), [format!("0 0 5 5 {BLACK}")]);
    }

    #[test]
    fn the_opacity_of_a_group_is_a_layer() {
        let rect = "<rect width=9 height=9 />";
        let shape = format!("0 0 9 9 {BLACK}");
        let group = format!("<g opacity=.5>{rect}{rect}</g>");
        assert_eq!(shapes(&group), ["layer 0.5", &shape, &shape, "end"]);
        // Not for one with nothing in it.
        assert_eq!(shapes("<g opacity=.5><g opacity=.5><rect/></g></g>"), [""; 0]);
        assert_eq!(shapes(&format!("<a style='opacity: .5'>{rect}</a>")), ["layer 0.5", &shape, "end"]);
    }

    #[test]
    fn what_comes_from_outside() {
        let rect = "<rect width=9 height=9 />";
        let fill = |html: &str, css: &str| shapes_of(&list(html, css))[0].rsplit(' ').next().unwrap().to_string();
        // From any element around the `<svg>`.
        let html = format!("<div><nav><svg>{rect}</svg></nav></div>");
        assert_eq!(fill(&html, "div { fill: red; fill-opacity: .5 }"), "ff000080");
        assert_eq!(fill(&html, "div { fill: red } nav { fill: lime }"), "00ff00ff");
        assert_eq!(fill(&html, "div { fill: red } nav { fill: initial }"), BLACK);
        // `currentColor` is that of the shape.
        assert_eq!(fill(&html, "div { fill: currentColor; color: red } rect { color: lime }"), "00ff00ff");
        assert_eq!(fill(&html, "div { fill: currentColor; color: red }"), RED);
        // A `transform` around it is not of the picture.
        assert_eq!(shapes_of(&list(&html, "div, svg { transform: scale(2) }")), [format!("0 0 9 9 {BLACK}")]);
    }

    #[test]
    fn the_box_moves_to_whole_pixels() {
        let of = |css: &str| {
            let html = "<svg width=20 height=20><rect width=99 height=99 x=1 /></svg>";
            let cmds = list(html, &format!("svg {{ {css} }}"));
            let [PaintCmd::FillPath { lines, clip, .. }] = &cmds[..] else { panic!("{cmds:?}") };
            (lines[0][0], clip.x, clip.width)
        };
        assert_eq!(of("margin-left: 10.4px"), (11.0, 10.0, 20.0));
        assert_eq!(of("margin-left: 10.5px"), (12.0, 11.0, 20.0));
        assert_eq!(of("margin-left: 10.4px; width: 20.2px"), (11.0, 10.0, 21.0));
        // The padding keeps its fraction, but the clip is that of the content.
        let (x, left, width) = of("margin-left: 10.4px; padding: 3.2px");
        assert!((x - 14.2).abs() < 0.02 && (left, width) == (14.0, 20.0), "{x} {left} {width}");
        // Without a clip.
        assert_eq!(of("overflow: visible").1, -1e9);
    }

    #[test]
    fn a_view_box_without_an_area_draws_nothing() {
        let of = |view: &str| shapes_of(&list(&format!("<svg width=40 height=40 viewBox='{view}'><rect width=9 height=9 /></svg>"), "")).len();
        assert_eq!([of("0 0 0 9"), of("0 0 9 0"), of("0 0 9 -9"), of("0 0 9 9")], [0, 0, 1, 1]);
    }

    #[test]
    fn what_is_too_large_is_not_drawn() {
        let rect = "<rect width=9 height=9 />";
        let nested = "<g transform=scale(1e9)>".repeat(6);
        assert_eq!(shapes(&format!("{nested}{rect}")), [""; 0]);
        assert_eq!(shapes(&format!("<g transform=scale(0)>{rect}</g>")), [""; 0]);
        // Nothing is wrong with what is only large.
        let pm = draw("<svg width=100 height=100><path d='M-1e9-1e10H1e10V50H-1e9Z'/></svg>");
        assert_eq!([(0, 0), (99, 49), (0, 50)].map(|(x, y)| pm.pixel(x, y).unwrap()[0]), [0, 0, 255]);
    }

    #[test]
    fn a_page_reads_only_so_much() {
        // Each path is 1 MB, of which most is no path. The 16th does not fit with what the elements take.
        let path = format!("<path d='M0 0H9V9Z{}'/>", " ".repeat(1024 * 1024 - 11));
        let html = format!("<svg>{}</svg><svg><rect width=9 height=9 /></svg>", path.repeat(17));
        assert_eq!(shapes_of(&list(&html, "")).len(), 15);
        // What an `<svg>` is in counts, too: there is enough left for two of these, but not for one that is 400 deep.
        let (path, small) = (format!("<path d='M0 0H9V9Z{}'/>", " ".repeat(MAX_BYTES - 411)), "<svg><rect width=9 height=9 /></svg>");
        let html = format!("<svg>{path}</svg>{small}{}{small}", "<div>".repeat(400));
        assert_eq!(shapes_of(&list(&html, "")).len(), 2);
        // The lines are for the page, too: 1024 of 1000 lines and what is around them.
        let path = format!("<path d='M0 0{}'/>", "H9V9".repeat(500));
        let html = format!("<svg>{}</svg>", path.repeat(1100));
        assert_eq!(shapes_of(&list(&html, "")).len(), MAX_LINES / 1001);
    }
}
