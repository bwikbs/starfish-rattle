// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! What the inline boxes give the words in them: line height, baseline and offset.

use std::collections::BTreeMap;

use starfish_dom::{Mode, NodeId};
use starfish_style::{ComputedStyle, Control, Length, LineHeight, StyledTree, VerticalAlign};

use super::place::MAX_FRAGMENTS;
use super::run::{Piece, Word};
use super::used_line_height;
use crate::Cx;
use crate::absolute::relative_offset;
use crate::block::Laid;
use crate::boxtree::{BoxId, BoxStyleRef, BoxTree, clips, control_of, holds_items, style_of};
use crate::measure::{FontQuery, LineMetrics, TextMeasurer};
use crate::sizes::{cut, nearest, resolve_or_zero};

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
    /// Whether it has a background, border or shadow, or is one of the `BoxTree::holders`.
    pub(super) has_box: bool,
    /// What it takes above its baseline and below it without what is in it (CSS 2.1 §10.8.1). In quirks
    /// mode only where it has text or `edges`.
    above: f32,
    below: f32,
    /// Whether it has a border or padding on its left, and on its right.
    edges: [bool; 2],
    pub(super) ascent: f32,
    pub(super) descent: f32,
    x_height: f32,
    font_size: f32,
    line_height: LineHeight,
    pub(super) space: f32,
    /// How far `position: relative` moves what is in it, with that of the boxes around it.
    pub(super) offset: (f32, f32),
    /// The one around it.
    parent: usize,
    /// What `top` and `bottom` in it are of: the nearest one with such a value of its own, from itself
    /// on, or the container.
    group: usize,
    align: Align,
    /// What it takes on the line that is being filled.
    room: Room,
    /// How far its baseline is above that of the line that is being ended or placed, and 0 in between.
    pub(super) rise: f32,
}

/// The height of an `x` as Chrome has it for the faces of DejaVu: it is hinted if it is upright, so
/// that the round letters, which are higher than an `x`, reach up to a whole pixel.
// shortcut: Chrome does not hint the `x` of most other fonts, and has fractions above 52 px, too; let
// the font tell if a page is off by the half pixel that this can make.
fn hinted(x_height: f32, style: &ComputedStyle) -> f32 {
    let round = x_height * (1147.0 / 1120.0);
    match style.font_size {
        _ if style.italic => x_height,
        8.0..38.2 => (round + 0.625).floor(),
        38.2..52.45 => (round - 0.375).floor(),
        _ => x_height,
    }
}

/// Where `vertical-align` has a box in the one around it.
#[derive(Clone, Copy)]
enum Align {
    /// The baseline this far above that of the box around it.
    Up(f32),
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
}

impl Align {
    /// `metrics` are those of the font of `style`.
    fn of(style: &ComputedStyle, around: &Inline, metrics: impl Fn() -> LineMetrics) -> Align {
        match style.vertical_align {
            VerticalAlign::Baseline => Align::Up(0.0),
            // As in Chrome.
            VerticalAlign::Sub => Align::Up(-cut(around.font_size / 5.0 + 1.0)),
            VerticalAlign::Super => Align::Up(cut(around.font_size / 3.0 + 1.0)),
            VerticalAlign::TextTop => Align::TextTop,
            VerticalAlign::TextBottom => Align::TextBottom,
            VerticalAlign::Middle => Align::Middle,
            VerticalAlign::Top => Align::Top,
            VerticalAlign::Bottom => Align::Bottom,
            // A percentage is of the line height of the box itself.
            VerticalAlign::Length(length) => {
                let basis = match length.has_percent() {
                    true => used_line_height(style, &metrics()),
                    false => 0.0,
                };
                Align::Up(resolve_or_zero(length, basis))
            }
        }
    }

    /// How far the baseline of a box that takes `above` and `below` is above that of the box `around`
    /// it. None for `top` and `bottom`.
    fn rise(self, around: &Inline, above: f32, below: f32) -> Option<f32> {
        match self {
            Align::Up(rise) => Some(rise),
            Align::TextTop => Some(around.ascent - above),
            Align::TextBottom => Some(below - around.descent),
            Align::Middle => Some(nearest(around.x_height / 2.0) - cut((above - below) / 2.0)),
            Align::Top | Align::Bottom => None,
        }
    }
}

/// What a box takes on a line, from its baseline, with what is in it.
#[derive(Clone, Copy)]
struct Room {
    /// The line, by `Inlines::line`. On another one the rest is worth nothing.
    line: usize,
    above: f32,
    below: f32,
    /// The highest box that `vertical-align: top` or `bottom` has at its top or bottom, the first of
    /// them, and whether that is the bottom.
    tallest: f32,
    is_bottom: bool,
    /// The `Inlines::trial` that changed it last.
    trial: usize,
}

