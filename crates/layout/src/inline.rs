// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Inline layout: greedy word-wrap into `LineBox` children with `TextRun`
//! fragments and atomic boxes, beside floats. text-align Left/Center/Right honored (Justify →
//! Left). As in starfish-rs 8866dd1, and in Chrome where that is wrong: what goes to which line
//! with floats, positioned boxes and empty inline boxes around it was measured there.

mod align;
mod place;
mod run;
mod widths;

use std::ops::Range;

use starfish_style::{Clear, ComputedStyle, LineHeight, OverflowWrap, TextAlign};

use crate::Cx;
use crate::block::{Content, Given, Pass, layout_fitted, offset_height};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, is_list_item, style_of, white_space};
use crate::dimensions::Dimensions;
use crate::float::{FloatContext, place_float};
use crate::measure::{FontQuery, LineMetrics, TextMeasurer};
use crate::sizes::{cut, cut_up, nearest, resolve_or_zero};
use align::{Inlines, atom_baseline, extent, fallback_extent};
use run::{Aside, Piece, Run, SOFT_HYPHEN, What, Word};
pub(crate) use widths::{inline_widths, outer_widths};

/// How far over the end of a line counts as rounding.
const FITS: f32 = 1.0 / 64.0;

/// Used line height in px. Chrome cuts a multiple of the font size, and takes the nearest 1/64 px to
/// a length or percentage.
pub fn used_line_height(style: &ComputedStyle, lm: &LineMetrics) -> f32 {
    match style.line_height {
        LineHeight::Px(v) => nearest(v),
        LineHeight::Number(n) => cut(nearest(style.font_size) * n),
        LineHeight::Normal => lm.normal_line_height(),
    }
}

/// What a text of the list item `li` takes above and below its baseline, and so its marker.
// Apart from what nests: a style takes a lot of stack.
pub(crate) fn marker_extent<M: TextMeasurer>(tree: &BoxTree, li: BoxId, cx: &Cx<M>) -> (f32, f32) {
    let style = style_of(cx.styled, tree.get(li).style);
    extent(&style, &cx.m.line_metrics(&FontQuery::of(&style)))
}

/// Puts words after each other on a line. Each text takes whole 1/64 px, which counts for the width of
/// the line and for the boxes on it.
#[derive(Clone, Copy, Default)]
struct Pen {
    /// Where the text began, and how much of it there is.
    start: f32,
    text: f32,
    /// How far the words go without cutting.
    drawn: f32,
}

impl Pen {
    /// How far the words go.
    fn end(self) -> f32 {
        self.start + cut_up(self.text.max(0.0))
    }

    /// Starts after `indent`.
    fn at(indent: f32) -> Pen {
        Pen {
            start: indent,
            text: 0.0,
            drawn: indent,
        }
    }

    /// The left or right edge of an inline box, or an atomic box.
    fn edge(&mut self, width: f32) {
        self.end_text();
        self.start += width;
        self.drawn += width;
    }

    fn end_text(&mut self) {
        *self = Pen {
            start: self.end(),
            text: 0.0,
            // A negative `letter-spacing` does not take what follows to the left of the text.
            drawn: self.drawn - self.text.min(0.0),
        };
    }

    /// Have the word `i` of `run`, the last one, be as wide as at the end of a line. Returns how much
    /// further that is.
    fn end_line(&mut self, run: &Run, i: usize) -> f32 {
        let over = run.over(i);
        if over == 0.0 {
            return 0.0;
        }
        let end = self.end();
        // As in Chrome, a hyphen is a text of its own.
        if run.words[i].has_soft_hyphen() {
            self.end_text();
        }
        self.text += over;
        self.drawn += over;
        self.end() - end
    }

    /// The space before `word`.
    fn space(&mut self, word: &Word) {
        if !word.space_goes_on {
            self.end_text();
        }
        self.text += word.space;
        self.drawn += word.space;
    }

    /// `word`, which is `width` wide here. Returns where it is.
    fn put(&mut self, word: &Word, width: f32) -> f32 {
        if !word.goes_on {
            self.end_text();
        }
        // shortcut: a word is where the plain widths put it, less than 1/64 px for each text off from
        // Chrome and the boxes around it, so that no glyph of the pages of M2 moves; use
        // `start + text` for all when their display lists are made anew.
        if let Piece::Text(_) = word.piece {
            let x = self.drawn;
            self.text += width;
            self.drawn += width;
            x
        } else {
            let x = self.start;
            self.edge(width);
            x
        }
    }
}

/// Something between the words of a line.
struct Met {
    /// The index of the word after it.
    word: usize,
    /// How far from the start of the line it is.
    x: f32,
    what: Mark,
}

#[derive(Clone, Copy)]
enum Mark {
    /// A box out of the flow.
    Out(BoxId),
    /// The start of the margin box of an inline box that `has_box`, in `Inlines::all`.
    Open(usize),
    /// The end of the last one that is open.
    Close,
}

#[derive(Default)]
struct Line {
    /// Indices in `Run::words`.
    words: Range<usize>,
    /// What was met on it between the words.
    met: Vec<Met>,
    /// From the top of the container's content box.
    top: f32,
    /// The band that floats leave: from the left of the content box, and its width.
    left: f32,
    avail: f32,
    pen: Pen,
    /// Where its last word ends.
    text_end: f32,
    /// The white space at its end that can go over the end of the band.
    hang: f32,
    /// Whether an inline box in it takes room, which makes a line without words, too.
    has_edge: bool,
    /// Whether it stays beside its floats if no word fits there: the first of them came after an
    /// inline box that takes room (as in Chrome).
    stays: bool,
    /// What it takes above and below its baseline.
    above: f32,
    below: f32,
    /// Those of `Inlines::all` on it that `has_box` and are not on its baseline, and how far above it.
    rises: Vec<(usize, f32)>,
}

impl Line {
    fn height(&self) -> f32 {
        self.above + self.below
    }

