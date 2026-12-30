// Ported from starfish-rs crates/paint/src/svg_viewport.rs and display.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// Properties are those of the cascade, not read from the attributes, and every shape is a path.
//! Draws the shapes of an inline `<svg>`.

use std::collections::BTreeMap;

use starfish_dom::{Document, NodeId, NodeKind};
use starfish_layout::{LayoutBox, Rect, ViewBox, view_box};
use starfish_style::{
    ComputedStyle, Display, Length, LineCap, LineJoin, Matrix, Overflow, Rgba, StyledTree, SvgPaint, SvgStyle, multiply,
    svg_coordinate,
};

use crate::display::{PaintCmd, faded};
use crate::raster::round_half_up;
use crate::stroke::{Stroke, merged, outline};
use crate::svg_path::{QUARTER, Seg, flatten, parse_path, parse_points};

/// The most lines that all the shapes of a page have, which take 16 MB in the display list.
pub(crate) const MAX_LINES: usize = 1 << 20;

/// The most bytes that are read to draw a page: its attributes, and this much for each element.
const MAX_BYTES: usize = 16 * 1024 * 1024;
const ELEMENT_BYTES: usize = 64;

/// The most steps of `merged` for all shapes of a page: a line that it looks at between two ends, or a crossing.
pub(crate) const MAX_STEPS: usize = 20_000_000;

/// The most `<svg>`, `<g>`, `<use>` and what these show in each other. A chain of `<use>` can be longer than the DOM is deep.
const MAX_OPEN: usize = 512;

/// What may still be drawn on this page. When one of them is used up, there is nothing left for what follows either.
pub(crate) struct Budget<'a> {
    bytes: usize,
    pub(crate) lines: usize,
    steps: usize,
    /// The elements around the one that is drawn, with each `<use>` and what it shows.
    open: Vec<NodeId>,
    /// The first element of each id, once a `<use>` asks.
    ids: Option<BTreeMap<&'a str, NodeId>>,
}

impl<'a> Budget<'a> {
    pub(crate) fn new() -> Budget<'a> {
        Budget { bytes: MAX_BYTES, lines: MAX_LINES, steps: MAX_STEPS, open: Vec::new(), ids: None }
    }

    /// An attribute that is drawn by.
    fn read(&mut self, doc: &'a Document, node: NodeId, name: &str) -> Option<&'a str> {
        let value = doc.get_attribute(node, name)?;
        self.take_bytes(value.len()).then_some(value)
    }

    fn take_bytes(&mut self, count: usize) -> bool {
        take(&mut self.bytes, count)
    }

    pub(crate) fn take_lines(&mut self, count: usize) -> bool {
        take(&mut self.lines, count)
    }

    pub(crate) fn take_steps(&mut self, count: usize) -> bool {
        take(&mut self.steps, count)
    }
}

fn take(left: &mut usize, count: usize) -> bool {
    let rest = left.checked_sub(count);
    *left = rest.unwrap_or(0);
    rest.is_some()
}

/// Fills closed contours that are in px of the page.
fn fill_lines(lines: &[[f64; 4]], even_odd: bool, color: Rgba, around: Around, left: &mut Budget, out: &mut Vec<PaintCmd>) {
    // In the numbers of the page these are too large, or not even that.
    if !lines.iter().flatten().all(|v| (*v as f32).is_finite()) {
        return;
    }
    let lines = merged(lines, even_odd, (around.clip.y, around.clip.y + around.clip.height), left);
    if !lines.is_empty() {
        out.push(PaintCmd::FillPath { lines, even_odd, color, clip: around.clip });
    }
}

/// The first element of each id.
fn ids_of(doc: &Document) -> BTreeMap<&str, NodeId> {
    let mut ids = BTreeMap::new();
    let mut next = Some(doc.root());
    while let Some(node) = next {
        if let Some(id) = doc.get_attribute(node, "id") {
            ids.entry(id).or_insert(node);
        }
        // What is in a `<template>` is not of the page.
        let mut at = Some(node);
        next = doc.first_child(node).filter(|_| doc.tag_name(node) != Some("template"));
        while let (None, Some(n)) = (next, at) {
            next = doc.next_sibling(n);
            at = doc.parent(n);
        }
    }
    ids
}

/// What an element has from those around it, which for the copy that a `<use>` shows is that.
#[derive(Clone, Copy)]
struct Around {
    color: Rgba,
    visible: bool,
    fill: SvgPaint,
    fill_opacity: f32,
    even_odd: bool,
    stroke: SvgPaint,
    stroke_opacity: f32,
    stroke_width: f32,
    cap: LineCap,
    join: LineJoin,
    miter_limit: f32,
    /// What percentages are of.
    size: (f32, f32),
    /// On whole pixels.
    clip: Rect,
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
            stroke: own.stroke.unwrap_or(self.stroke),
            stroke_opacity: own.stroke_opacity.unwrap_or(self.stroke_opacity),
            stroke_width: own.stroke_width.unwrap_or(self.stroke_width),
            cap: own.cap.unwrap_or(self.cap),
            join: own.join.unwrap_or(self.join),
            miter_limit: own.miter_limit.unwrap_or(self.miter_limit),
            ..self
        }
    }

    fn within(self, transform: Option<Matrix>) -> Around {
        let Some(m) = transform else { return self };
        Around { matrix: multiply(self.matrix, m.map(f64::from)), ..self }
    }

    /// The most px that a unit is in any direction.
    fn scale(&self) -> f64 {
        let [a, b, c, d, ..] = self.matrix;
        let (sum, det) = (a * a + b * b + c * c + d * d, a * d - b * c);
        ((sum + (sum * sum - 4.0 * det * det).max(0.0).sqrt()) / 2.0).sqrt()
    }

    /// Where a point of the shape is on the page.
    fn place(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.matrix;
        (a * x + c * y + e, b * x + d * y + f)
    }
}

/// What is the same for all of an `<svg>`.
struct Picture<'a> {
    doc: &'a Document,
    styled: &'a StyledTree,
    rem: f32,
}

