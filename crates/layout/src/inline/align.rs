// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! What the inline boxes give the words in them: line height, baseline and offset.

use std::collections::BTreeMap;

use starfish_dom::NodeId;
use starfish_style::{ComputedStyle, Control, LineHeight, StyledTree};

use super::run::{Piece, Word};
use super::used_line_height;
use crate::Cx;
use crate::absolute::relative_offset;
use crate::block::Laid;
use crate::boxtree::{BoxId, BoxStyleRef, BoxTree, clips, control_of, is_flex, style_of};
use crate::measure::{FontQuery, LineMetrics, TextMeasurer};

/// What a line of this style takes above its baseline, and below it. Above is the
/// ascent and half the leading, in whole pixels as browsers do.
pub(super) fn extent(style: &ComputedStyle, lm: &LineMetrics) -> (f32, f32) {
    let line_height = used_line_height(style, lm);
    let above = lm.ascent + ((line_height - lm.ascent - lm.descent) / 2.0).floor();
    (above, line_height - above)
}

/// What the fallback face takes above and below the baseline if it draws some of `word`. A given line
/// height holds for all faces.
// Not in the `Inline` of the word, which is for all the lines that box is on.
pub(super) fn fallback_extent<M: TextMeasurer>(word: &Word, cx: &Cx<M>) -> Option<(f32, f32)> {
    let Piece::Text(text) = &word.piece else {
        return None;
    };
    let style = style_of(cx.styled, word.style);
    if style.line_height != LineHeight::Normal {
        return None;
    }
    let metrics = cx.m.fallback_metrics(text, &FontQuery::of(&style))?;
    Some(extent(&style, &metrics))
}

/// What an inline box, or the container of the lines, gives the words in it.
pub(super) struct Inline {
    pub(super) node: NodeId,
    /// Whether it has a background, border or shadow.
    pub(super) is_painted: bool,
    /// What a line with it takes above its baseline and below it (CSS 2.1 §10.8.1). This and
    /// `offset` include the boxes around it.
    pub(super) above: f32,
    pub(super) below: f32,
    pub(super) ascent: f32,
    pub(super) descent: f32,
    pub(super) space: f32,
    /// How far `position: relative` moves what is in it.
    pub(super) offset: (f32, f32),
}

impl Inline {
    pub(super) fn of<M: TextMeasurer>(
        node: NodeId,
        around: Option<&Inline>,
        cb: Cb,
        cx: &Cx<M>,
    ) -> Inline {
        let style = style_of(cx.styled, BoxStyleRef::Node(node));
        let font = FontQuery::of(&style);
        let metrics = cx.m.line_metrics(&font);
        let (above, below) = extent(&style, &metrics);
        let mut inline = Inline {
            node,
            is_painted: is_painted(&style),
            above,
            below,
            ascent: metrics.ascent,
            descent: metrics.descent,
            space: cx.m.measure(" ", &font),
            offset: (0.0, 0.0),
        };
        if let Some(o) = around {
            inline.above = above.max(o.above);
            inline.below = below.max(o.below);
            let (dx, dy) = relative_offset(&style, cb.0, cb.1);
            inline.offset = (o.offset.0 + dx, o.offset.1 + dy);
        }
        inline
    }
}

fn is_painted(s: &ComputedStyle) -> bool {
    let borders = [
        s.border_top_width,
        s.border_right_width,
        s.border_bottom_width,
        s.border_left_width,
    ];
    let mut borders = borders.iter().zip(&s.border_color);
    s.background_color.a > 0
        || s.background_image.is_some()
        || s.box_shadow.is_some_and(|shadow| shadow.color.a > 0)
        || borders.any(|(width, color)| *width > 0.0 && color.a > 0)
}

/// The width of the containing block, and its height if it is known.
pub(super) type Cb = (f32, Option<f32>);

/// The container of the lines and the inline boxes in it that were met so far. They are found in the
/// document, as a box split around a block is not in the tree.
pub(super) struct Inlines {
    /// The container first.
    pub(super) all: Vec<Inline>,
    /// Where each is in `all`, by the index of its node.
    pub(super) known: BTreeMap<usize, usize>,
    pub(super) cb: Cb,
}

impl Inlines {
    pub(super) fn new<M: TextMeasurer>(container: NodeId, cb: Cb, cx: &Cx<M>) -> Inlines {
        // What is read of it is inherited, so an anonymous block has its element's.
        Inlines {
            all: vec![Inline::of(container, None, cb, cx)],
            known: BTreeMap::from([(container.index(), 0)]),
            cb,
        }
    }

    pub(super) fn find<M: TextMeasurer>(&mut self, node: NodeId, cx: &Cx<M>) -> usize {
        let mut new: Vec<NodeId> = Vec::new();
        let mut next = Some(node);
        let mut at = 0;
        while let Some(node) = next {
            if let Some(i) = self.known.get(&node.index()) {
                at = *i;
                break;
            }
            new.push(node);
            next = cx.doc.parent(node);
        }
        for node in new.into_iter().rev() {
            let inline = Inline::of(node, Some(&self.all[at]), self.cb, cx);
            at = self.all.len();
            self.all.push(inline);
            self.known.insert(node.index(), at);
        }
        at
    }