    /// How far to the right `text-align` moves what is on it.
    fn shift(&self, align: TextAlign) -> f32 {
        let slack = (self.avail - (self.pen.end() - self.hang)).max(0.0);
        match align {
            TextAlign::Right | TextAlign::RightBlocks => slack,
            TextAlign::Center | TextAlign::CenterBlocks => cut(slack / 2.0),
            TextAlign::Start | TextAlign::Left | TextAlign::Justify | TextAlign::LeftBlocks => 0.0,
        }
    }
}

/// Break the inline children of `container` (a block whose content x, y and width are set) into
/// lines. `Place` turns its `children` into `LineBox`es, each with one `TextRun` per word, the
/// atomic boxes and what is out of the flow; the other passes only return the height and the
/// baselines. Floats do not count in the height. `cb_height` is the height that percentages in it
/// are of.
// This nests, through the boxes in the lines, so what takes a lot of stack is in other functions.
pub(crate) fn layout_inline<M: TextMeasurer>(
    tree: &mut BoxTree,
    container: BoxId,
    cb_height: Option<f32>,
    pass: Pass,
    floats: &mut FloatContext,
    cx: &Cx<M>,
) -> Content {
    let is_line = |c: &BoxId| tree.get(*c).kind == BoxKind::LineBox;
    debug_assert!(
        !tree.get(container).children.iter().any(is_line),
        "a box is placed only once"
    );
    let mut cb = tree.get(container).dimensions;
    cb.content.height = 0.0;
    let given = Given {
        pass,
        cb_height,
        ..Given::default()
    };
    // No size of a box in the lines depends on where it is, so each is laid out once, before them.
    let mut run = Run::of(tree, container, cb.content.width, cx);
    for word in &mut run.words {
        if let Piece::Atom(id, baseline) = &mut word.piece {
            let laid = layout_fitted(tree, *id, cb, cb.content.width, given, cx);
            *baseline = atom_baseline(tree, *id, laid, cx.styled);
            word.width = tree.get(*id).dimensions.margin_box().width;
        }
    }
    for aside in &run.asides {
        if let What::Out(id) = aside.what
            && tree.get(id).level == Level::Float
        {
            layout_fitted(tree, id, cb, cb.content.width, given, cx);
        }
    }
    let style = tree.get(container).style;
    let indent = text_indent(tree, container, cb.content.width, cx);
    let mut breaker = Breaker::new(tree, run, container, cb, cb_height, floats, cx);
    breaker.line.pen = Pen::at(indent);
    breaker.split_words();
    breaker.break_lines();
    let content = breaker.content();
    if pass == Pass::Place {
        let children = breaker.place(style);
        tree.get_mut(container).children = children;
    }
    content
}

/// The `text-indent` of the first line in the box `id`, which is `width` wide.
fn text_indent<M: TextMeasurer>(tree: &BoxTree, id: BoxId, width: f32, cx: &Cx<M>) -> f32 {
    let style = cx.styled.get(tree.get(id).style.node());
    let style = style.filter(|_| !tree.memo[id.index()].after_block);
    style.map_or(0.0, |s| resolve_or_zero(s.text_indent, width))
}

/// How wide a tab is `x` px from the left of the block, where a space is `space` wide: up to the next
/// 8 spaces, but at least half a space (as in Chrome).
fn tab_width(x: f32, space: f32) -> f32 {
    let stop = 8.0 * space;
    if stop <= 0.0 {
        return 0.0;
    }
    let left = stop - x.rem_euclid(stop);
    if left < space / 2.0 {
        left + stop
    } else {
        left
    }
}

/// Fills lines with the words of a `Run`, whose boxes are laid out.
struct Breaker<'a, 'c, M: TextMeasurer> {
    tree: &'a mut BoxTree,
    run: Run,
    inlines: Inlines,
    cb: Dimensions,
    floats: &'a mut FloatContext,
    cx: &'a Cx<'c, M>,
    lines: Vec<Line>,
    /// The one being filled.
    line: Line,
    /// Its top in page coordinates, as `floats` has them. Kept, as an edge of a float has to stay
    /// what it is.
    at: f32,
    /// The height that its band is for.
    band_height: f32,
    /// The floats that go below it.
    waiting: Vec<BoxId>,
    /// Whether `white-space` of the container lets lines end. If not, they do not go below floats for
    /// more room, whatever it is of the boxes in it (as in Chrome).
    wraps: bool,
    /// The left edge of the first line, in page coordinates, before there were floats in the lines.
    first_left: f32,
}

impl<'a, 'c, M: TextMeasurer> Breaker<'a, 'c, M> {
    fn new(
        tree: &'a mut BoxTree,
        mut run: Run,
        container: BoxId,
        cb: Dimensions,
        cb_height: Option<f32>,
        floats: &'a mut FloatContext,
        cx: &'a Cx<'c, M>,
    ) -> Self {
        let element = tree.get(container).style.node();
        let cb_height = offset_height(tree, container, cb_height, cx);
        let mut inlines = Inlines::new(element, (cb.content.width, cb_height), cx);
        inlines.is_item = tree.get(container).kind != BoxKind::AnonymousBlock
            && is_list_item(cx.doc, cx.styled, element);
        for word in &mut run.words {
            inlines.size(word, cx);
        }
        let mut new = Breaker {
            tree,
            run,
            inlines,
            cb,
            floats,
            cx,
            lines: Vec::new(),
            line: Line::default(),
            at: cb.content.y,
            band_height: 0.0,
            waiting: Vec::new(),
            wraps: white_space(cx.styled, element).wraps(),
            first_left: 0.0,
        };
        new.start_line(0, 0.0);
        new.first_left = cb.content.x + new.line.left;
        new
    }

    /// Cut the words that may be too long for a line where `overflow-wrap` lets them.
    fn split_words(&mut self) {
        // What can be beside them on a line.
        let taken = self.run.asides.iter().map(|a| match a.what {
            What::Out(id) if self.tree.get(id).level == Level::Float => {
                self.tree.get(id).dimensions.margin_box().width.max(0.0)
            }
            what => what.edge().max(0.0),
        });
        let taken = taken.fold(self.line.pen.start.max(0.0), |sum, w| sum + w);
        let limit = self.band(f32::MAX).1 - taken;
        self.run.split_words(Some(limit), self.cx);
        self.run.share_ligatures();
    }