/// Draws what is in the `<svg>` whose box is `b`.
pub(crate) fn emit_svg<'a>(
    b: &LayoutBox,
    doc: &'a Document,
    styled: &'a StyledTree,
    left: &mut Budget<'a>,
    out: &mut Vec<PaintCmd>,
) {
    let svg = b.style.node();
    let Some(style) = styled.get(svg) else { return };
    let (content, border) = (b.dimensions.content, b.dimensions.border_box());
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
    // shortcut: with `border-radius` Chrome cuts the corners, too; add a `Clip` when a page needs it.
    let mut clip = if style.overflow == Overflow::Visible {
        Rect { x: -1e9, y: -1e9, width: 2e9, height: 2e9 }
    } else {
        let edge = |start: f32, size: f32| (round_half_up(start), round_half_up(start + size) - round_half_up(start));
        let ((x, width), (y, height)) = (edge(content.x, content.width), edge(content.y, content.height));
        Rect { x, y, width, height }
    };
    let mut matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    if let Some(m) = style.svg.as_deref().and_then(|s| s.transform) {
        // Around the middle of the border box, and only the picture.
        let x = round_half_up(border.x) as f64 + border.width as f64 / 2.0;
        let y = round_half_up(border.y) as f64 + border.height as f64 / 2.0;
        matrix = multiply(multiply([1.0, 0.0, 0.0, 1.0, x, y], m.map(f64::from)), [1.0, 0.0, 0.0, 1.0, -x, -y]);
        let (at, size) = ((clip.x as f64, clip.y as f64), (clip.width, clip.height));
        clip = cut(matrix, at, size, Rect { x: -1e9, y: -1e9, width: 2e9, height: 2e9 });
    }
    let initial = Around {
        color: style.color,
        visible: style.visible,
        fill: SvgPaint::Color(Rgba { r: 0, g: 0, b: 0, a: 255 }),
        fill_opacity: 1.0,
        even_odd: false,
        stroke: SvgPaint::None,
        stroke_opacity: 1.0,
        stroke_width: 1.0,
        cap: LineCap::Butt,
        join: LineJoin::Miter,
        miter_limit: 4.0,
        size: (content.width, content.height),
        clip,
        matrix,
    };
    let around = around.iter().rev().fold(initial, |all, own| all.inherit(Some(own)));
    let rem = styled.get(root).map_or(16.0, |s| s.font_size);
    let picture = Picture { doc, styled, rem };
    if let Some(around) = picture.view(svg, at, around, left) {
        left.open.push(svg);
        picture.children(svg, &around, left, out);
        left.open.pop();
    }
}