    /// The one around the box styled by `r`, an element.
    pub(super) fn around<M: TextMeasurer>(&mut self, r: BoxStyleRef, cx: &Cx<M>) -> usize {
        let parent = cx.doc.parent(r.node());
        parent.map_or(0, |p| self.find(p, cx))
    }

    /// Fill in `inline`, `space` and the `width` of a text.
    pub(super) fn size<M: TextMeasurer>(&mut self, word: &mut Word, cx: &Cx<M>) {
        if let Some(run) = word.space_before {
            let run = self.find(run.node(), cx);
            word.space = self.all[run].space;
        }
        word.inline = match &word.piece {
            // The font of a `<br>` does not count, as in Chrome.
            Piece::Atom(..) | Piece::Break(Some(_)) => self.around(word.style, cx),
            Piece::Text(_) | Piece::Break(None) => self.find(word.style.node(), cx),
        };
        if let Piece::Text(text) = &word.piece {
            let style = style_of(cx.styled, word.style);
            let space = self.all[word.inline].space;
            word.width = match text.as_str() {
                // The stops are those of the block, with its `letter-spacing`.
                "" => self.all[0].space,
                text => cx.m.measure(text, &FontQuery::of(&style)),
            };
            if style.white_space.keeps_spaces() && style.white_space.wraps() {
                let word_end = text.trim_end_matches(' ').len();
                word.hang = match word_end {
                    0 => f32::INFINITY,
                    n => space * (text.len() - n) as f32,
                };
            }
        }
    }
}

/// The baseline of an atomic box from the top of its margin box: that of its last line (CSS 2.1
/// §10.8.1), in a flex container the first one, and else the bottom.
pub(super) fn atom_baseline(tree: &BoxTree, id: BoxId, laid: Laid, styled: &StyledTree) -> f32 {
    let baseline = if is_flex(tree, id, styled) {
        laid.first
    } else {
        laid.last
    };
    let d = tree.get(id).dimensions;
    // What it cuts does not count (CSS 2.1 §10.8.1).
    let cuts = !is_flex(tree, id, styled) && clips(tree, id, styled);
    let baseline = match baseline {
        // That of a button only counts no lower than its edge (as in Chrome).
        Some(b) if cuts && control_of(tree, id, styled) == Control::Button => {
            Some(b.min(d.border_box().height))
        }
        _ => baseline.filter(|_| !cuts),
    };
    baseline.map_or(d.margin_box().height, |b| d.margin.top + b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxtree::BoxKind;
    use crate::{DefaultMeasurer, ImageSizes, Viewport};

    /// The metrics of DejaVu Sans at 16px, and of D2Coding for Hangul. Others are scaled from them.
    struct TwoFaces;
    impl TextMeasurer for TwoFaces {
        fn measure(&self, text: &str, font: &FontQuery) -> f32 {
            DefaultMeasurer.measure(text, font)
        }
        fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
            metrics(font.size / 16.0, 15.0, 0.0)
        }
        fn fallback_metrics(&self, text: &str, font: &FontQuery) -> Option<LineMetrics> {
            let is_used = text.contains('\u{ac00}');
            is_used.then(|| metrics(font.size / 16.0, 14.0, 1.0))
        }
    }

    fn metrics(scale: f32, ascent: f32, line_gap: f32) -> LineMetrics {
        LineMetrics {
            ascent: ascent * scale,
            descent: 4.0 * scale,
            line_gap: line_gap * scale,
            x_height: 0.0,
        }
    }

    /// At 16px as measured in Chrome with these faces.
    #[test]
    fn the_fallback_face_counts_in_the_lines_it_is_on() {
        // The baseline of each line, and its height.
        let cases: [(&str, &[(f32, f32)]); 9] = [
            ("a", &[(15.0, 19.0)]),
            // 14 and 5 of its own.
            ("\u{ac00}", &[(15.0, 20.0)]),
            ("a <b>b\u{ac00}</b>", &[(15.0, 20.0)]),
            // Not in the other lines of the same text.
            (
                "<b>a\n\u{ac00}\nb</b>",
                &[(15.0, 19.0), (15.0, 20.0), (15.0, 19.0)],
            ),
            // Its half leading is 1 px here: 29 and 9.
            ("a <b style=font-size:32px>\u{ac00}</b>", &[(30.0, 39.0)]),
            // The line height of its own element is what matters.
            ("<b style=line-height:19px>\u{ac00}</b>", &[(15.0, 19.0)]),
            ("<b style=line-height:1>\u{ac00}</b>", &[(15.0, 19.0)]),
            ("<p style=line-height:2px>\u{ac00}</p>", &[(6.0, 2.0)]),
            (
                "<p style=line-height:2px>a<b style=line-height:normal>\u{ac00}</b></p>",
                &[(15.0, 20.0)],
            ),
        ];
        for (html, want) in cases {
            let doc = starfish_html::parse(&format!("<body>{html}</body>"));
            let css = "body{font-size:16px;white-space:pre}";
            let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
            let (viewport, images) = (Viewport::from_width(400.0), ImageSizes::new());
            let tree = crate::layout(&doc, &styled, viewport, &images, &TwoFaces);
            let boxes = tree.preorder().into_iter().map(|id| tree.get(id));
            let lines = boxes.filter(|b| b.kind == BoxKind::LineBox);
            let got: Vec<_> = lines
                .map(|b| (b.baseline, b.dimensions.content.height))
                .collect();
            assert_eq!(got, want, "{html}");
        }
    }
}