    /// Greedy line breaking.
    fn break_lines(&mut self) {
        let mut asides = 0;
        let mut i = 0;
        while i < self.run.words.len() {
            // What stays together, but no more than is too wide for any line, if it can be cut there.
            let mut width = self.line.pen.start.min(0.0) + self.run.words[i].width;
            let mut end = i + 1;
            while let Some(word) = self.run.words.get(end)
                && !word.can_break
                && (word.splits == OverflowWrap::Normal || width <= self.cb.content.width + 1.0)
            {
                width += word.space + word.width;
                end += 1;
            }
            (asides, end) = self.add_words(i..end, asides);
            if let Piece::Break(clear) = self.run.words[i].piece {
                // Here the white space at the end counts for `text-align`, as far as there is room.
                self.line.hang = 0.0;
                // What ends right after it does so on this line.
                while self.run.closes_after(i, asides) {
                    self.meet(asides);
                    asides += 1;
                }
                self.end_line(clear.unwrap_or(Clear::None));
            }
            i = end;
        }
        for k in asides..self.run.asides.len() {
            if self.starts_line(k) {
                self.end_line(Clear::None);
            }
            self.meet(k);
        }
        // A marker makes a line, too.
        let has_marker = self.lines.is_empty() && self.run.marker.is_some();
        if let Some(marker) = self.run.marker
            && self.lines.is_empty()
            && self.inlines.is_bare(0)
        {
            let (above, below) = marker_extent(self.tree, marker, self.cx);
            self.inlines.add(0, above, below);
            self.fit_band();
        }
        if !self.line.words.is_empty() || self.line.has_edge || has_marker {
            self.line.hang = 0.0;
            self.end_line(Clear::None);
        }
    }

    /// Put `words`, which stay together, on the line or, without room there, on the next one that
    /// has it. `aside` is the first of `Run::asides` that is not on a line; returns the next such, and
    /// the next word: `overflow-wrap` can leave the end of `words` for the next line.
    fn add_words(&mut self, mut words: Range<usize>, aside: usize) -> (usize, usize) {
        let first = &self.run.words[words.start];
        let (is_break, has_space) = (
            matches!(first.piece, Piece::Break(_)),
            first.space_before.is_some(),
        );
        let mut space = has_space && !is_break;

        // A line ends before the inline boxes that start after the space and have something in
        // them. What is before that stays on the line whether the words do or not.
        let mut next = aside;
        let mut after_space = None;
        while let Some(a) = self.run.asides.get(next).filter(|a| a.word == words.start) {
            if a.after_space || !has_space {
                if matches!(a.what, What::Open { empty: false, .. }) || self.starts_line(next) {
                    // Only a space in the same text as the word before it can be dropped.
                    let i = words.start;
                    let same_text = i > 0
                        && self.run.asides[aside].after_space
                        && self.run.words[i].space_before == Some(self.run.words[i - 1].style);
                    if same_text {
                        for _ in next..self.after_tight_float(next) {
                            self.meet(next);
                            next += 1;
                        }
                    }
                    // After a space over the end of the line, what is before the end of an inline box,
                    // or before more white space and another inline box, stays on it (as in Chrome).
                    let mut pen = self.line.pen;
                    pen.space(&self.run.words[words.start]);
                    let is_over = has_space && pen.end() > self.line.avail + FITS;
                    if is_over && !self.line.words.is_empty() {
                        // A positioned box goes to the next line, and all after it.
                        let is_out = |a: &Aside| match a.what {
                            What::Out(id) => self.tree.get(id).level == Level::Positioned,
                            _ => false,
                        };
                        let rest = self.run.asides[next..].iter();
                        let rest: Vec<&Aside> = rest
                            .take_while(|a| a.word == words.start && !is_out(a))
                            .collect();
                        let stays = |k: &usize| {
                            matches!(rest[*k].what, What::Close { .. })
                                || rest[*k].before_space && *k + 1 < rest.len()
                        };
                        let staying = (0..rest.len()).rev().find(stays).map_or(0, |k| k + 1);
                        for _ in 0..staying {
                            self.meet(next);
                            next += 1;
                        }
                    }
                    break;
                }
                after_space = after_space.or(Some((next, self.line.met.len(), self.line.pen)));
            } else if self.opens_too_wide(next) {
                self.end_line(Clear::None);
            }
            self.meet(next);
            next += 1;
        }
        // Where the words begin after the space, which is before what was met after it.
        let mut spaced = self.line.pen;
        if let Some((from, _, pen)) = after_space {
            spaced = pen;
            spaced.space(&self.run.words[words.start]);
            for a in &self.run.asides[from..next] {
                spaced.edge(a.what.edge());
            }
        } else if space {
            spaced.space(&self.run.words[words.start]);
        }

        // How high the line is with the words, when that is known.
        let mut known = None;
        let mut same_line = true;
        loop {
            let is_empty = self.line.words.is_empty();
            if is_empty {
                space = false;
                while self
                    .run
                    .asides
                    .get(next)
                    .is_some_and(|a| a.word == words.start)
                {
                    self.meet(next);
                    next += 1;
                }
            }
            let height = match known {
                Some(height) => height,
                None => self.height_with(&words, next, space),
            };
            known = Some(height);
            let avail = if height > self.band_height {
                self.band(height).1
            } else {
                self.line.avail
            };
            let start = if space { spaced } else { self.line.pen };
            if is_break || self.too_far(&words, next, start, avail).is_none() {
                break;
            }
            if !is_empty {
                // shortcut: Chrome keeps the line in the narrower band of a higher word that then
                // does not fit; break the line again in that band when a page needs it.
                if has_space {
                    // The white space that stays is not at the end then.
                    self.line.hang = 0.0;
                }
                self.end_line(Clear::None);
                (same_line, known) = (false, None);
                continue;
            }
            // As much of a long word as there is room for, also beside a float.
            let splits = |i: &usize| self.run.words[*i].splits != OverflowWrap::Normal;
            let mut ends = (words.start + 1..words.end).filter(splits);
            let bottom = self.floats.next_bottom(self.at);
            let moves = self.wraps && !self.line.stays;
            let bottom = bottom.filter(|_| avail < self.cb.content.width && moves);
            let end = self.last_fit(&words, next, start, avail);
            // Below all floats, or without one beside it, the line overflows.
            match (end, bottom) {
                (None, Some(y)) => {
                    self.move_line(y);
                    continue;
                }
                (None, None) => words.end = ends.next().unwrap_or(words.end),
                (Some(end), _) => words.end = end,
            }
            break;
        }

        if space && same_line {
            let moved = spaced.end() - self.line.pen.end();
            if let Some((_, from, _)) = after_space {
                for met in &mut self.line.met[from..] {
                    met.x += moved;
                }
            }
            self.line.pen = spaced;
        }
        for i in words.clone() {
            // The space before the first one is done.
            let mut space = i > words.start && self.run.words[i].space_before.is_some();
            while let Some(a) = self.run.asides.get(next).filter(|a| a.word == i) {
                if space && a.after_space {
                    self.line.pen.space(&self.run.words[i]);
                    space = false;
                }
                self.meet(next);
                next += 1;
            }
            let word = &mut self.run.words[i];
            if space {
                self.line.pen.space(word);
            }
            if word.is_tab() {
                word.width = tab_width(self.line.left + self.line.pen.end(), word.width);
            }
            word.x = self.line.pen.put(word, word.width);
            self.line.hang = word.hang_after(self.line.hang, word.width, i > words.start);
            self.line.text_end = self.line.pen.end();
            self.line.words.end = i + 1;
        }
        self.put_words(&words, space);
        self.inlines.keep();
        self.fit_band();
        (next, words.end)
    }