/// The part of `clip` that a rect at `at` can cover with this matrix, on whole pixels. One that is turned is not cut at its
/// sides, but at the box around it.
// shortcut: Chrome cuts at its sides, and through pixels; cut the lines when a page needs it.
fn cut(matrix: [f64; 6], at: (f64, f64), size: (f32, f32), clip: Rect) -> Rect {
    let [a, b, c, d, e, f] = matrix;
    let (right, bottom) = (at.0 + size.0 as f64, at.1 + size.1 as f64);
    let corners = [(at.0, at.1), (right, at.1), (at.0, bottom), (right, bottom)];
    let within = |of: [f64; 4], start: f32, size: f32| {
        let edge = |v: f64| round_half_up(v as f32).clamp(start, start + size);
        let (low, high) = (of.into_iter().fold(f64::INFINITY, f64::min), of.into_iter().fold(f64::NEG_INFINITY, f64::max));
        (edge(low), edge(high) - edge(low))
    };
    let (x, width) = within(corners.map(|(x, y)| a * x + c * y + e), clip.x, clip.width);
    let (y, height) = within(corners.map(|(x, y)| b * x + d * y + f), clip.y, clip.height);
    Rect { x, y, width, height }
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

impl<'a> Picture<'a> {
    fn children(&self, of: NodeId, around: &Around, left: &mut Budget<'a>, out: &mut Vec<PaintCmd>) {
        let mut next = self.doc.first_child(of);
        // Each node counts, as a `<use>` can come here again and again.
        while let Some(node) = next.filter(|_| left.take_bytes(1)) {
            self.element(node, around, None, left, out);
            next = self.doc.next_sibling(node);
        }
    }

    /// `sides` are those of the `<use>` that shows it, if one does. Calls itself for each level, of which there are
    /// `MAX_OPEN`.
    fn element(&self, node: NodeId, around: &Around, sides: Option<[Option<f32>; 2]>, left: &mut Budget<'a>, out: &mut Vec<PaintCmd>) {
        let Some(style) = self.styled.get(node).filter(|s| s.display != Display::None) else { return };
        let NodeKind::Element(element) = self.doc.kind(node) else { return };
        // Each attribute that is read is looked for among all of them.
        if !left.take_bytes(ELEMENT_BYTES.max(element.attrs.len())) {
            return;
        }
        let svg = style.svg.as_deref();
        let mut around = around.inherit(svg).within(svg.and_then(|s| s.transform));
        if style.own_color {
            around.color = style.color;
        }
        if style.own_visible {
            around.visible = style.visible;
        }
        let tag = element.name.as_str();
        if !matches!(tag, "g" | "a" | "svg" | "use") && (tag != "symbol" || sides.is_none()) {
            if around.visible && let Some(path) = self.shape(node, tag, style, &around, left) {
                self.paint(&path, tag, style, around, left, out);
            }
            return;
        }
        if style.opacity <= 0.0 || left.open.len() >= MAX_OPEN {
            return;
        }
        left.open.push(node);
        let start = out.len();
        if style.opacity < 1.0 {
            out.push(PaintCmd::PushLayer { opacity: style.opacity });
        }
        match tag {
            "use" => self.show(node, style, around, left, out),
            "svg" | "symbol" => {
                if let Some(around) = self.window(node, style, around, sides.unwrap_or_default(), left) {
                    self.children(node, &around, left, out);
                }
            }
            _ => self.children(node, &around, left, out),
        }
        if style.opacity < 1.0 {
            close(start, out);
        }
        left.open.pop();
    }

    /// Draws what a `<use>` is of.
    // shortcut: that of another file is not drawn, and a `%20` in an id is not read; do so when a page needs it.
    fn show(&self, node: NodeId, style: &ComputedStyle, mut around: Around, left: &mut Budget<'a>, out: &mut Vec<PaintCmd>) {
        let name = if self.doc.get_attribute(node, "href").is_some() { "href" } else { "xlink:href" };
        let Some(href) = left.read(self.doc, node, name) else { return };
        let Some(id) = href.trim_matches(|c: char| c.is_ascii_whitespace()).strip_prefix('#') else { return };
        let target = left.ids.get_or_insert_with(|| ids_of(self.doc)).get(id).copied();
        // One that is in what it shows would have no end.
        let Some(target) = target.filter(|n| !id.is_empty() && !left.open.contains(n)) else { return };
        let (w, h) = around.size;
        let mut of = |name: &str, whole: f32| {
            left.read(self.doc, node, name).map(|v| self.px(v, whole as f64, style).unwrap_or(0.0))
        };
        let (x, y) = (of("x", w).unwrap_or(0.0), of("y", h).unwrap_or(0.0));
        let sides = [of("width", w), of("height", h)];
        around.matrix = multiply(around.matrix, [1.0, 0.0, 0.0, 1.0, x as f64, y as f64]);
        self.element(target, &around, Some(sides), left, out);
    }

    /// What the content of an `<svg>` in another one or of a `<symbol>` has around it, `None` if nothing of it shows.
    fn window(
        &self,
        node: NodeId,
        style: &ComputedStyle,
        mut around: Around,
        [width, height]: [Option<f32>; 2],
        left: &mut Budget<'a>,
    ) -> Option<Around> {
        let (w, h) = around.size;
        let mut of = |name: &str, whole: f32| self.px(left.read(self.doc, node, name)?, whole as f64, style);
        let at = (of("x", w).unwrap_or(0.0) as f64, of("y", h).unwrap_or(0.0) as f64);
        let width = width.or_else(|| of("width", w)).unwrap_or(w).max(0.0);
        let height = height.or_else(|| of("height", h)).unwrap_or(h).max(0.0);
        around.size = (width, height);
        if style.overflow != Overflow::Visible {
            around.clip = cut(around.matrix, at, around.size, around.clip);
            if around.clip.width <= 0.0 || around.clip.height <= 0.0 {
                return None;
            }
        }
        self.view(node, at, around, left)
    }

    /// What is in an `<svg>` or a `<symbol>` whose content is at `at` and has the size of `around`, by its `viewBox`.
    fn view(&self, node: NodeId, at: (f64, f64), mut around: Around, left: &mut Budget<'a>) -> Option<Around> {
        let view = left.read(self.doc, node, "viewbox").and_then(view_box);
        if view.is_some_and(|v| v.width == 0.0 || v.height == 0.0) {
            return None;
        }
        let ratio = left.read(self.doc, node, "preserveaspectratio").unwrap_or("");
        around.matrix = multiply(around.matrix, fit(at, around.size, view, ratio));
        around.size = view.map_or(around.size, |v| (v.width, v.height));
        Some(around)
    }

    fn paint(&self, path: &[Seg], tag: &str, style: &ComputedStyle, around: Around, left: &mut Budget, out: &mut Vec<PaintCmd>) {
        let color_of = |paint: SvgPaint, opacity: f32| {
            let color = match paint {
                SvgPaint::None => return None,
                SvgPaint::CurrentColor => around.color,
                SvgPaint::Color(color) => color,
            };
            Some(faded(color, opacity)).filter(|c| c.a > 0)
        };
        // Nothing is in a line.
        let fill = if tag == "line" { SvgPaint::None } else { around.fill };
        let stroke = if around.stroke_width > 0.0 { around.stroke } else { SvgPaint::None };
        let both = color_of(fill, around.fill_opacity).zip(color_of(stroke, around.stroke_opacity));
        // A shape with one color needs no layer for its `opacity`.
        let Some((fill, stroke)) = both.filter(|_| style.opacity < 1.0) else {
            if let Some(color) = color_of(fill, around.fill_opacity * style.opacity) {
                self.fill(path, color, around, left, out);
            }
            if let Some(color) = color_of(stroke, around.stroke_opacity * style.opacity) {
                self.stroke(path, color, around, left, out);
            }
            return;
        };
        if style.opacity <= 0.0 {
            return;
        }
        let start = out.len();
        out.push(PaintCmd::PushLayer { opacity: style.opacity });
        self.fill(path, fill, around, left, out);
        self.stroke(path, stroke, around, left, out);
        close(start, out);
    }

    fn stroke(&self, path: &[Seg], color: Rgba, around: Around, left: &mut Budget, out: &mut Vec<PaintCmd>) {
        let Around { stroke_width: width, cap, join, miter_limit, .. } = around;
        let mut lines = outline(path, &Stroke { width, cap, join, miter_limit }, around.scale(), left);
        for line in &mut lines {
            let ((x0, y0), (x1, y1)) = (around.place((line[0], line[1])), around.place((line[2], line[3])));
            *line = [x0, y0, x1, y1];
        }
        fill_lines(&lines, false, color, around, left, out);
    }

    fn fill(&self, path: &[Seg], color: Rgba, around: Around, left: &mut Budget, out: &mut Vec<PaintCmd>) {
        let place = |(x, y): (f32, f32)| around.place((x as f64, y as f64));
        let mut lines = Vec::new();
        for (points, _) in flatten(path, around.scale() as f32, left) {
            let Some(mut from) = points.last().map(|p| place(*p)) else { continue };
            for point in points {
                let to = place(point);
                lines.push([from.0, from.1, to.0, to.1]);
                from = to;
            }
        }
        fill_lines(&lines, around.even_odd, color, around, left, out);
    }

    /// A length in an attribute, `None` if it is invalid. A percentage is of `whole`.
    // shortcut: an `em` in a copy is that of where the element stands, not of its `<use>`; needs who set the font size.
    fn px(&self, value: &str, whole: f64, style: &ComputedStyle) -> Option<f32> {
        match svg_coordinate(value, style.font_size, self.rem)? {
            Length::Px(px) => Some(px),
            Length::Percent(percent) => Some((percent as f64 / 100.0 * whole) as f32),
            Length::Calc { percent, px } => Some((percent as f64 / 100.0 * whole) as f32 + px),
            _ => None,
        }
    }

    /// The outline of an element, `None` if it has none.
    fn shape(&self, node: NodeId, tag: &str, style: &ComputedStyle, around: &Around, left: &mut Budget<'a>) -> Option<Vec<Seg>> {
        let mut read = |name: &str| left.read(self.doc, node, name);
        let (w, h) = (around.size.0 as f64, around.size.1 as f64);
        let of_both = ((w * w + h * h) / 2.0).sqrt();
        let px = |value: &str, whole: f64| self.px(value, whole, style).unwrap_or(0.0);
        match tag {
            "path" => Some(parse_path(read("d")?)),
            "line" => {
                let mut of = |name: &str, whole: f64| read(name).map_or(0.0, |v| px(v, whole));
                let from = (of("x1", w), of("y1", h));
                Some(vec![Seg::Move(from), Seg::Line((of("x2", w), of("y2", h)))])
            }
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

/// Ends the layer that is at `start`, or takes it away if nothing is in it.
fn close(start: usize, out: &mut Vec<PaintCmd>) {
    if out.len() == start + 1 {
        out.pop();
    } else {
        out.push(PaintCmd::PopLayer);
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

    /// The box around a stroke in 1/100 px, and its color.
    fn boxes(cmds: &[PaintCmd]) -> Vec<String> {
        let round = |v: &str| if v.contains('.') { ((v.parse::<f32>().unwrap() * 100.0).round() / 100.0).to_string() } else { v.to_string() };
        shapes_of(cmds).iter().map(|s| s.split(' ').map(round).collect::<Vec<_>>().join(" ")).collect()
    }

    fn strokes(inside: &str) -> Vec<String> {
        boxes(&list(&format!("<svg width=100 height=100>{inside}</svg>"), ""))
    }

    #[test]
    fn svg_fill_none_with_stroke_emits_stroke_only() {
        let rect = "<rect x='10' y='10' width='80' height='80' fill='none' stroke='black' stroke-width='2'/>";
        assert_eq!(strokes(rect), [format!("9 9 91 91 {BLACK}")]);
    }

    #[test]
    fn svg_stroke_cap_and_join_parsed() {
        // The round cap goes 2 px past the ends, and the bevel cuts the corner, which a miter has at 32.
        let line = "<polyline points='10,10 30,10 30,30' fill='none' stroke='black' stroke-width=4";
        assert_eq!(strokes(&format!("{line} stroke-linecap='round' stroke-linejoin='bevel'/>")), [format!("8 8 32 32 {BLACK}")]);
        let corner = |join: &str| {
            let pm = draw(&format!("<svg width=100 height=100>{line} stroke-linejoin='{join}'/></svg>"));
            pm.pixel(31, 8).unwrap()[0]
        };
        assert_eq!([corner("miter"), corner("bevel")], [0, 255]);
        assert!((100..200).contains(&corner("round")), "{}", corner("round"));
    }

    #[test]
    fn svg_miterlimit_parsed_and_validated() {
        // How high the corner is: with its miter, or as a bevel.
        let top = |attributes: &str| {
            let line = format!("<polyline points='10,50 50,30 90,50' fill='none' stroke='black' stroke-width=10 {attributes}/>");
            strokes(&line)[0].split(' ').nth(1).unwrap().to_string()
        };
        let (miter, bevel) = ("24.41", "25.53");
        assert_eq!(top(""), miter);
        assert_eq!(top("stroke-miterlimit='1'"), bevel);
        // One by the cosine of half of the turn, which is 1.118.
        assert_eq!([top("stroke-miterlimit='1.11'"), top("stroke-miterlimit='1.12'")], [bevel, miter]);
        assert_eq!(top("style='stroke-miterlimit: 1'"), bevel);
        assert_eq!([top("stroke-miterlimit='-1'"), top("stroke-miterlimit='abc'")], [miter; 2]);
        // As in Chrome, and not as in the reference, less than 1 is valid.
        assert_eq!([top("stroke-miterlimit='0.5'"), top("stroke-miterlimit='0'")], [bevel; 2]);
    }

    #[test]
    fn svg_stroke_props_inherit_from_g() {
        let inside = "<g stroke='black' stroke-linecap='round' stroke-linejoin='bevel' stroke-miterlimit='2' stroke-opacity='0.5' \
                      stroke-width=4><line x1='10' y1='10' x2='90' y2='10'/>\
                      <g><line x1='10' y1='20' x2='90' y2='20' stroke-linecap='butt' stroke='red' stroke-opacity=1 stroke-width=2 /></g></g>";
        assert_eq!(strokes(inside), ["8 8 92 12 00000080", "10 19 90 21 ff0000ff"]);
        let around = "<div style='stroke: red; stroke-width: 6; stroke-linecap: square'><svg><line x1=20 y1=20 x2=30 y2=20 /></svg></div>";
        assert_eq!(boxes(&list(around, "")), [format!("17 17 33 23 {RED}")]);
        // Not in the test of the reference: the join, as only a corner shows it.
        let corner = "<g stroke=red stroke-width=8 stroke-linejoin=bevel stroke-miterlimit=9><path fill=none d='M20 40V20H40'/></g>";
        let pm = draw(&format!("<svg>{corner}</svg>"));
        assert_eq!([16, 23].map(|at| pm.pixel(at, at).unwrap()[1]), [255, 0]);
    }

    #[test]
    fn svg_group_opacity_is_not_inherited_as_stroke_opacity() {
        let line = "<line x1='0' y1='10' x2='100' y2='10' stroke='black'/>";
        assert_eq!(strokes(&format!("<g stroke-opacity='1'>{line}</g>")), [format!("0 9.5 100 10.5 {BLACK}")]);
        assert_eq!(strokes(&format!("<g opacity='.5'>{line}</g>")), ["layer 0.5", &format!("0 9.5 100 10.5 {BLACK}"), "end"]);
    }

    // From starfish-rs crates/paint/src/lib.rs @ 8866dd1.

    #[test]
    fn svg_polyline_strokes_legs() {
        let pm = draw("<svg width='100' height='100'><polyline points='10,10 50,50 90,10' fill='none' stroke='black' stroke-width='4'/></svg>");
        assert!(pm.pixel(30, 30).unwrap()[0] < 80);
        assert_eq!(pm.pixel(50, 80), Some([255; 4]));
    }

    #[test]
    fn svg_polyline_round_cap_extends_past_endpoint() {
        let of = |cap: &str| {
            let line = format!("<polyline points='20,50 80,50' fill='none' stroke='black' stroke-width='10' stroke-linecap='{cap}'/>");
            let pm = draw(&format!("<svg width='100' height='100'>{line}</svg>"));
            pm.pixel(83, 50).unwrap()[0]
        };
        assert_eq!([of("round"), of("butt")], [0, 255]);
    }

    #[test]
    fn svg_miterlimit_bevels_sharp_join() {
        let of = |attributes: &str| {
            let line = format!("<polyline points='30,60 50,25 70,60' fill='none' stroke='black' stroke-width='14' {attributes}/>");
            draw(&format!("<svg width='100' height='100'>{line}</svg>"))
        };
        let is_dark = |pm: &Pixmap, y: u32| pm.pixel(50, y).unwrap()[0] < 80;
        let (miter, bevel) = (of(""), of("stroke-miterlimit='1'"));
        assert!(is_dark(&miter, 13) && !is_dark(&bevel, 13) && is_dark(&bevel, 23));
        assert_eq!(list("<svg/>", "").len(), 0);
        assert!((0..100).all(|y| of("stroke-miterlimit='2.1'").pixel(50, y) == miter.pixel(50, y)));
    }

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
        let pm = draw("<svg width='100' height='100'><path d='M90 50 A40 40 0 0 1 50 90' fill='none' stroke='black' stroke-width='4'/></svg>");
        // The arc is at 78.3, and its chord at 70.
        assert_eq!([78, 82, 70].map(|at| pm.pixel(at, at).unwrap()[0]), [0, 255, 255]);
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
            // Only the rows in the window are left.
            ("x=25% y=-25% width=50% height=100%", Some("10 0 30 30")),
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
    fn a_shape_with_both_is_one_picture() {
        let rect = |more: &str| strokes(&format!("<rect x=10 y=10 width=20 height=20 fill=red stroke=blue stroke-width=8 {more} />"));
        let (fill, stroke) = ("10 10 30 30 ff0000", "6 6 34 34 0000ff");
        // The stroke is on the fill.
        assert_eq!(rect(""), [format!("{fill}ff"), format!("{stroke}ff")]);
        assert_eq!(rect("opacity=.5"), ["layer 0.5", &format!("{fill}ff"), &format!("{stroke}ff"), "end"]);
        assert_eq!(rect("opacity=.5 fill-opacity=.5"), ["layer 0.5", &format!("{fill}80"), &format!("{stroke}ff"), "end"]);
        // With one of them it needs no layer.
        assert_eq!(rect("opacity=.5 style='stroke: none'"), [format!("{fill}80")]);
        assert_eq!(rect("opacity=.5 fill-opacity=0 stroke-opacity=.5"), [format!("{stroke}40")]);
        assert_eq!(rect("opacity=.5 style='stroke-width: 0'"), [format!("{fill}80")]);
        assert_eq!(rect("opacity=0"), [""; 0]);
        assert_eq!(strokes("<path d='' stroke=red opacity=.5 />"), [""; 0]);
        // `currentColor` is that of the shape.
        assert_eq!(strokes("<g color=lime stroke=currentColor><line x2=9 y1=9 y2=9 color=red /></g>"), [format!("0 8.5 9 9.5 {RED}")]);
    }

    #[test]
    fn lines() {
        assert_eq!(strokes("<line x1=25% y1=50% x2=75% y2=50% stroke=red />"), [format!("25 49.5 75 50.5 {RED}")]);
        assert_eq!(strokes("<line x2=9 y1=4 y2=4 stroke=red stroke-width=2 />"), [format!("0 3 9 5 {RED}")]);
        // It has no inside, and no stroke if nobody says so.
        assert_eq!(strokes("<line x2=9 y2=9 fill=red opacity=.5 />"), [""; 0]);
    }

    #[test]
    fn a_stroke_goes_through_the_matrix() {
        let path = |matrix: &str| strokes(&format!("<path transform='{matrix}' d='M10 5H30' stroke=red stroke-width=2 />"));
        assert_eq!(path("scale(1 2)"), [format!("10 8 30 12 {RED}")]);
        assert_eq!(path("translate(40) scale(-1 1)"), [format!("10 4 30 6 {RED}")]);
        assert_eq!(path("scale(1 0)"), [""; 0]);
        assert_eq!(strokes("<g transform=scale(1e30)><path transform=scale(1e30) d='M10 5H30' stroke=red /></g>"), [""; 0]);
        assert_eq!(strokes("<path transform='matrix(1e20 0 0 1 0 0)' d='M-1e30 5H1e30' stroke=red />"), [""; 0]);
        // An arc has as many lines as its size on the page asks for.
        let count = |matrix: &str| {
            let html = format!("<svg><path transform='{matrix}' d='M9 9h0' stroke=red stroke-width=9 stroke-linecap=round /></svg>");
            let [PaintCmd::FillPath { lines, .. }] = &list(&html, "")[..] else { panic!() };
            lines.len()
        };
        assert!(count("scale(9)") > 2 * count("scale(1)"));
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
        assert_eq!(shapes_of(&list(&html, "div { transform: scale(2) }")), [format!("0 0 9 9 {BLACK}")]);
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
        // So are those of the strokes: at the least 5 for each line here, the crossings aside.
        let zigzag = format!("<path stroke=red fill=none d='M0 0{}'/>", "l1 2 1-2".repeat(500));
        let count = shapes_of(&list(&format!("<svg>{}</svg>", zigzag.repeat(300)), "")).len();
        assert!((150..=MAX_LINES / 5000).contains(&count), "{count}");
    }

    #[test]
    fn parts_of_a_fill_that_share_a_pixel() {
        for (rule, d, want) in [
            ("nonzero", "M4 4H10.5V20H4ZM10.5 4V20H20V4Z", 0),
            ("nonzero", "M4 4H10.5V20H4ZM7 4H10.5V20H7Z", 127),
            ("evenodd", "M4 4H10.25V20H4ZM10.75 4V20H20V4Z", 127),
            ("evenodd", "M4 4H20V20H4ZM10.25 4H10.75V20H10.25Z", 127),
        ] {
            let got = draw(&format!("<svg><path fill-rule={rule} d='{d}'/></svg>")).pixel(10, 10).unwrap()[0];
            assert!(got.abs_diff(want) <= 1, "{rule} {d}: {got}");
        }
    }

    // From starfish-rs crates/paint/src/display.rs @ 8866dd1.

    #[test]
    fn svg_use_instantiates_defs_target_at_offset() {
        let inside = "<defs><circle id='c' r='10' cx='0' cy='0' fill='red'/></defs><use href='#c' x='20' y='20'/>";
        assert_eq!(shapes(inside), [format!("10 10 30 30 {RED}")]);
    }

    #[test]
    fn svg_symbol_renders_only_via_use() {
        let symbol = "<symbol id='s'><rect x='0' y='0' width='10' height='10' fill='red'/></symbol>";
        assert_eq!(shapes(symbol), [""; 0]);
        assert_eq!(shapes(&format!("{symbol}<use href='#s'/>")), [format!("0 0 10 10 {RED}")]);
    }

    #[test]
    fn svg_use_xlink_href_resolves() {
        let inside = "<defs><circle id='c' r='5' cx='0' cy='0' fill='red'/></defs><use xlink:href='#c' x='10' y='0'/>";
        assert_eq!(shapes(inside), [format!("5 0 15 5 {RED}")]);
    }

    #[test]
    fn svg_use_cycle_terminates() {
        // As in Chrome, not even once more.
        let inside = "<g id='g'><rect x='0' y='0' width='10' height='10' fill='red'/><use href='#g'/></g>";
        assert_eq!(shapes(inside), [format!("0 0 10 10 {RED}")]);
    }

    // Not from there. All as measured in Chrome 159.

    /// What shows of each shape: its box within its clip, and the layers.
    fn seen(cmds: &[PaintCmd]) -> Vec<String> {
        let one = |c: &PaintCmd| {
            let text = shapes_of(std::slice::from_ref(c)).pop()?;
            let PaintCmd::FillPath { clip, .. } = c else { return Some(text) };
            let parts: Vec<&str> = text.split(' ').collect();
            let of = |i: usize, low: f32, size: f32| parts[i].parse::<f32>().unwrap().clamp(low, low + size);
            let (left, right) = (of(0, clip.x, clip.width), of(2, clip.x, clip.width));
            let (top, bottom) = (of(1, clip.y, clip.height), of(3, clip.y, clip.height));
            let color = if parts[4] == BLACK { String::new() } else { format!(" {}", parts[4]) };
            Some(format!("{left} {top} {right} {bottom}{color}"))
        };
        cmds.iter().filter_map(one).collect()
    }

    /// In an `<svg>` of 40 x 40, joined by commas.
    fn see(inside: &str) -> String {
        seen(&list(&format!("<svg width=40 height=40>{inside}</svg>"), "")).join(", ")
    }

    #[test]
    fn a_copy_inherits_where_it_is_used() {
        const LIME: &str = "00ff00ff";
        // The place of the target, what it says itself, the `<use>`, and the color of what it shows.
        for (place, own, at, want) in [
            ("fill=lime", "", "fill=red", RED),
            ("", "fill=lime", "fill=red", LIME),
            ("fill-opacity=.2", "", "fill=red fill-opacity=.5", "ff000080"),
            ("color=lime", "fill=currentColor", "color=red", RED),
            ("", "fill=currentColor color=lime", "color=red", LIME),
            // Also if it says what it would have there anyway.
            ("color=lime", "fill=currentColor color=lime", "color=red", LIME),
            ("", "fill=currentColor color=black", "color=red", BLACK),
            ("color=lime", "fill=currentColor style='color: inherit'", "color=red", RED),
            ("color=lime", "fill=currentColor style='color: unset'", "color=red", RED),
            ("color=lime", "fill=currentColor style='color: currentColor'", "color=red", RED),
            ("color=lime", "fill=currentColor style='color: var(--x)'", "color=red", RED),
            ("color=lime", "fill=currentColor style='color: initial'", "color=red", BLACK),
        ] {
            let inside = format!("<defs {place}><g {place}><rect id=r width=9 height=9 {own} /></g></defs><use href=#r {at} />");
            assert_eq!(shapes(&inside), [format!("0 0 9 9 {want}")], "{place} | {own} | {at}");
        }
        // From HTML, and not from the `<div>` of the target.
        let page = "<nav><svg><use href=#s /></svg></nav><div><svg><symbol id=s><rect width=9 height=9 fill=currentColor /></symbol></svg></div>";
        assert_eq!(seen(&list(page, "nav { color: red } div { color: lime; display: none }")), [format!("0 0 9 9 {RED}")]);
        // What a group in it says, and strokes.
        let line = "<defs stroke=lime><g id=g stroke-width=4><line x2=9 y1=5 y2=5 /></g></defs><use href=#g stroke=red stroke-width=8 />";
        assert_eq!(shapes(line), [format!("0 3 9 7 {RED}")]);
        let line = line.replace(" stroke-width=4", "");
        assert_eq!(shapes(&line), [format!("0 1 9 9 {RED}")]);
    }

    #[test]
    fn a_copy_shows_by_where_it_is_used() {
        // The place of the target, what it says itself, the `<use>`, and whether the target and the copy show.
        for (place, own, at, want) in [
            ("visibility=hidden", "", "", [false, true]),
            ("", "visibility=hidden", "", [false, false]),
            ("", "", "visibility=hidden", [true, false]),
            ("", "visibility=visible", "visibility=hidden", [true, true]),
            ("", "style='visibility: inherit'", "visibility=hidden", [true, false]),
            ("", "style='visibility: initial'", "visibility=hidden", [true, true]),
            ("display=none", "", "", [false, true]),
            ("", "display=none", "", [false, false]),
            ("", "", "display=none", [true, false]),
            ("opacity=0", "", "", [false, true]),
            ("", "", "opacity=0", [true, false]),
            // As in Chrome, `hidden` is of HTML.
            ("hidden", "hidden", "hidden", [true, true]),
        ] {
            let got = see(&format!("<g {place}><rect id=r width=9 height=9 {own} /></g><use href=#r x=20 {at} />"));
            let both = [(want[0], "0 0 9 9"), (want[1], "20 0 29 9")];
            let want: Vec<&str> = both.iter().filter(|(shows, _)| *shows).map(|(_, at)| *at).collect();
            assert_eq!(got, want.join(", "), "{place} | {own} | {at}");
        }
        let group = "<defs><g id=g><rect width=9 height=9 /><rect width=9 height=9 opacity=.5 /></g></defs>";
        assert_eq!(see(&format!("{group}<use href=#g opacity=.5 />")), "layer 0.5, 0 0 9 9, 0 0 9 9 00000080, end");
        // An empty layer is none.
        assert_eq!(see("<use href=#no opacity=.5 /><svg opacity=.5 /><g id=e /><use href=#e opacity=.5 />"), "");
    }

    #[test]
    fn where_a_copy_is() {
        for (own, at, want) in [
            ("", "x=20 y=10", "20 10 29 19"),
            ("", "x=50% y=10px", "20 10 29 19"),
            ("", "x=abc y=10", "0 10 9 19"),
            // First `x`, then the `transform`.
            ("", "x=10 transform=scale(2)", "20 0 38 18"),
            ("transform='translate(5 5)'", "x=10 transform=scale(2)", "30 10 40 28"),
            // Those are only for a window.
            ("", "width=30 height=0", "0 0 9 9"),
        ] {
            let inside = format!("<g transform=scale(9)><defs><rect id=r width=9 height=9 {own} /></defs></g><use href=#r {at} />");
            assert_eq!(see(&inside), want, "{own} | {at}");
        }
        // A percentage is of the window at the use.
        let inside = "<svg viewBox='0 0 10 10'><use href=#r /></svg><svg width=20 height=20><rect id=r width=50% height=100% /></svg>";
        assert_eq!(see(inside), "0 0 20 40, 0 0 10 20");
    }

    #[test]
    fn what_a_use_is_of() {
        for (html, want) in [
            ("<rect id=r width=9 height=9 /><use x=20 href=' #r&#10;'/>", "0 0 9 9, 20 0 29 9"),
            // `href` wins, whatever is in it.
            ("<defs><rect id=r width=9 height=9 /></defs><use href=#r xlink:href=#no />", "0 0 9 9"),
            ("<defs><rect id=r width=9 height=9 /></defs><use href=#no xlink:href=#r />", ""),
            ("<defs><rect id=r width=9 height=9 /></defs><use href='' xlink:href=#r />", ""),
            ("<defs><rect id=r width=9 height=9 /></defs><use href=r /><use href=#R /><use href=a.svg#r /><use />", ""),
            ("<defs><rect id='' width=9 height=9 /></defs><use href=# />", ""),
            // The first of two ids, of whatever it is.
            ("<use href=#r /><defs><rect id=r width=9 height=9 /><rect id=r width=5 height=5 /></defs>", "0 0 9 9"),
            ("<g id=r></g><defs><rect id=r width=9 height=9 /></defs><use href=#r />", ""),
            ("<defs><foo><clipPath><rect id=r width=9 height=9 /></clipPath></foo></defs><use href=#r />", "0 0 9 9"),
            ("<defs id=d><rect width=9 height=9 /></defs><mask id=m><rect width=9 height=9 /></mask><use href=#d /><use href=#m />", ""),
            ("<defs><a id=r><rect width=9 height=9 /><symbol><rect width=9 height=9 /></symbol></a></defs><use href=#r />", "0 0 9 9"),
            // Its own children do not show, but can be used.
            ("<use x=20 href=#r><rect id=r width=9 height=9 /></use>", "20 0 29 9"),
            ("<defs><rect id=r width=9 height=9 /><use id=u href=#r x=5 /></defs><use href=#u x=10 />", "15 0 24 9"),
        ] {
            assert_eq!(see(html), want, "{html}");
        }
        // In another `<svg>`, also one that has no box, but not in a `<template>`.
        let rect = "<rect id=r width=9 height=9 />";
        for (around, want) in [("<svg style='display: none'>", 1), ("<div hidden><svg>", 1), ("<template><svg>", 0)] {
            let page = |first: &str, last: &str| list(&format!("{first}<svg><use href=#r /></svg>{last}"), "").len();
            let target = format!("{around}{rect}</svg></div></template>");
            assert_eq!([page(&target, ""), page("", &target)], [want; 2], "{around}");
        }
        assert_eq!(seen(&list(&format!("<template><b id=r></b></template><svg><defs>{rect}</defs><use href=#r /></svg>"), "")).len(), 1);
    }

    #[test]
    fn a_use_that_is_in_what_it_shows() {
        let rect = |x: i32, y: i32| format!("<rect x={x} y={y} width=5 height=5 />");
        let (one, two) = (rect(0, 0), rect(0, 10));
        for (html, want) in [
            (format!("<use id=r href=#r />{one}"), "0 0 5 5"),
            (format!("<g id=g>{one}<use href=#g x=10 /></g><use href=#g y=20 />"), "0 0 5 5, 0 20 5 25"),
            (
                format!("<g id=a>{one}<use href=#b x=10 /></g><g id=b>{two}<use href=#a x=10 /></g>"),
                "0 0 5 5, 10 10 15 15, 0 10 5 15, 10 0 15 5",
            ),
            // The group is in it once as itself.
            (
                format!("<symbol id=s>{one}<g id=g>{two}<use href=#s x=10 /></g></symbol><use href=#g />"),
                "0 10 5 15, 10 0 15 5, 10 10 15 15",
            ),
            (format!("<symbol id=s>{one}<g id=g>{two}<use href=#s x=10 /></g></symbol><use href=#s />"), "0 0 5 5, 0 10 5 15"),
        ] {
            assert_eq!(see(&html), want, "{html}");
        }
        assert_eq!(seen(&list(&format!("<svg id=r>{one}<use href=#r x=10 /></svg>"), "")), ["0 0 5 5"]);
    }

    #[test]
    fn the_window_of_a_symbol() {
        // What the symbol says, what the `<use>` says, and where a rect that fills 99 x 99 shows.
        for (own, at, want) in [
            ("", "x=10 y=10", "10 10 40 40"),
            ("", "x=10 y=10 width=10 height=5", "10 10 20 15"),
            ("", "width=50% height=25%", "0 0 20 10"),
            ("", "width=0", ""),
            ("", "x=20 width=-5", ""),
            ("", "y=20 height=-5", ""),
            // Not as the size that it has itself.
            ("", "width=abc", ""),
            ("width=abc height=10", "", "0 0 40 10"),
            ("width=-1 height=10", "", ""),
            ("width=10 height=20", "", "0 0 10 20"),
            ("width=10 height=20", "width=30", "0 0 30 20"),
            ("x=25% width=50%", "x=5", "15 0 35 40"),
            ("style='width: 10px'", "style='width: 10px'", "0 0 40 40"),
            ("overflow=visible", "width=10 height=10", "0 0 40 40"),
            ("style='overflow: visible'", "width=10 height=10", "0 0 40 40"),
            ("", "width=10 height=10 style='overflow: visible'", "0 0 10 10"),
            ("transform='translate(10 10)'", "width=10 height=10", "10 10 20 20"),
            ("fill=red", "fill=lime width=5 height=5", "0 0 5 5 ff0000ff"),
            ("display=none", "", ""),
            // On its pixels, also when it is turned or mirrored.
            ("", "x=5.4 y=5.6 width=10 height=10", "5.4 6 15 16"),
            ("", "transform='translate(40) rotate(90)' width=10 height=20", "20 0 40 10"),
            ("", "transform='translate(40) scale(-1 1)' width=10 height=10", "30 0 40 10"),
        ] {
            let inside = format!("<symbol id=s {own}><rect width=99 height=99 /></symbol><use href=#s {at} />");
            assert_eq!(see(&inside), want, "{own} | {at}");
        }
        // A stroke, too.
        let line = "<symbol id=s><line x1=-9 x2=99 y1=5 y2=5 stroke=red stroke-width=4 /></symbol><use href=#s x=10 width=10 height=6 />";
        assert_eq!(see(line), format!("10 3 20 6 {RED}"));
        // One by 45 degrees is cut at the box around it.
        let inside = "<symbol id=s><rect x=-99 y=-99 width=300 height=300 /></symbol><use href=#s transform='translate(20) rotate(45)' width=10 height=10 />";
        assert_eq!(see(inside), "13 0 27 14");
    }

    #[test]
    fn the_view_box_of_a_symbol() {
        // The rect is 5 x 5.
        for (own, at, want) in [
            ("viewBox='0 0 10 10'", "", "0 0 20 20"),
            ("viewBox='0 0 10 10'", "x=10 width=20 height=20", "10 0 20 10"),
            ("viewBox='0 0 10 10'", "height=20", "10 0 20 10"),
            ("viewBox='0 0 10 10' preserveAspectRatio=xMinYMin", "height=20", "0 0 10 10"),
            ("viewBox='0 0 10 10' preserveAspectRatio=none", "height=20", "0 0 20 10"),
            ("viewBox='1 1 10 10'", "", "0 0 16 16"),
            ("viewBox='0 0 0 10'", "", ""),
            ("viewBox='0 0 10'", "", "0 0 5 5"),
            ("viewBox='0 0 10 10' transform='translate(5 5)'", "", "5 5 25 25"),
        ] {
            let inside = format!("<symbol id=s {own}><rect width=5 height=5 /></symbol><use href=#s {at} />");
            assert_eq!(see(&inside), want, "{own} | {at}");
        }
        // Percentages are of it, and else of the window.
        let half = |own: &str| see(&format!("<symbol id=s {own}><rect width=50% height=50% /></symbol><use href=#s width=20 height=20 />"));
        assert_eq!([half("viewBox='0 0 4 4'"), half("")], ["0 0 10 10"; 2]);
        let nested = "<symbol id=s viewBox='0 0 10 10'><rect width=10 height=10 /></symbol>\
                      <symbol id=t viewBox='0 0 20 20'><use href=#s width=50% height=50% x=50% /></symbol><use href=#t />";
        assert_eq!(see(nested), "20 0 40 20");
        // The usual sprite: neither the size nor the `viewBox` of its own `<svg>` counts.
        let page = "<svg width=0 height=0 viewBox='0 0 3 3' style='position: absolute'><symbol id=s viewBox='0 0 24 24'><path d='M0 0H12V12H0Z'/></symbol></svg>\
                    <svg class=i><use href=#s /></svg><svg class=i><use xlink:href=#s /></svg>";
        let css = ".i { width: 1em; height: 1em; fill: currentColor; color: red }";
        assert_eq!(seen(&list(page, css)), [format!("0 0 8 8 {RED}"), format!("0 16 8 24 {RED}")]);
    }

    #[test]
    fn an_svg_in_an_svg() {
        for (own, want) in [
            ("", "0 0 40 40"),
            ("x=50% y=25%", "20 10 40 40"),
            ("x=10 y=10 width=10 height=5", "10 10 20 15"),
            ("width='calc(50% - 10px)' height=10", "0 0 10 10"),
            ("width=abc height=10", "0 0 40 10"),
            ("width='' height='10 px'", "0 0 40 40"),
            ("width=-5", ""),
            // Not from a sheet.
            ("width=30 height=30 style='width: 10px; max-width: 9px'", "0 0 30 30"),
            ("style='overflow: visible' width=5 height=5", "0 0 40 40"),
            ("transform='translate(10 10)' width=10 height=10", "10 10 20 20"),
            // Around the corner of what is around it.
            ("x=10 y=10 style='transform: scale(2)' width=5 height=5", "20 20 30 30"),
            ("opacity=.5 width=5 height=5", "layer 0.5, 0 0 5 5, end"),
            ("viewBox='0 0 0 9'", ""),
            ("style='display: none'", ""),
            ("hidden style='padding: 5px; border: 2px solid; background: red; margin: 9px' width=5 height=5", "0 0 5 5"),
        ] {
            assert_eq!(see(&format!("<svg {own}><rect width=99 height=99 /></svg>")), want, "{own}");
        }
        // Cut by all around it, but one that is `visible` does not cut.
        let inner = |more: &str| {
            see(&format!("<svg x=10 y=10 width=20 height=20><svg x=10 y=-5 width=20 height=20 {more}><rect width=99 height=99 /></svg></svg>"))
        };
        assert_eq!([inner(""), inner("style='overflow: visible'")], ["20 10 30 25", "20 10 30 30"]);
        assert_eq!(see("<svg x=20 width=20 height=20 viewBox='0 0 10 10'><rect width=50% height=5 /></svg>"), "20 0 30 10");
        // The next one has its own again.
        assert_eq!(see("<svg width=5 height=5 viewBox='0 0 9 9'></svg><rect width=50% height=50% />"), "0 0 20 20");
    }

    #[test]
    fn the_use_of_an_svg() {
        for (own, at, want) in [
            ("width=10 height=10", "x=10", "10 0 20 10"),
            ("x=10 width=10 height=10", "x=10", "20 0 30 10"),
            ("width=10 height=10", "width=75%", "0 0 30 10"),
            ("width=10 height=10", "width=abc", ""),
            ("width=10 height=10", "style='width: 30px'", "0 0 10 10"),
            ("", "width=20 height=20", "0 0 20 20"),
        ] {
            let inside = format!("<defs><svg id=s {own}><rect width=99 height=99 /></svg></defs><use href=#s {at} />");
            assert_eq!(see(&inside), want, "{own} | {at}");
            // The same for one of the page, whose size of a sheet does not count.
            let page = format!("<svg width=40 height=40><use href=#s {at} /></svg><div><svg id=s {own}><rect width=99 height=99 /></svg></div>");
            assert_eq!(seen(&list(&page, "div { display: none } #s { width: 3px }")).join(", "), want, "{own} | {at}");
        }
    }

    #[test]
    fn a_transform_of_the_svg() {
        // It turns around the middle of the border box, here at 10,10, and with its clip.
        let of = |css: &str, more: &str| {
            let html = format!("<svg width=20 height=10 {more}><rect width=99 height=5 /></svg>");
            seen(&list(&html, &format!("svg {{ margin: 10px; {css} }}"))).join(", ")
        };
        for (css, more, want) in [
            ("", "", "10 10 30 15"),
            ("transform: rotate(90deg)", "", "20 5 25 25"),
            ("transform: rotate(180deg)", "", "10 15 30 20"),
            ("transform: scale(2)", "", "0 5 40 15"),
            ("transform: translate(10px, 5px)", "", "20 15 40 20"),
            ("transform: scale(0)", "", ""),
            ("", "transform=scale(2)", "0 5 40 15"),
            ("transform: none", "transform=scale(2)", "10 10 30 15"),
            ("overflow: visible; transform: rotate(180deg)", "", "-69 15 30 20"),
            ("transform: scale(2)", "viewBox='0 0 40 20'", "0 5 40 10"),
            // The picture is not in the middle.
            ("padding-left: 20px; transform: rotate(180deg)", "", "10 15 30 20"),
            // The box is on whole pixels before that.
            ("margin: 10.3px; transform: rotate(180deg)", "", "10 15 30 20"),
        ] {
            assert_eq!(of(css, more), want, "{css} | {more}");
        }
        // Not its background, nor where anything is.
        let cmds = list("<svg width=20 height=10 /><svg width=5 height=5><rect width=5 height=5 /></svg>", "svg { background: red; transform: translate(9px) }");
        let boxes: Vec<Rect> = cmds.iter().filter_map(|c| if let PaintCmd::FillRect { rect, .. } = c { Some(*rect) } else { None }).collect();
        assert_eq!(boxes, [Rect { x: 0.0, y: 0.0, width: 20.0, height: 10.0 }, Rect { x: 0.0, y: 10.0, width: 5.0, height: 5.0 }]);
        assert_eq!(seen(&cmds), ["9 10 14 15"]);
        // A copy does not have it, and is below it.
        let page = "<svg style='transform: scale(3)'><rect id=r width=9 height=9 /></svg><svg width=9 height=9><use href=#r /></svg>";
        assert_eq!(seen(&list(page, ""))[0], "0 150 9 159");
    }

    /// `n` levels, each of which shows the next one twice.
    fn doubled(n: usize, inside: &str) -> String {
        let level = |i: usize| format!("<g id=a{i} opacity=.9><use href=#a{} /><use href=#a{} /></g>", i + 1, i + 1);
        let levels: String = (0..n).map(level).collect();
        format!("<svg width=9 height=9><defs>{levels}<g id=a{n}>{inside}</g></defs><use href=#a0 /></svg><svg><rect width=5 height=5 /></svg>")
    }

    #[test]
    fn what_is_shown_again_counts_again() {
        let rect = "<rect width=9 height=9 />";
        let count = |cmds: &[PaintCmd]| shapes_of(cmds).iter().filter(|s| s.starts_with("0 ")).count();
        assert_eq!(count(&list(&doubled(6, rect), "")), 65);
        // Each layer has its end, also when there is nothing left, and nothing follows then.
        let cmds = list(&doubled(40, rect), "");
        let (open, close) = (cmds.iter().filter(|c| matches!(c, PaintCmd::PushLayer { .. })).count(), cmds.iter().filter(|c| **c == PaintCmd::PopLayer).count());
        assert!(open == close && open > 40 && cmds.last() == Some(&PaintCmd::PopLayer), "{open} {close}");
        assert!((10_000..MAX_BYTES / ELEMENT_BYTES).contains(&count(&cmds)), "{}", count(&cmds));
        // A `d` is read each time, and so are the nodes that do not show, and all attributes that are looked through.
        let path = format!("<path d='M0 0H9V9Z{}'/>", " ".repeat(1024 * 1024 - 11));
        assert_eq!(count(&list(&doubled(5, &path), "")), 15);
        let href = format!("<use href='#r{}'/>", " ".repeat(1024 * 1024 - 2));
        assert_eq!(count(&list(&format!("<svg><defs><rect id=r width=9 height=9 /></defs></svg>{}", doubled(5, &href)), "")), 15);
        let view = format!("<svg viewBox='0 0 9 9{}'>{rect}</svg>", " ".repeat(1024 * 1024 - 7));
        assert_eq!(count(&list(&doubled(5, &view), "")), 15);
        let hidden = "<g display=none></g>x".repeat(50_000);
        let shown = count(&list(&doubled(10, &format!("{rect}{hidden}")), ""));
        assert!((100..170).contains(&shown), "{shown}");
        let names: String = (0..100_000).map(|i| format!(" a{i}")).collect();
        let shown = count(&list(&doubled(10, &format!("<rect width=9 height=9 {names} />")), ""));
        assert!((100..170).contains(&shown), "{shown}");
    }

    #[test]
    fn copies_are_only_so_deep() {
        // A chain of `<use>`: each is an element, and what it shows is the next one.
        let chain = |n: usize| {
            let uses: String = (0..n).map(|i| format!("<use id=u{i} href=#u{} opacity=.99 />", i + 1)).collect();
            shapes(&format!("<defs>{uses}<rect id=u{n} width=9 height=9 /></defs><use href=#u0 />")).len()
        };
        // With the `<svg>` and the first one there is room for 510, each with the start and the end of its layer.
        assert_eq!([chain(510), chain(511), chain(3000)], [1021, 0, 0]);
        // The same with windows, the largest step there is.
        let windows: String = (0..400).map(|i| format!("<symbol id=s{i} opacity=.99><use href=#s{} stroke=red /></symbol>", i + 1)).collect();
        assert_eq!(shapes(&format!("{windows}<use href=#s0 />")), [""; 0]);
        let nested = |n: usize| format!("{}<rect width=9 height=9 />", "<svg opacity=.99>".repeat(n));
        assert_eq!(shapes(&nested(500)).len(), 1001);
    }
}
