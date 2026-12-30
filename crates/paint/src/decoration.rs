// Ported from starfish-rs crates/paint/src/decoration.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// As in Chrome, but not there: translucent lines of nested boxes are all drawn, also if they are the same,
// the line through the text goes by the pixel on which the text starts, and `is_crossed` has more than ideographs.
//! The lines of text decorations.

use std::collections::BTreeMap;

use starfish_font::{FaceId, FontDb, FontSpec, MAX_FONT_PX, PathSeg};
use starfish_layout::{BoxId, BoxKind, BoxTree, Rect};
use starfish_style::{ComputedStyle, TextDecorationLine};

use crate::display::{PaintCmd, faded};
use crate::font_of;
use crate::raster::round_half_up;

/// The lines drawn before the text, and the one drawn over it.
pub(crate) const UNDER_TEXT: [TextDecorationLine; 2] = [TextDecorationLine::UNDERLINE, TextDecorationLine::OVERLINE];
pub(crate) const OVER_TEXT: [TextDecorationLine; 1] = [TextDecorationLine::LINE_THROUGH];

/// How many rects a page has for its lines before it has only those of the innermost elements.
// shortcut: with more, a word has the lines of the innermost element that decorates it, without those of
// the others, as up to 32 of them around each word would fill the memory; raise it if a page needs it.
const MAX_RECTS: usize = 1 << 21;

/// How many segments of the glyphs of the page's own faces are looked at for the gaps in lines: 2 seconds. The lines go on
/// below the letters after that. A letter of a real font that reaches a line has some 40.
const MAX_SEGMENTS: usize = 40_000_000;

pub(crate) struct Decorations<'a> {
    tree: &'a BoxTree,
    fonts: &'a FontDb,
    /// (width, height)
    canvas: (f32, f32),
    /// By box index: whether the text of the same element goes on before the word, and after it.
    goes_on: Vec<(bool, bool)>,
    /// `None` for a glyph without an outline.
    shapes: BTreeMap<Key, Option<Shape>>,
    /// How many rects the page may still have before only the innermost elements draw.
    rects_left: usize,
    segments_left: usize,
}

/// The face, whether it is italic, and the glyph.
type Key = (FaceId, bool, u16);

/// The outline of a glyph in font units, with y up.
struct Shape {
    segments: Vec<PathSeg>,
    /// Px per unit, for a font size of 1 px.
    scale: f32,
    /// `FontDb::glyph_box` for that size.
    area: [f32; 4],
}

/// A glyph of a word that a line may have to leave out.
struct Placed {
    key: Key,
    x: f32,
    up: f32,
}