    /// The end of the most of `words` that have room, for which see `too_far`, where they can be cut.
    fn last_fit(&self, words: &Range<usize>, next: usize, pen: Pen, avail: f32) -> Option<usize> {
        let over = self.too_far(words, next, pen, avail)?;
        // A soft hyphen stays with what is before it if that is not all there is.
        let is_hyphen = |i: usize| matches!(&self.run.words[i].piece, Piece::Text(t) if t.starts_with(SOFT_HYPHEN));
        (words.start + 1..=over).rev().find(|end| {
            self.run.words[*end].splits != OverflowWrap::Normal
                && !is_hyphen(*end)
                && self
                    .too_far(&(words.start..*end), next, pen, avail)
                    .is_none()
        })
    }

    /// After the first float from the aside `next` on, before the same word, that fits on the line only
    /// without the space at its end. Chrome drops that then and ends the line after the float,
    /// with the starts of the inline boxes around it. 0 if there is none.
    fn after_tight_float(&self, next: usize) -> usize {
        let word = self.run.asides[next].word;
        let (mut pen, mut avail) = (self.line.pen, self.line.avail);
        let x = pen.end();
        pen.space(&self.run.words[word]);
        for (k, a) in self.run.asides.iter().enumerate().skip(next) {
            let What::Out(id) = a.what else { continue };
            if a.word != word || self.tree.get(id).level != Level::Float {
                break;
            }
            if !self.fits_beside(id, pen.end(), avail) {
                return if self.fits_beside(id, x, avail) {
                    k + 1
                } else {
                    0
                };
            }
            let r = self.tree.get(id).dimensions.margin_box();
            avail -= if r.height > 0.0 { r.width } else { 0.0 };
        }
        0
    }

    /// Whether the aside `k` starts a new line: a positioned box after a space at the end of a line
    /// that is too long.
    fn starts_line(&self, k: usize) -> bool {
        let Aside {
            what, after_space, ..
        } = self.run.asides[k];
        let positioned = |id: BoxId| self.tree.get(id).level == Level::Positioned;
        after_space
            && matches!(what, What::Out(id) if positioned(id))
            && !self.line.words.is_empty()
            && self.line.pen.end() > self.line.avail + FITS
    }

    /// How high the line is with `words`, the space before them if `space`, and the inline boxes among
    /// them from the aside `next` on.
    fn height_with(&mut self, words: &Range<usize>, next: usize, space: bool) -> f32 {
        let count = self.inlines.count();
        self.put_words(words, space);
        for a in self.run.asides[next..]
            .iter()
            .take_while(|a| a.word < words.end)
        {
            if let What::Open { node, .. } = a.what {
                let inline = self.inlines.find(node, self.cx);
                self.inlines.put(inline);
            }
        }
        let (above, below) = self.inlines.extent();
        self.inlines.undo(count);
        above + below
    }

    /// Have `words` count for the height of the line, and the space before them if `space`.
    fn put_words(&mut self, words: &Range<usize>, space: bool) {
        for (i, word) in words.clone().zip(&self.run.words[words.clone()]) {
            self.inlines.put(word.inline);
            if let Some(run) = word.space_before
                && (space || i > words.start)
            {
                let of_space = self.inlines.find(run.node(), self.cx);
                self.inlines.put_text(of_space);
            }
            match word.piece {
                Piece::Text(_) => self.inlines.put_text(word.inline),
                // Only with nothing before it in its inline box.
                Piece::Break(_) if self.inlines.is_bare(word.inline) => {
                    self.inlines.put_text(word.inline)
                }
                _ => {}
            }
            if let Piece::Atom(id, baseline) = word.piece {
                let atom = (id, baseline);
                self.inlines.add_atom(word.inline, atom, self.tree, self.cx);
            }
            if let Some((above, below)) = self.inlines.alt_extent(word, self.cx) {
                self.inlines.add(word.inline, above, below);
            }
            if let Some((above, below)) = fallback_extent(word, self.cx) {
                self.inlines.add(word.inline, above, below);
            }
        }
    }