/// Nothing that counts for the height, which 0 does.
const NOTHING: f32 = f32::NEG_INFINITY;

impl Room {
    fn is_bare(self) -> bool {
        self.above == NOTHING && self.tallest == 0.0
    }

    /// Above and below, where the tallest one is over the end that it is not at.
    fn whole(mut self) -> (f32, f32) {
        if self.above == NOTHING {
            (self.above, self.below) = (0.0, 0.0);
        }
        if self.tallest <= self.above + self.below {
            (self.above, self.below)
        } else if self.is_bottom {
            (self.tallest - self.below, self.below)
        } else {
            (self.above, self.tallest - self.above)
        }
    }
}

impl Inline {
    pub(super) fn of<M: TextMeasurer>(
        node: NodeId,
        around: Option<(usize, &Inline)>,
        cb: Cb,
        cx: &Cx<M>,
    ) -> Inline {
        let style = style_of(cx.styled, BoxStyleRef::Node(node));
        let font = FontQuery::of(&style);
        let metrics = cx.m.line_metrics(&font);
        let (above, below) = extent(&style, &metrics);
        let has_edge =
            |border: f32, padding: Length| border > 0.0 || resolve_or_zero(padding, cb.0) > 0.0;
        let mut inline = Inline {
            node,
            has_box: is_painted(&style) || cx.holders.contains(&node.index()),
            above,
            below,
            edges: [
                has_edge(style.border_left_width, style.padding_left),
                has_edge(style.border_right_width, style.padding_right),
            ],
            ascent: metrics.ascent,
            descent: metrics.descent,
            x_height: hinted(metrics.x_height, &style),
            font_size: style.font_size,
            line_height: style.line_height,
            space: cx.m.measure(" ", &font),
            offset: (0.0, 0.0),
            parent: 0,
            group: 0,
            align: Align::Up(0.0),
            room: Room {
                line: 0,
                above,
                below,
                tallest: 0.0,
                is_bottom: false,
                trial: 0,
            },
            rise: 0.0,
        };
        if let Some((parent, o)) = around {
            (inline.parent, inline.group) = (parent, o.group);
            inline.align = Align::of(&style, o, || metrics);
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
        || s.box_shadow.as_ref().is_some_and(|shadow| shadow.color.a > 0)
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
    /// Not in standards mode: a box takes nothing by itself. The container does if it is a list item,
    /// on most lines.
    is_quirky: bool,
    pub(super) is_item: bool,
    /// The number of the line that is being filled, from 1 on, and those of `all` that are on it, each
    /// after the one around it.
    line: usize,
    on: Vec<usize>,
    /// How many that have a box were off the baseline of their line.
    raised: usize,
    /// What each `room` was that changed since `keep` or `undo`, and the number of calls of `keep`.
    log: Vec<(usize, Room)>,
    trial: usize,
}

impl Inlines {
    pub(super) fn new<M: TextMeasurer>(container: NodeId, cb: Cb, cx: &Cx<M>) -> Inlines {
        // What is read of it is inherited, so an anonymous block has its element's.
        Inlines {
            all: vec![Inline::of(container, None, cb, cx)],
            known: BTreeMap::from([(container.index(), 0)]),
            cb,
            is_quirky: cx.doc.mode != Mode::Standards,
            is_item: false,
            line: 0,
            on: Vec::new(),
            raised: 0,
            log: Vec::new(),
            trial: 1,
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
            let mut inline = Inline::of(node, Some((at, &self.all[at])), self.cb, cx);
            at = self.all.len();
            if let Align::Top | Align::Bottom = inline.align {
                inline.group = at;
            }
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
                // It has it from the longer word that it is a part of.
                _ if word.at_end.is_some() => word.width,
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

/// Where the inline boxes are on a line. What a box takes only grows while the line is filled, and with
/// it what those around it take, whatever `vertical-align` it has.
impl Inlines {
    /// Whether an inline box around both `a` and `b`, with the line height of the container, is.
    fn is_open(&self, mut a: usize, mut b: usize) -> bool {
        // One is after those around it.
        while a != b {
            match a > b {
                true => a = self.all[a].parent,
                false => b = self.all[b].parent,
            }
        }
        a != 0 && self.all[a].line_height == self.all[0].line_height
    }

    /// Begin a line, which has the container on it. `around`: the `Word::inline` of the words before and
    /// after the start.
    pub(super) fn start_line(&mut self, around: Option<[usize; 2]>) {
        self.line += 1;
        for i in self.on.drain(..) {
            self.all[i].rise = 0.0;
        }
        self.put(0);
        // Measured in Chrome: not where such a box goes on from the line before.
        if self.is_item && !around.is_some_and(|[a, b]| self.is_open(a, b)) {
            self.put_text(0);
        }
        self.keep();
    }

    /// Whether nothing in the box `i`, which is on the line, counts for the height yet.
    pub(super) fn is_bare(&self, i: usize) -> bool {
        self.all[i].room.is_bare()
    }

    /// Have the font of `i` count, as with a text in it. In standards mode it does with `put`.
    pub(super) fn put_text(&mut self, i: usize) {
        if self.is_quirky {
            self.put(i);
            self.add(i, self.all[i].above, self.all[i].below);
        }
    }

    /// Have a `<wbr>`, the box `i`, on the line. As with a `<br>`, the font of the box around it counts if
    /// nothing before it in there does.
    pub(super) fn put_wbr(&mut self, i: usize) {
        self.put(i);
        let around = self.all[i].parent;
        if self.is_bare(around) {
            self.put_text(around);
        }
    }

    /// What Chrome shows in the place of a broken image without a height takes: its `alt`, or an icon.
    // shortcut: layout has nothing there, so such an image has no height without this. Those that Chrome
    // gives a size of their own (`width` alone in quirks mode, `alt` with both in the limited one) and their
    // margins are not looked at; drop this when layout has the text.
    pub(super) fn alt_extent<M: TextMeasurer>(
        &self,
        word: &Word,
        cx: &Cx<M>,
    ) -> Option<(f32, f32)> {
        let node = word.style.node();
        if !self.is_quirky
            || !matches!(word.piece, Piece::Atom(..))
            || cx.doc.tag_name(node) != Some("img")
            || cx.images.get(node).is_some()
        {
            return None;
        }
        let style = style_of(cx.styled, word.style);
        if style.height != Length::Auto
            || style.width != Length::Auto && cx.doc.mode == Mode::Quirks
        {
            return None;
        }
        match cx.doc.get_attribute(node, "alt") {
            Some("") => None,
            Some(_) => Some(extent(&style, &cx.m.line_metrics(&FontQuery::of(&style)))),
            None => Some((16.0, 0.0)),
        }
    }

    /// The left edge of `i`, or its right one.
    pub(super) fn put_edge(&mut self, i: usize, is_right: bool) {
        if self.all[i].edges[usize::from(is_right)] {
            self.put_text(i);
        }
    }

    /// What the line takes above and below its baseline.
    pub(super) fn extent(&self) -> (f32, f32) {
        self.all[0].room.whole()
    }

    /// Have `i` on the line, and those around it.
    pub(super) fn put(&mut self, i: usize) {
        let from = self.on.len();
        let mut at = i;
        while self.all[at].room.line != self.line {
            self.on.push(at);
            // The container is its own parent.
            if at == 0 {
                break;
            }
            at = self.all[at].parent;
        }
        let Some(first) = self.on.last().copied().filter(|_| self.on.len() > from) else {
            return;
        };
        self.on[from..].reverse();
        for k in from..self.on.len() {
            let inline = &self.all[self.on[k]];
            let (above, below) = match self.is_quirky {
                true => (NOTHING, NOTHING),
                false => (inline.above, inline.below),
            };
            let room = Room {
                line: self.line,
                above,
                below,
                tallest: 0.0,
                is_bottom: false,
                trial: 0,
            };
            self.set(self.on[k], room);
        }
        self.spread(i, first);
    }

    /// Add what takes `above` and `below` of the baseline of `i`, which is on the line.
    pub(super) fn add(&mut self, i: usize, above: f32, below: f32) {
        if self.widen(i, above, below) {
            self.spread(i, i);
        }
    }

    /// Add the atomic box `id` in `i`, which has this baseline.
    pub(super) fn add_atom<M: TextMeasurer>(
        &mut self,
        i: usize,
        (id, baseline): (BoxId, f32),
        tree: &BoxTree,
        cx: &Cx<M>,
    ) {
        let b = tree.get(id);
        let below = b.dimensions.margin_box().height - baseline;
        let align = self.align_atom(i, b.style, cx);
        if let Some(changed) = self.add_aligned(i, align, baseline, below) {
            self.spread(i, changed);
        }
    }

    // Apart from what is called for each word: a style takes time.
    fn align_atom<M: TextMeasurer>(&self, i: usize, style: BoxStyleRef, cx: &Cx<M>) -> Align {
        let style = style_of(cx.styled, style);
        let metrics = || cx.m.line_metrics(&FontQuery::of(&style));
        Align::of(&style, &self.all[i], metrics)
    }

    /// Add a box that takes `above` and `below` to `i`. Returns which box takes more now.
    fn add_aligned(&mut self, i: usize, align: Align, above: f32, below: f32) -> Option<usize> {
        if let Some(rise) = align.rise(&self.all[i], above, below) {
            return self.widen(i, above + rise, below - rise).then_some(i);
        }
        let group = self.all[i].group;
        let mut room = self.all[group].room;
        if above + below <= room.tallest {
            return None;
        }
        room.tallest = above + below;
        room.is_bottom = matches!(align, Align::Bottom);
        self.set(group, room);
        Some(group)
    }

    /// Whether that is more than it takes so far.
    fn widen(&mut self, i: usize, above: f32, below: f32) -> bool {
        let mut room = self.all[i].room;
        if above <= room.above && below <= room.below {
            return false;
        }
        room.above = room.above.max(above);
        room.below = room.below.max(below);
        self.set(i, room);
        true
    }

    fn set(&mut self, i: usize, mut room: Room) {
        let before = self.all[i].room;
        if before.trial != self.trial {
            self.log.push((i, before));
        }
        room.trial = self.trial;
        self.all[i].room = room;
    }

    /// Give those around `i` what it takes, up to `last` at least, which is around it, and as long as
    /// that is more than before.
    fn spread(&mut self, mut i: usize, mut last: usize) {
        while i != 0 {
            let inline = &self.all[i];
            if inline.room.is_bare() {
                break;
            }
            let (parent, align) = (inline.parent, inline.align);
            let (above, below) = inline.room.whole();
            if let Some(changed) = self.add_aligned(parent, align, above, below) {
                last = last.min(changed);
            }
            if parent < last {
                break;
            }
            i = parent;
        }
    }

    /// Keep what was put on the line since the last call.
    pub(super) fn keep(&mut self) {
        self.log.clear();
        self.trial += 1;
    }

    /// Take that off the line again. `on` was this long.
    pub(super) fn undo(&mut self, on: usize) {
        for (i, room) in self.log.drain(..) {
            self.all[i].room = room;
        }
        self.on.truncate(on);
    }

    pub(super) fn count(&self) -> usize {
        self.on.len()
    }

    /// Find the `rise` of all on the line. Returns those that are not 0 of the ones with
    /// a box.
    pub(super) fn rises(&mut self) -> Vec<(usize, f32)> {
        let mut out = Vec::new();
        for k in 0..self.on.len() {
            let i = self.on[k];
            let inline = &self.all[i];
            let (above, below) = inline.room.whole();
            let rise = match i {
                0 => 0.0,
                _ => self.rise_in(inline.parent, inline.align, above, below),
            };
            self.all[i].rise = rise;
            // Each has a fragment on this line.
            if rise != 0.0 && self.all[i].has_box && self.raised < MAX_FRAGMENTS {
                self.raised += 1;
                out.push((i, rise));
            }
        }
        out
    }

    /// How far above that of the line the baseline of a box in `i` is, whose `rise` is known.
    fn rise_in(&self, i: usize, align: Align, above: f32, below: f32) -> f32 {
        let around = &self.all[i];
        let group = &self.all[around.group];
        let whole = group.room.whole();
        // `top` and `bottom` move with the boxes between the group and this one, as in Chrome.
        around.rise
            + match align {
                Align::Top => whole.0 - above,
                Align::Bottom => below - whole.1,
                _ => align.rise(around, above, below).unwrap_or(0.0),
            }
    }

    /// `rise_in` for the atomic box `id`.
    pub(super) fn atom_rise<M: TextMeasurer>(
        &self,
        i: usize,
        (id, baseline): (BoxId, f32),
        tree: &BoxTree,
        cx: &Cx<M>,
    ) -> f32 {
        let b = tree.get(id);
        let below = b.dimensions.margin_box().height - baseline;
        self.rise_in(i, self.align_atom(i, b.style, cx), baseline, below)
    }
}

/// The baseline of an atomic box from the top of its margin box: that of its last line (CSS 2.1
/// §10.8.1), in a flex container or a grid the first one, and else the bottom.
pub(super) fn atom_baseline(tree: &BoxTree, id: BoxId, laid: Laid, styled: &StyledTree) -> f32 {
    let baseline = if holds_items(tree, id, styled) {
        laid.first
    } else {
        laid.last
    };
    let d = tree.get(id).dimensions;
    // What it cuts does not count (CSS 2.1 §10.8.1).
    let cuts = !holds_items(tree, id, styled) && clips(tree, id, styled);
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
            let doc = starfish_html::parse(&format!("<!DOCTYPE html><body>{html}</body>"));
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