impl<'a> Decorations<'a> {
    pub fn new(tree: &'a BoxTree, fonts: &'a FontDb, canvas: (f32, f32)) -> Decorations<'a> {
        let mut goes_on = vec![(false, false); tree.len()];
        for line in tree.preorder().into_iter().map(|id| tree.get(id)).filter(|b| b.kind == BoxKind::LineBox) {
            for pair in line.children.windows(2) {
                let (a, b) = (tree.get(pair[0]), tree.get(pair[1]));
                let is_text = a.kind == BoxKind::TextRun && b.kind == BoxKind::TextRun;
                if is_text && a.style == b.style {
                    goes_on[pair[0].index()].1 = true;
                    goes_on[pair[1].index()].0 = true;
                }
            }
        }
        Decorations { tree, fonts, canvas, goes_on, shapes: BTreeMap::new(), rects_left: MAX_RECTS, segments_left: MAX_SEGMENTS }
    }

    /// Draws `lines` of every element that decorates the word `id`, the outermost first. `opacity` is
    /// that of the inline elements around the word.
    pub fn draw(
        &mut self,
        id: BoxId,
        style: &ComputedStyle,
        opacity: f32,
        lines: &[TextDecorationLine],
        out: &mut Vec<PaintCmd>,
    ) {
        let Some(decorations) = style.decorations.as_deref() else { return };
        let b = self.tree.get(id);
        let content = b.dimensions.content;
        let font = font_of(style, self.fonts);
        let ascent_at = |size: f32| self.fonts.line_metrics(&FontSpec { size, ..font }).ascent;
        let ascent = ascent_at(font.size);
        // Words of one text meet on a whole pixel, so that there is no seam.
        let (before, after) = self.goes_on[id.index()];
        let start = if before { round_half_up(content.x) } else { content.x };
        let mut glyphs = None;
        let first = if self.rects_left == 0 { decorations.len().saturating_sub(1) } else { 0 };
        let rects_before = out.len();
        for (i, d) in decorations.iter().enumerate().skip(first) {
            let color = faded(d.color, opacity);
            let trail = if i < b.trail_decorations { b.trail } else { 0.0 };
            let end = content.x + (content.width + trail);
            let end = if after { round_half_up(end) } else { end };
            let t = (d.font_size / 10.0).max(1.0);
            let height = t.floor();
            for &line in lines.iter().filter(|l| d.line.contains(**l)) {
                let y = match line {
                    TextDecorationLine::UNDERLINE => ascent + (t / 2.0).ceil(),
                    TextDecorationLine::OVERLINE => -height,
                    _ => 2.0 * ascent_at(d.font_size) / 3.0 - t / 2.0,
                };
                let y = round_half_up(content.y) + round_half_up(y);
                if color.a == 0 || y >= self.canvas.1 || y + height < 0.0 {
                    continue;
                }
                // The same line of an inner element is painted over it.
                let is_hidden = decorations.iter().enumerate().skip(i + 1).any(|(j, inner)| {
                    let goes_as_far = i >= b.trail_decorations || j < b.trail_decorations;
                    let is_opaque = faded(inner.color, opacity).a == 255;
                    inner.line.contains(line) && inner.font_size == d.font_size && is_opaque && goes_as_far
                });
                if is_hidden {
                    continue;
                }
                let mut from = start;
                let canvas_right = self.canvas.0;
                let mut draw = |from: f32, to: f32| {
                    if from < to && to > 0.0 && from < canvas_right {
                        let rect = Rect { x: from, y, width: to - from, height };
                        out.push(PaintCmd::FillRect { rect, color });
                    }
                };
                if line != TextDecorationLine::LINE_THROUGH {
                    let text = b.text.as_deref().unwrap_or("");
                    let glyphs = glyphs.get_or_insert_with(|| place(self.fonts, text, &font, content.x));
                    let baseline = content.y + ascent;
                    let band = (baseline - (y + height), baseline - y);
                    for (left, right) in self.ink(glyphs, font.size, band, t.min(13.0)) {
                        draw(from, left.min(end));
                        from = from.max(right);
                    }
                }
                draw(from, end);
            }
        }
        self.rects_left = self.rects_left.saturating_sub(out.len() - rects_before);
    }

    /// From where to where the glyphs reach inside `band`, which is from its bottom to its top above
    /// the baseline, with `by` more at both sides. From left to right, without those off the page.
    fn ink(&mut self, glyphs: &[Placed], size: f32, (bottom, top): (f32, f32), by: f32) -> Vec<(f32, f32)> {
        let size = size.min(MAX_FONT_PX);
        let mut out = Vec::new();
        for g in glyphs {
            let shape = self.shapes.entry(g.key).or_insert_with(|| Shape::new(self.fonts, g.key));
            let Some(shape) = shape else { continue };
            if g.x + shape.area[2] * size + by <= 0.0 || g.x + shape.area[0] * size - by >= self.canvas.0 {
                continue;
            }
            let left = if matches!(g.key.0, FaceId::Page(_)) { &mut self.segments_left } else { &mut { usize::MAX } };
            if let Some((left, right)) = shape.crossing(size, bottom - g.up, top - g.up, left) {
                out.push((g.x + left - by, g.x + right + by));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

/// The glyphs of `text` from `x` on.
fn place(fonts: &FontDb, text: &str, font: &FontSpec, mut x: f32) -> Vec<Placed> {
    let mut out = Vec::new();
    for g in fonts.shape(text, font) {
        let c = text.get(g.cluster..).and_then(|t| t.chars().next());
        if !c.is_some_and(is_crossed) {
            out.push(Placed { key: (g.face, font.italic, g.glyph_id), x: x + g.x_offset, up: g.y_offset });
        }
        x += g.x_advance;
    }
    out
}

/// Whether underlines and overlines go on across the character: CJK, `/`, `\`, `_` and some symbols.
/// Measured in Chrome 159.
// shortcut: of the symbols, those that reach a line in DejaVu Sans; measure again for another font.
fn is_crossed(c: char) -> bool {
    matches!(c,
        '/' | '\\' | '_' | '\u{1100}'..='\u{11ff}' | '\u{2017}' | '\u{2020}'..='\u{2021}' | '\u{2051}' | '\u{2423}'
        | '\u{25a0}'..='\u{25a2}' | '\u{25b2}'..='\u{25c7}' | '\u{25c9}' | '\u{25cb}'..='\u{25cc}'
        | '\u{25ce}'..='\u{25d3}' | '\u{25e2}'..='\u{25e5}' | '\u{25ef}' | '\u{2614}' | '\u{2640}'..='\u{266b}'
        | '\u{26a7}' | '\u{2b1a}' | '\u{2e80}'..='\u{9fff}' | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}'
        | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{1f0cf}' | '\u{1f311}'..='\u{1f643}'
        | '\u{20000}'..='\u{2ffff}')
}

impl Shape {
    fn new(fonts: &FontDb, (face, italic, glyph): Key) -> Option<Shape> {
        let (segments, scale) = fonts.glyph_outline(face, italic, glyph, 1.0)?;
        Some(Shape { segments, scale, area: fonts.glyph_box(face, italic, glyph, 1.0)? })
    }

    /// From where to where the outline is between the heights `bottom` and `top`, all in px. `None` without so many
    /// segments `left`.
    fn crossing(&self, size: f32, bottom: f32, top: f32, left: &mut usize) -> Option<(f32, f32)> {
        if self.area[3] * size <= bottom || self.area[1] * size >= top {
            return None;
        }
        *left = left.checked_sub(self.segments.len())?;
        let scale = size * self.scale;
        let mut reach: Option<(f32, f32)> = None;
        let mut line = |a: (f32, f32), b: (f32, f32)| {
            let (a, b) = if a.1 <= b.1 { (a, b) } else { (b, a) };
            if b.1 <= bottom || a.1 >= top {
                return;
            }
            let at = |y: f32| a.0 + (b.0 - a.0) * ((y.clamp(a.1, b.1) - a.1) / (b.1 - a.1));
            for x in if b.1 > a.1 { [at(bottom), at(top)] } else { [a.0, b.0] } {
                let (left, right) = reach.unwrap_or((x, x));
                reach = Some((left.min(x), right.max(x)));
            }
        };
        let px = |x: f32, y: f32| (x * scale, y * scale);
        let mix = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let (mut first, mut last) = ((0.0, 0.0), (0.0, 0.0));
        for segment in &self.segments {
            match *segment {
                PathSeg::MoveTo { x, y } => {
                    last = px(x, y);
                    first = last;
                }
                PathSeg::LineTo { x, y } => {
                    line(last, px(x, y));
                    last = px(x, y);
                }
                PathSeg::QuadTo { x1, y1, x, y } => {
                    // As 8 lines.
                    let (start, bend, end) = (last, px(x1, y1), px(x, y));
                    for i in 1..=8 {
                        let t = i as f32 / 8.0;
                        let next = mix(mix(start, bend, t), mix(bend, end, t), t);
                        line(last, next);
                        last = next;
                    }
                }
                PathSeg::Close => {
                    line(last, first);
                    last = first;
                }
            }
        }
        reach
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page};
    use crate::{ImageStore, build_display_list};
    use starfish_style::Rgba;

    const CSS: &str = "body,p{margin:0} i{font-style:normal}";

    /// The rects and texts of a page: `x..right y+height #blue` and the text. They are of no box, as none has a color.
    fn drawn_on(canvas: (f32, f32), html: &str) -> String {
        drawn_with(&fonts(), canvas, html)
    }

    fn drawn_with(fonts: &FontDb, canvas: (f32, f32), html: &str) -> String {
        let (doc, styled, tree) = page(html, CSS, 800.0, fonts);
        let cmds = build_display_list(&tree, &doc, &styled, fonts, &ImageStore::new(), canvas);
        let name = |cmd: &PaintCmd| match cmd {
            PaintCmd::FillRect { rect: r, color } => {
                let Rgba { b, a, .. } = *color;
                let color = if a == 255 { format!("#{b}") } else { format!("#{b}/{a}") };
                format!("{:.1}..{:.1} {}+{} {color}", r.x, r.x + r.width, r.y, r.height)
            }
            PaintCmd::GlyphRun { text, .. } => text.clone(),
            _ => "?".to_string(),
        };
        cmds.iter().map(name).collect::<Vec<_>>().join(", ")
    }

    fn drawn(html: &str) -> String {
        drawn_on((800.0, 600.0), html)
    }

    #[test]
    fn underlines_and_overlines_leave_out_the_ink() {
        // "g", "p" and "j" reach below the baseline. The last "a" starts at the end of its gap.
        let expected = "0.0..10.1 16+1 #0, 19.8..29.6 16+1 #0, 34.3..48.9 16+1 #0, 54.2..64.0 16+1 #0, agapaja";
        assert_eq!(drawn("<p><u>agapaja</u>"), expected);
        assert_eq!(drawn("<p><s>gap</s>"), "gap, 0.0..30.1 9+1 #0");
        // The accent reaches into the overline of a small font only.
        let over = |size: u32| {
            drawn(&format!("<p style='margin-top:9px;font-size:{size}px;text-decoration:overline'>H\u{c9}"))
                .matches('+')
                .count()
        };
        assert_eq!([over(10), over(16)], [2, 1]);
    }

    #[test]
    fn the_gaps_of_bold_letters_are_wider() {
        let read = |path: &str| std::fs::read(path).unwrap();
        let bold = read(starfish_font::DEFAULT_BOLD_PATH);
        let fonts = FontDb::from_bytes(read(starfish_font::DEFAULT_REGULAR_PATH), Some(bold)).unwrap();
        let drawn = drawn_with(&fonts, (800.0, 600.0), "<p><u>|<b>|</b></u>");
        assert_eq!(drawn, "0.0..0.4 16+1 #0, 5.0..5.4 16+1 #0, |, 5.4..5.8 16+1 #0, 10.8..11.2 16+1 #0, |");
    }

    #[test]
    fn the_gaps_of_an_italic_letter_are_where_it_leans() {
        assert_eq!(drawn("<p><u>a|a</u>"), "0.0..10.2 16+1 #0, 14.8..25.0 16+1 #0, a|a");
        // The line is below the baseline, where the bar goes to the left. The same letter can be upright, too.
        let html = "<p><u>a|a <em style='font-style:italic'>a|a</em></u>";
        // Chrome's gap is some 0.2 px narrower.
        let italic = "30.1..39.8 16+1 #0, 44.6..55.1 16+1 #0, a|a";
        assert_eq!(drawn(html), format!("0.0..10.2 16+1 #0, 14.8..30.1 16+1 #0, a|a, {italic}"));
    }

    #[test]
    fn lines_go_on_below_letters_of_another_face() {
        let read = |path: &str| std::fs::read(path).unwrap();
        let mono = FontDb::from_bytes(read(starfish_font::DEFAULT_MONO_PATH), None).unwrap();
        let fonts = mono.with_fallback(read(starfish_font::DEFAULT_REGULAR_PATH)).unwrap();
        // The final kaf reaches below the baseline, as the "g" does.
        let line = drawn_with(&fonts, (800.0, 600.0), "<p><u>a\u{5da}g\u{5d0}</u>");
        assert_eq!(line, "0.0..13.7 16+1 #0, 18.4..18.6 16+1 #0, 27.8..38.6 16+1 #0, a\u{5da}g\u{5d0}");
    }

    #[test]
    fn letter_spacing_is_under_the_line() {
        assert_eq!(drawn("<p style='letter-spacing:3px'><u>aa</u>"), "0.0..25.6 16+1 #0, aa");
        assert_eq!(drawn("<p style='letter-spacing:-3px'><u>a|a</u>"), "0.0..7.2 16+1 #0, 11.8..16.0 16+1 #0, a|a");
    }

    #[test]
    fn the_gaps_of_a_letter_and_its_mark_join() {
        // The mark reaches further to the left than the bar, and less far to the right than the "g".
        assert_eq!(drawn("<p><u>a|\u{327}a</u>"), "0.0..7.9 16+1 #0, 14.8..25.0 16+1 #0, a|\u{327}a");
        assert_eq!(drawn("<p><u>ag\u{327}a</u>"), "0.0..10.1 16+1 #0, 19.8..29.8 16+1 #0, ag\u{327}a");
    }

    #[test]
    fn lines_go_on_across_some_characters() {
        assert_eq!(drawn("<p><u>a/a\\_a</u>").matches('+').count(), 1);
        assert_eq!(drawn("<p><u>a\u{2017}a</u>").matches('+').count(), 1);
        assert_eq!(drawn("<p><u>\u{2020}\u{25cf}</u>").matches('+').count(), 1);
        // The font has neither character: both are the same box.
        assert_eq!(drawn("<p><u>a\u{4e2d}a</u>"), "0.0..29.2 16+1 #0, a\u{4e2d}a");
        // One that is not drawn.
        assert_eq!(drawn("<p><u>a\u{e000}a</u>"), "0.0..19.6 16+1 #0, a\u{e000}a");
    }

    #[test]
    fn a_line_is_of_the_element_that_declares_it() {
        // Its color and thickness; the outer one first. The word stands on the line of the larger text.
        let html = "<p><u style='font-size:30px'>a <s style='font-size:16px;color:#0000c8'>b</s></u>";
        assert_eq!(drawn(html), "0.0..27.9 30+3 #0, a, 27.9..38.1 30+3 #0, b, 27.9..38.1 22+1 #200");
        // In the other direction. The line is where a font of its element's size has it.
        let html = "<p><s style='color:#0000c8'>a <b style='font-size:30px;font-weight:400'>b</b></s>";
        assert_eq!(drawn(html), "a, 0.0..14.9 22+1 #200, b, 14.9..33.9 9+1 #200");
    }

    #[test]
    fn spaces_have_the_lines_of_the_elements_around_them() {
        // Not those at the end of a line of text, and only the underline goes on after "c".
        let expected = "0.0..14.9 16+1 #0, a, 14.9..30.0 16+1 #0, b, 14.9..30.0 9+1 #0, 30.0..44.0 16+1 #0, c, \
                        30.0..38.9 9+1 #0, 44.0..54.2 16+1 #0, d, e";
        assert_eq!(drawn("<p><u>a <s>b c</s> d</u> e"), expected);
        assert_eq!(drawn("<p><u>a<br>b </u>"), "0.0..9.8 16+1 #0, a, 0.0..10.2 35+1 #0, b");
    }

    #[test]
    fn words_of_a_text_meet_on_a_whole_pixel() {
        // Not those of two texts: "a" ends at 14.9.
        assert_eq!(drawn("<p><u>a b</u>"), "0.0..15.0 16+1 #0, a, 15.0..25.0 16+1 #0, b");
        assert_eq!(drawn("<p><u>a <i>b</i></u>"), "0.0..14.9 16+1 #0, a, 14.9..25.0 16+1 #0, b");
    }

    #[test]
    fn blocks_take_the_lines_but_not_floats_and_atomic_boxes() {
        let html = "<div style='text-decoration:underline'>a<p>b</p><p style='float:left'>c</p>\
                    <b style='display:inline-block'>d</b><b style='position:absolute'>e</b></div>";
        assert_eq!(drawn(html), "c, 0.0..9.8 16+1 #0, a, 0.0..10.2 35+1 #0, b, d, e");
    }

    #[test]
    fn lines_go_with_translucent_and_moved_words() {
        let html = |css: &str| drawn(&format!("<p><u>a <i style='{css}'>b</i></u>"));
        assert_eq!(html("opacity:.5"), "0.0..14.9 16+1 #0, a, 14.9..25.0 16+1 #0/128, b");
        assert_eq!(html("position:relative;top:5px"), "0.0..14.9 16+1 #0, a, 14.9..25.0 21+1 #0, b");
        assert_eq!(drawn("<p><u style='color:transparent'>a</u>"), "a");
    }

    #[test]
    fn a_line_is_at_least_a_pixel_high() {
        assert_eq!(drawn("<p style='font-size:5px'><s>a</s>"), "a, 0.0..3.1 3+1 #0");
    }

    #[test]
    fn a_line_that_an_inner_one_covers_is_left_out() {
        let html = |outer: &str, inner: &str| {
            let cmds = drawn(&format!("<p><u style='{outer}'>a<u style='{inner}'>b </u>c</u>"));
            cmds.split(", ").filter(|c| c.starts_with("9.8..")).map(|c| c.to_string()).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(html("", ""), "9.8..25.0 16+1 #0");
        assert_eq!(html("color:#0000c8", "color:#000"), "9.8..25.0 16+1 #0");
        assert_eq!(html("color:#0000c880", "color:#000"), "9.8..25.0 16+1 #0");
        assert_eq!(html("opacity:.5", "").matches("16+1").count(), 2);
        assert_eq!(html("font-size:16px", "font-size:15px").matches("16+1").count(), 2);
        assert_eq!(html("text-decoration:underline line-through", "").matches("16+1").count(), 1);
        assert_eq!(html("", "text-decoration:overline").matches("16+1").count(), 1);
        // Both show.
        let half = "color:#0000c880";
        assert_eq!(html(half, half), "9.8..25.0 16+1 #200/128, 9.8..25.0 16+1 #200/128");
        // The outer one goes on over the space.
        let expected = "0.0..14.9 16+1 #0, 0.0..9.8 16+1 #0, a, 14.9..25.0 16+1 #0, b";
        assert_eq!(drawn("<p><u><u>a</u> b</u>"), expected);
    }

    #[test]
    fn heights_are_rounded_to_whole_pixels() {
        let at = |top: f32| {
            drawn(&format!("<p style='margin-top:{top}px;text-decoration:underline overline line-through'>a"))
        };
        assert_eq!(at(4.25), "0.0..9.8 20+1 #0, 0.0..9.8 3+1 #0, a, 0.0..9.8 13+1 #0");
        assert_eq!(at(4.5), "0.0..9.8 21+1 #0, 0.0..9.8 4+1 #0, a, 0.0..9.8 14+1 #0");
        // The two are rounded apart: 4.4 and 9.2, not 13.6.
        assert_eq!(at(4.4), at(4.25));
    }

    #[test]
    fn nothing_is_drawn_off_the_page() {
        let html = |x: i32, y: i32, text: &str| {
            drawn_on((60.0, 60.0), &format!("<p style='margin:{y}px 0 0 {x}px;text-decoration:underline'>{text}"))
        };
        assert_eq!(html(0, -40, "a"), "a");
        assert_eq!(html(0, 60, "a"), "a");
        assert_eq!(html(-10, 0, "a"), "a");
        assert_eq!(html(60, 0, "a"), "a");
        // What is on it is where it was: the first gap ends at 19.8, and the letters are 20.0 wide.
        let lefts = |s: String| s.split(", ").filter_map(|p| p.split_once("..")).map(|p| p.0.to_string()).collect::<Vec<_>>();
        assert_eq!(lefts(html(-35, 0, &"ag".repeat(9))), ["4.8", "24.7", "44.7"]);
    }

    #[test]
    fn gaps_are_no_larger_than_the_largest_glyphs() {
        let gap = |size: u32| {
            let html = format!("<p style='font-size:{size}px'><u>g</u>");
            drawn_on((9e9, 9e9), &html).split_whitespace().next().unwrap().to_string()
        };
        assert_eq!([gap(4096), gap(9000)], ["0.0..483.0", "0.0..483.0"]);
    }

    #[test]
    fn a_page_with_many_rects_has_only_the_innermost_lines() {
        let fonts = fonts();
        let html = "<p><s style='color:#0000c880'><u style='color:#00000080'>a a a</u></s>";
        let (_, styled, tree) = page(html, CSS, 800.0, &fonts);
        let mut decorations = Decorations::new(&tree, &fonts, (800.0, 600.0));
        decorations.rects_left = 2;
        let mut counts = Vec::new();
        for id in tree.preorder().into_iter().filter(|id| tree.get(*id).kind == BoxKind::TextRun) {
            let mut out = Vec::new();
            let style = styled.get(tree.get(id).style.node()).unwrap();
            decorations.draw(id, style, 1.0, &UNDER_TEXT, &mut out);
            decorations.draw(id, style, 1.0, &OVER_TEXT, &mut out);
            counts.push(out.len());
        }
        assert_eq!(counts, [2, 1, 1]);
    }

    #[test]
    fn letters_of_the_system_have_gaps_in_any_case() {
        let fonts = fonts();
        let (_, _, tree) = page("<p><u>g</u>", CSS, 800.0, &fonts);
        let mut decorations = Decorations::new(&tree, &fonts, (800.0, 600.0));
        decorations.segments_left = 0;
        let glyphs = place(&fonts, "g", &crate::tests::plain(16.0), 0.0);
        assert_eq!(decorations.ink(&glyphs, 16.0, (-3.0, -2.0), 1.0).len(), 1);
    }

    #[test]
    fn gaps_go_by_where_the_text_is_between_pixels() {
        // The line is on a whole pixel, and the "g" reaches further below it or less.
        let at = |top: f32| drawn(&format!("<p style='margin-top:{top}px;font-size:10px'><u>aga</u>"));
        assert_eq!(at(9.4), "0.0..6.3 19+1 #0, 12.4..18.6 19+1 #0, aga");
        assert_eq!(at(9.6), "0.0..6.3 20+1 #0, 11.9..18.6 20+1 #0, aga");
    }

    // From the same file.

    #[test]
    fn where_a_glyph_crosses() {
        let segments = vec![
            PathSeg::MoveTo { x: 10.0, y: 0.0 },
            PathSeg::LineTo { x: 20.0, y: 10.0 },
            PathSeg::QuadTo { x1: 30.0, y1: 20.0, x: 20.0, y: 20.0 },
            PathSeg::LineTo { x: 10.0, y: 20.0 },
            PathSeg::Close,
        ];
        let shape = Shape { segments, scale: 1.0, area: [10.0, 0.0, 30.0, 20.0] };
        let mut left = 15;
        assert_eq!(shape.crossing(1.0, 4.0, 8.0, &mut left), Some((10.0, 18.0)));
        assert_eq!(shape.crossing(1.0, 21.0, 25.0, &mut left), None);
        assert_eq!(shape.crossing(2.0, 8.0, 16.0, &mut left), Some((20.0, 36.0)));
        let (l, r) = shape.crossing(1.0, 12.0, 18.0, &mut left).unwrap();
        assert!(l == 10.0 && (23.0..26.0).contains(&r), "{l} {r}");
        // Each of the three that reach the line took its five segments.
        assert_eq!((left, shape.crossing(1.0, 4.0, 8.0, &mut 4)), (0, None));
    }
}