    /// The first of `words` that has no room from `pen`, after the space, in a line `avail` wide, with
    /// what is among them from the aside `next` on. The last one if it is what comes after it.
    fn too_far(
        &self,
        words: &Range<usize>,
        mut next: usize,
        mut pen: Pen,
        mut avail: f32,
    ) -> Option<usize> {
        // A float right after the space does not need that.
        let extra = pen.end() - self.line.pen.end();
        let mut hang = 0.0;
        let over = words.clone().find(|&i| {
            let word = &self.run.words[i];
            let is_first = i == words.start;
            let mut space = !is_first && word.space_before.is_some();
            while let Some(a) = self.run.asides.get(next).filter(|a| a.word == i) {
                if space && a.after_space {
                    pen.space(word);
                    space = false;
                }
                pen.edge(a.what.edge());
                if let What::Out(id) = a.what
                    && self.tree.get(id).level == Level::Float
                {
                    let r = self.tree.get(id).dimensions.margin_box();
                    let x = pen.end() - if is_first { extra } else { 0.0 };
                    if r.height > 0.0 && self.fits_beside(id, x, avail) {
                        avail -= r.width;
                    }
                }
                next += 1;
            }
            if space {
                pen.space(word);
            }
            let mut width = word.width;
            if word.is_tab() {
                width = tab_width(self.line.left + pen.end(), width);
            }
            pen.put(word, width);
            hang = word.hang_after(hang, width, !is_first);
            if i + 1 == words.end {
                pen.end_line(&self.run, i);
            }
            pen.end() - hang > avail + FITS
        });
        let edges = self.edges_after(words.end, next);
        let is_over = hang <= 0.0 && edges > 0.0 && pen.end() + edges > avail + FITS;
        over.or((words.end - 1..words.end).find(|_| is_over))
    }

    /// The edges that no line ends before after the word `end - 1`. `next` is the first aside after it.
    /// Measured in Chrome: those after a space only count if no word follows, and those of inline boxes
    /// that start there only before a space or line break, and not after an atomic box.
    fn edges_after(&self, end: usize, next: usize) -> f32 {
        let word = self.run.words.get(end);
        let ends =
            word.is_some_and(|w| w.space_before.is_some() || matches!(w.piece, Piece::Break(_)));
        let opens = ends && matches!(self.run.words[end - 1].piece, Piece::Text(_));
        let after = self.run.asides[next..].iter();
        after
            .take_while(|a| a.word == end && (word.is_none() || !a.after_space))
            .map(|a| a.what)
            .take_while(|w| opens || !matches!(w, What::Open { .. }))
            .map(What::edge)
            .sum()
    }

    /// Whether the inline boxes that start with the aside `k`, before a space in them, do not fit on
    /// the line, while the words before them do. They go to the next line then, as in Chrome.
    fn opens_too_wide(&self, k: usize) -> bool {
        let of = self.run.asides[k];
        let opens = self.run.asides[k..].iter();
        let edges: f32 = opens
            .take_while(|a| a.word == of.word && !a.after_space)
            .take_while(|a| matches!(a.what, What::Open { empty: false, .. }))
            .map(|a| a.what.edge())
            .sum();
        let end = self.line.avail + FITS;
        !self.line.words.is_empty()
            && self.run.words[of.word].can_break
            && edges > 0.0
            && self.line.text_end - self.line.hang <= end
            && self.line.pen.end() - self.line.hang + edges > end
    }

    /// Take the aside `k` at the end of the line so far.
    fn meet(&mut self, k: usize) {
        let Aside { word, what, .. } = self.run.asides[k];
        let left = self.line.pen.end();
        if what.edge() != 0.0 {
            self.line.pen.edge(what.edge());
            self.line.has_edge = true;
        }
        match what {
            What::Open { node, .. } => {
                let inline = self.inlines.find(node, self.cx);
                self.inlines.put_edge(inline, false);
                if self.cx.doc.tag_name(node) == Some("wbr") {
                    self.inlines.put_wbr(inline);
                }
                self.include(inline);
                if self.inlines.all[inline].has_box {
                    self.mark(word, left, Mark::Open(inline));
                }
            }
            What::Close { node, .. } => {
                let inline = self.inlines.find(node, self.cx);
                self.inlines.put_edge(inline, true);
                self.inlines.keep();
                self.fit_band();
                if self.inlines.all[inline].has_box {
                    self.mark(word, self.line.pen.end(), Mark::Close);
                }
            }
            What::Out(id) => {
                // The inline box it is in is on this line, too, even if none of its words are.
                let around = self.inlines.around(self.tree.get(id).style, self.cx);
                self.include(around);
                self.mark(word, self.line.pen.end(), Mark::Out(id));
                if self.tree.get(id).level == Level::Float {
                    let ends: f32 = self.run.asides[k + 1..]
                        .iter()
                        .take_while(|a| a.word == word && matches!(a.what, What::Close { .. }))
                        .map(|a| a.what.edge())
                        .sum();
                    self.meet_float(id, ends);
                }
            }
        }
    }

    fn mark(&mut self, word: usize, x: f32, what: Mark) {
        self.line.met.push(Met { word, x, what });
    }

    /// Make the line as high as the inline box `i` needs.
    fn include(&mut self, i: usize) {
        self.inlines.put(i);
        self.inlines.keep();
        self.fit_band();
    }

    /// Place a float beside the line so far, or have it wait for the end of the line, if it does not
    /// fit there or has to be below an earlier one. `ends` is what the inline boxes that end right
    /// after it take, which has to fit, too (as in Chrome).
    fn meet_float(&mut self, id: BoxId, ends: f32) {
        let is_first = self.line.words.is_empty() && !self.line.has_edge && ends == 0.0;
        let x = self.line.pen.end() + ends.max(0.0);
        if is_first || self.fits_beside(id, x, self.line.avail) {
            self.line.stays |= self.line.has_edge && self.line.avail >= self.cb.content.width;
            self.place_float(id);
            self.set_band();
        } else {
            self.waiting.push(id);
        }
    }

    /// Whether the float `id` can go beside words that go as far as `x`, in a line `avail` wide.
    fn fits_beside(&self, id: BoxId, x: f32, avail: f32) -> bool {
        let clear = style_of(self.cx.styled, self.tree.get(id).style).clear;
        let width = self.tree.get(id).dimensions.margin_box().width;
        self.waiting.is_empty()
            && x + width <= avail + FITS
            && self.floats.lowest_top(self.at) <= self.at
            && self.floats.clearance(clear, self.at) <= self.at
    }

    fn place_float(&mut self, id: BoxId) {
        place_float(self.tree, id, self.cx.styled, self.cb, self.at, self.floats);
    }

    /// What floats leave of a line of this height: how far it is from the left, and its width.
    fn band(&self, height: f32) -> (f32, f32) {
        let (left, width) = (self.cb.content.x, self.cb.content.width);
        let (l, r) = self.floats.band(self.at, height, left, left + width);
        // Not `r - l`, which is not quite `width` without floats.
        let taken = (l - left) + (left + width - r);
        (l - left, (width - taken).max(0.0))
    }

    fn set_band(&mut self) {
        (self.line.left, self.line.avail) = self.band(self.band_height);
    }

    /// Narrow the band of the line to what is left at its height.
    fn fit_band(&mut self) {
        (self.line.above, self.line.below) = self.inlines.extent();
        if self.line.height() > self.band_height {
            self.band_height = self.line.height();
            self.set_band();
        }
    }

    /// Move the line, which has no words yet, down to `y` in page coordinates.
    fn move_line(&mut self, y: f32) {
        self.at = y;
        self.line.top = y - self.cb.content.y;
        self.set_band();
    }

    /// Have an empty line at `top`, the first word of which is going to be `word`.
    fn start_line(&mut self, word: usize, top: f32) {
        let around = word
            .checked_sub(1)
            .and_then(|w| self.run.words.get(w..=w + 1));
        let around = around.map(|w| [w[0].inline, w[1].inline]);
        self.inlines.start_line(around);
        let (above, below) = self.inlines.extent();
        self.line = Line {
            words: word..word,
            top,
            above,
            below,
            ..Line::default()
        };
        self.at = self.cb.content.y + top;
        self.band_height = self.line.height();
        self.set_band();
    }

    /// Put the line below the others, the floats that wait below it, and an empty line there. That
    /// goes below the floats that `clear`, of a `<br>`, names.
    fn end_line(&mut self, clear: Clear) {
        let mut line = std::mem::take(&mut self.line);
        if let Some(last) = line.words.clone().last() {
            let over = line.pen.end_line(&self.run, last);
            for met in line.met.iter_mut().filter(|m| m.word > last) {
                met.x += over;
            }
        }
        line.rises = self.inlines.rises();
        for word in &mut self.run.words[line.words.clone()] {
            word.rise = self.inlines.all[word.inline].rise;
            if let Piece::Atom(id, ascent) = &mut word.piece {
                *ascent += self
                    .inlines
                    .atom_rise(word.inline, (*id, *ascent), self.tree, self.cx);
            }
        }
        let (end, bottom) = (line.words.end, line.top + line.height());
        self.lines.push(line);
        self.start_line(end, bottom);
        for id in std::mem::take(&mut self.waiting) {
            self.place_float(id);
        }
        self.set_band();
        let y = self.floats.clearance(clear, self.at);
        if y > self.at {
            self.move_line(y);
        }
    }

    fn content(&self) -> Content {
        let baseline = |l: Option<&Line>| l.map(|l| l.top + l.above);
        Content {
            height: self.line.top,
            first: baseline(self.lines.first()),
            last: baseline(self.lines.last()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::absolute::layout_absolutes;
    use crate::block::{Laid, layout_block};
    use crate::boxtree::build_box_tree;
    use crate::intrinsic::content_widths;
    use crate::{DefaultMeasurer, ImageSizes, Viewport};
    use starfish_dom::NodeId;

    /// The results of `f` with the box tree of `<div id=a>{html}</div>` as built, and that box.
    fn on_a<R>(
        html: &str,
        css: &str,
        f: impl Fn(&mut BoxTree, BoxId, &Cx<DefaultMeasurer>) -> R,
    ) -> R {
        let doc = starfish_html::parse(&format!("<div id=a>{html}</div>"));
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let mut tree = build_box_tree(&doc, &styled, doc.children(doc.root())[0]);
        let is_a = |b: &BoxId| doc.get_attribute(tree.get(*b).style.node(), "id") == Some("a");
        let a = tree.preorder().into_iter().find(is_a).unwrap();
        let mut images = ImageSizes::new();
        for node in (0..doc.len()).map(NodeId::from_index) {
            images.set(node, 40.0, 20.0);
        }
        let viewport = Viewport::from_width(400.0);
        let cx = Cx {
            doc: &doc,
            styled: &styled,
            images: &images,
            viewport,
            m: &DefaultMeasurer,
            holders: &tree.holders.clone(),
        };
        f(&mut tree, a, &cx)
    }

    /// What `layout_block` says of `a` at this width, with its height, and its number of lines.
    fn lay(
        tree: &mut BoxTree,
        a: BoxId,
        pass: Pass,
        width: f32,
        cx: &Cx<DefaultMeasurer>,
    ) -> (Laid, f32, usize) {
        let mut cb = Dimensions::default();
        cb.content.width = width;
        let given = Given {
            pass,
            width: Some(width),
            cb_height: Some(50.0),
            ..Given::default()
        };
        let laid = layout_block(tree, a, cb, given, &mut FloatContext::default(), cx);
        let b = tree.get(a);
        let lines = b
            .children
            .iter()
            .filter(|c| tree.get(**c).kind == BoxKind::LineBox);
        (laid, b.dimensions.content.height, lines.count())
    }

    #[test]
    fn a_page_has_a_limit_of_inline_boxes() {
        let html = "<b>a<br>b</b><b>c</b>";
        let count = |left: usize| {
            on_a(html, "b{background:red}", |tree, a, cx| {
                tree.fragments = 500_000 - left;
                lay(tree, a, Pass::Place, 100.0, cx);
                let boxes = tree.preorder().into_iter().map(|b| tree.get(b).kind);
                boxes.filter(|k| *k == BoxKind::InlineBox).count()
            })
        };
        assert_eq!([count(9), count(2), count(1), count(0)], [3, 2, 1, 0]);
    }

    fn all(tree: &BoxTree) -> Vec<String> {
        let ids = tree.preorder().into_iter();
        ids.map(|b| format!("{b:?} {:?}", tree.get(b))).collect()
    }

    const CSS: &str = "div{font-size:10px;line-height:12px} .f{float:left;width:30px;height:17px}
        .g{float:right;clear:left;width:25%;margin:2px} .h{font-size:20px} .j{line-height:31px}
        .k{display:inline-block;margin:3px 1px} .l{display:inline-block;width:70px}
        .m{position:relative;top:10%} .n{position:absolute} .o{clear:both} .p{height:50%}
        img{max-width:90%} .p0{white-space:pre} .p1{white-space:pre-wrap} .p2{white-space:pre-line}
        .p3{white-space:nowrap} .p4{white-space:normal} .r0{padding:0 7px 0 3%} .r1{margin:0 -4px 0 9px}
        .r2{border-right:5px solid;text-transform:uppercase} .r3{text-indent:15%} .r4{text-indent:-9px;overflow:hidden}";

    fn pick<'a>(n: &mut u32, of: &[&'a str]) -> &'a str {
        *n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        of[(*n >> 16) as usize % of.len()]
    }

    /// Inline content of all kinds, which `n` decides.
    fn random_run(n: &mut u32, depth: u32) -> String {
        let mut out = String::new();
        let words = [
            "aaa",
            "bbbbbb ",
            " cccc",
            " d ",
            "<br>",
            "<br class=o>",
            " <img src=x>",
            "a\tb",
            "  \n ",
            "e  \n\n  \u{df}",
        ];
        for _ in 0..pick(n, &["2", "3", "5", "7"]).parse::<u32>().unwrap() {
            out += pick(n, &words);
            let tag = pick(n, &["", "", "i", "b", "u"]);
            if tag.is_empty() || depth == 0 {
                continue;
            }
            let class = match tag {
                "u" => pick(n, &["f", "g", "f p", "g m", "n"]),
                "b" => pick(n, &["k", "l", "k h", "l p", "k m"]),
                _ => pick(
                    n,
                    &[
                        "", "h", "j", "m", "h j", "p0", "p1", "p2 r0", "p3 r1", "p4", "r0", "r1 h",
                        "r2",
                    ],
                ),
            };
            let inside = random_run(n, depth - 1);
            out += &format!("<{tag} class='{class}'>{inside}</{tag}>");
        }
        out
    }

    #[test]
    fn lines_measure_as_they_are_placed() {
        let mut n = 7;
        for _ in 0..800 {
            // `#a` can not have a class, but what is in it can.
            let classes = ["", "", "p0", "p1 r3", "p2 r4", "p3", "r3", "r4"];
            let html = random_run(&mut n, 3);
            let html = match pick(&mut n, &classes) {
                "" => html,
                class => format!("<div class='{class}'>{html}</div>"),
            };
            let placed = on_a(&html, CSS, |tree, a, cx| {
                let (laid, height, _) = lay(tree, a, Pass::Place, 90.0, cx);
                layout_absolutes(tree, cx);
                (laid, height, all(tree))
            });
            on_a(&html, CSS, |tree, a, cx| {
                let shape = |tree: &BoxTree| {
                    let of = |b: BoxId| format!("{b:?} {:?}", tree.get(b).children);
                    (
                        tree.len(),
                        tree.preorder().into_iter().map(of).collect::<Vec<_>>(),
                    )
                };
                let before = shape(tree);
                lay(tree, a, Pass::Measure, 33.0, cx);
                let (laid, height, _) = lay(tree, a, Pass::Measure, 90.0, cx);
                assert_eq!((laid, height), (placed.0, placed.1), "{html}");
                assert_eq!(shape(tree), before, "{html}");
                // Nothing of it is left.
                lay(tree, a, Pass::Place, 90.0, cx);
                layout_absolutes(tree, cx);
                for (got, want) in all(tree).iter().zip(&placed.2) {
                    assert_eq!(got, want, "{html}");
                }
            });
        }
    }

    #[test]
    fn a_flex_container_has_its_first_baseline_and_others_the_last() {
        let laid = Laid {
            first: Some(3.0),
            last: Some(9.0),
            ..Laid::default()
        };
        // Its bottom margin edge if it has `overflow`.
        for (display, want) in [
            ("inline-flex", 5.0),
            ("inline-block", 11.0),
            ("inline-block;overflow:hidden;height:9px", 13.0),
            ("inline-flex;overflow:hidden", 5.0),
        ] {
            let css = format!("#a{{display:{display};margin:2px}}");
            on_a("x", &css, |tree, a, cx| {
                lay(tree, a, Pass::Place, 90.0, cx);
                assert_eq!(atom_baseline(tree, a, laid, cx.styled), want, "{display}");
            });
        }
    }

    #[test]
    fn widths_of_the_content() {
        // 5 px per char.
        let css = "div{font-size:10px} .f{float:left;width:30px} .g{float:right;width:50px}
            .c{clear:left} .d{clear:both} .k{display:inline-block} .l{display:inline-block;min-width:70px}
            .m{margin:0 3px;padding:0 2px;border:1px solid red} .p{width:50%}
            .q{max-width:50%} .n{margin-left:-50px} .pw{white-space:pre-wrap} .pre{white-space:pre}
            .no{white-space:nowrap} .e{padding:0 1px 0 3px}";
        for (html, min, max) in [
            ("", 0.0, 0.0),
            ("aaa bb", 15.0, 30.0),
            (" aaa <b>bb</b> ", 15.0, 30.0),
            ("aaa<b>bb</b> c", 25.0, 35.0),
            ("aaa bb <br> cc", 15.0, 30.0),
            ("a<br>aaa bb<br>", 15.0, 30.0),
            // Floats are beside the line they are met on, but those that clear the last one.
            ("aaa <u class=f></u>bb", 30.0, 60.0),
            ("aaa<u class=f></u>bbbbb", 40.0, 70.0),
            ("a <u class=f></u><u class=g></u>b<br>aaaa", 50.0, 95.0),
            ("a <u class=f></u><u class='g c'></u>b", 50.0, 65.0),
            (
                "a <u class=f></u><u class='f c'></u><u class=g></u>b",
                50.0,
                95.0,
            ),
            // The words can be beside either row, before it and after it.
            ("<u class=g></u><u class='f c'></u>aaaa", 50.0, 100.0),
            ("<u class=g></u><u class='f d'></u>aaaa<br>bb", 50.0, 70.0),
            ("<u class=f></u>", 30.0, 30.0),
            // A line can break at an atomic box. Percentages count for nothing.
            ("aa<b class=k>bbb c</b>dd", 15.0, 45.0),
            ("aa <b class=l>b</b>", 70.0, 85.0),
            ("<b class='k m'>bb</b>", 22.0, 22.0),
            ("<b class='k p'>bb</b>", 10.0, 10.0),
            ("<img src=x> a", 40.0, 50.0),
            ("<img src=x class=p> a", 5.0, 50.0),
            ("<img src=x class=q> a", 5.0, 50.0),
            ("<img src=x class=m>", 52.0, 52.0),
            // What a negative margin takes to the left takes nothing from the others.
            ("<u class='f n'></u>aaa b", 15.0, 25.0),
            ("<b class='k n'>aa</b>bbb", 15.0, 15.0),
            ("<s style=position:absolute>aaaaaaaa</s>a", 5.0, 5.0),
            // What white space that stays takes at the end counts only for the widest.
            ("<i class=pw>aaa   bb </i>", 15.0, 45.0),
            ("<i class=pw>   </i>", 0.0, 15.0),
            ("<i class=pw>aaa   \nb</i>", 15.0, 30.0),
            ("<i class=pre>aaa   \nbb b</i>", 30.0, 30.0),
            ("<i class=pre>aaa\tb</i>", 45.0, 45.0),
            ("<i class=pw>aaa\tb</i>", 15.0, 45.0),
            ("<i class=no>a b c</i> dd", 25.0, 40.0),
            // The edges of inline boxes, where they stay with the words.
            ("a <i class=e>bb</i> c", 14.0, 34.0),
            ("a <i class=e></i>bb", 10.0, 24.0),
            ("a<i class=e> bb</i>", 11.0, 24.0),
            ("a <i class=e><b>bb</b></i> c", 14.0, 34.0),
            ("<i class=e></i>", 4.0, 4.0),
            ("<i class='e pw'>aaa  </i>b", 19.0, 34.0),
            ("a<i class=e><br></i>bb", 10.0, 10.0),
            ("<i style=margin-right:-9px>aaa</i>bbb", 21.0, 21.0),
            // After a text they are with the widest word of it, if a line can end after them.
            ("<i class=e>a bbb c</i>", 16.0, 39.0),
            ("<i class=e>a bbb c</i> <br>d", 16.0, 39.0),
            ("<i class=e>a bbb c<br></i> d", 16.0, 39.0),
            ("<i class=e>a bbb c<br></i><i class=e>d</i>", 16.0, 39.0),
            ("a bbb c<br><i class=e></i>d", 15.0, 35.0),
            ("<i class=e>a bbb c</i><b class=k>d</b>", 16.0, 44.0),
            ("<i class=e>a bbb c </i>d", 16.0, 49.0),
            ("<i class=e>a bbb c </i><i class=e>d</i>", 16.0, 53.0),
            ("<i class=e>a bbb c</i>d", 15.0, 44.0),
            ("<i class=e>a bbb c</i> d", 15.0, 49.0),
            ("<i class=e>a bbb c</i> <i>d</i>", 15.0, 49.0),
            ("<i class=e>a bbb<i> c</i></i>", 15.0, 39.0),
            ("<i class=e>a bbb c<b class=k>d</b></i>", 15.0, 44.0),
            (
                "<i class=e>a bbb c<s style=position:absolute>d</s></i>",
                15.0,
                39.0,
            ),
            // All of them, and not with a word that something is before.
            (
                "aaa b<i style=margin-left:-8px></i><i style=margin-right:9px></i>",
                16.0,
                26.0,
            ),
            ("a<i style=padding-right:20px>bbb c d</i>", 25.0, 60.0),
            ("<i style='padding:0 50%'>aaa</i>", 15.0, 15.0),
            // Of the first line. A percentage counts for nothing.
            (
                "<div style=text-indent:20px>aaa bbb<br>cccccc</div>",
                35.0,
                55.0,
            ),
            ("<div style=text-indent:-10px>aaa bbb</div>", 15.0, 25.0),
            ("<div style=text-indent:50%>aaa bbb</div>", 15.0, 35.0),
        ] {
            on_a(html, css, |tree, a, cx| {
                let widths = content_widths(tree, a, None, cx);
                assert_eq!((widths.min, widths.max), (min, max), "{html}");
            });
        }
    }

    #[test]
    fn a_line_fits_in_the_width_of_its_content() {
        let mut n = 3;
        for _ in 0..300 {
            // Without line breaks, percentages, boxes that go below others, and tabs, which are as wide
            // as the floats before them let them be.
            let html = random_run(&mut n, 2)
                .replace("<br>", "")
                .replace("<br class=o>", "")
                .replace(['\n', '\t'], " ");
            let css = ".g{clear:none;width:20px} img{max-width:none} .m{top:0} .r0{padding:0 7px}";
            let lines = on_a(&html, &format!("{CSS} {css}"), |tree, a, cx| {
                let (_, max) = inline_widths(tree, a, None, cx);
                lay(tree, a, Pass::Place, max, cx).2
            });
            assert!(lines <= 1, "{lines}: {html}");
        }
    }
}
