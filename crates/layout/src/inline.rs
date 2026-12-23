// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Inline layout: greedy word-wrap into `LineBox` children with `TextRun`
//! fragments and atomic boxes, beside floats. text-align Left/Center/Right honored (Justify →
//! Left). As in starfish-rs 8866dd1, and in Chrome where that is wrong: what goes to which line
//! with floats, positioned boxes and empty inline boxes around it was measured there.

use std::collections::BTreeMap;
use std::ops::Range;

use starfish_dom::{Document, NodeId};
use starfish_style::{
    BoxSizing, Clear, ComputedStyle, Display, Float, Length, LineHeight, StyledTree, TextAlign,
};

use crate::Cx;
use crate::absolute::{move_relative, relative_offset, set_static_position};
use crate::block::{Content, Given, Laid, Pass, layout_fitted};
use crate::boxtree::{
    BoxId, BoxKind, BoxStyleRef, BoxTree, LayoutBox, Level, is_flex, marker_symbol, style_of,
    translate,
};
use crate::dimensions::{Dimensions, Rect};
use crate::float::{FloatContext, place_float};
use crate::intrinsic::content_widths;
use crate::measure::{FontQuery, LineMetrics, TextMeasurer};
use crate::replaced::replaced_size;
use crate::sizes::{cut, cut_up, edges, height_limits, nearest, width_limits};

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

/// What a line of this style takes above its baseline, and below it. Above is the
/// ascent and half the leading, in whole pixels as browsers do.
fn extent(style: &ComputedStyle, lm: &LineMetrics) -> (f32, f32) {
    let line_height = used_line_height(style, lm);
    let above = lm.ascent + ((line_height - lm.ascent - lm.descent) / 2.0).floor();
    (above, line_height - above)
}

/// How far the marker of the list item `li` goes above its baseline.
// Apart from what nests: a style takes a lot of stack.
pub(crate) fn marker_above<M: TextMeasurer>(tree: &BoxTree, li: BoxId, cx: &Cx<M>) -> f32 {
    let style = style_of(cx.styled, tree.get(li).style);
    extent(&style, &cx.m.line_metrics(&FontQuery::of(&style))).0
}

/// What a line is filled with.
enum Piece {
    Text(String),
    /// An `InlineBlock` or `Image`, and its baseline from the top of its margin box.
    Atom(BoxId, f32),
    /// `<br>`. It ends its line.
    Break,
}

/// A word, atomic box or line break of the flattened inline content.
struct Word {
    piece: Piece,
    style: BoxStyleRef,
    /// The run whose collapsed whitespace is right before this word.
    space_before: Option<BoxStyleRef>,
    /// The innermost inline box around it, in `Inlines::all`.
    inline: usize,
    /// How wide `space_before` is.
    space: f32,
    /// Whether the space is in one text with the word before it, and the word with the space or,
    /// without one, with the word before it.
    space_goes_on: bool,
    goes_on: bool,
    /// From the start of the line.
    x: f32,
    width: f32,
}

/// What takes no room between the words.
#[derive(Clone, Copy)]
struct Aside {
    /// The index of the word after it.
    word: usize,
    what: What,
    /// Whether the space before that word, if there is one, is before this, too.
    after_space: bool,
}

#[derive(Clone, Copy)]
enum What {
    /// The start of an inline box, which counts for the height of its line even if it is `empty`: if
    /// it has nothing in it but floats.
    Open { node: NodeId, empty: bool },
    /// A `Float` or `Positioned` box.
    Out(BoxId),
}

/// The inline children of a block, flattened, in document order.
#[derive(Default)]
struct Run {
    words: Vec<Word>,
    asides: Vec<Aside>,
    marker: Option<BoxId>,
    /// Threads collapsed whitespace across the text boxes: a leading or trailing space sets it so
    /// that the next word records the space, even though that word may live in a different box. Of
    /// spaces that meet, the first one stays (CSS Text 3 §4.1.1).
    pending_space: Option<BoxStyleRef>,
    /// The number of `Positioned` boxes.
    positioned: usize,
}

impl Run {
    fn of(tree: &BoxTree, container: BoxId, doc: &Document) -> Run {
        let mut run = Run::default();
        run.collect(tree, container, doc);
        run
    }

    /// Flatten the inline subtree of `id`. Inline boxes only pass on their content (they have no box
    /// model of their own).
    fn collect(&mut self, tree: &BoxTree, id: BoxId, doc: &Document) {
        for child in &tree.get(id).children {
            let b = tree.get(*child);
            if matches!(b.level, Level::Float | Level::Positioned) {
                self.positioned += usize::from(b.level == Level::Positioned);
                self.aside(What::Out(*child));
                continue;
            }
            match b.kind {
                BoxKind::TextRun => {
                    let text = b.text.as_deref().unwrap_or_default();
                    if text.starts_with(' ') && self.pending_space.is_none() {
                        self.pending_space = Some(b.style);
                    }
                    for word in text.split(' ').filter(|w: &&str| !w.is_empty()) {
                        self.word(Piece::Text(word.to_string()), b.style);
                        // Words inside a text box are single-space separated.
                        self.pending_space = Some(b.style);
                    }
                    if !text.ends_with(' ') {
                        // The next box's first word abuts directly.
                        self.pending_space = None;
                    }
                }
                BoxKind::InlineBox if doc.tag_name(b.style.node()) == Some("br") => {
                    self.word(Piece::Break, b.style);
                }
                BoxKind::InlineBox => {
                    let (at, before) = (self.asides.len(), (self.words.len(), self.positioned));
                    let node = b.style.node();
                    self.aside(What::Open { node, empty: false });
                    self.collect(tree, *child, doc);
                    let empty = before == (self.words.len(), self.positioned);
                    self.asides[at].what = What::Open { node, empty };
                }
                BoxKind::InlineBlock | BoxKind::Image => {
                    self.word(Piece::Atom(*child, 0.0), b.style);
                }
                BoxKind::Marker => self.marker = Some(*child),
                // `build_children` leaves no block in an inline box.
                _ => {}
            }
        }
    }

    fn word(&mut self, piece: Piece, style: BoxStyleRef) {
        let at = self.words.len();
        let last = self.words.last();
        let last = last.filter(|w| matches!(w.piece, Piece::Text(_)));
        let last = last.map(|w| w.style);
        // An aside ends a text.
        let (mut before, mut after) = (false, false);
        for aside in self.asides.iter().rev().take_while(|a| a.word == at) {
            (before, after) = (before || !aside.after_space, after || aside.after_space);
        }
        let space_before = self.pending_space.take();
        let is_text = matches!(piece, Piece::Text(_));
        self.words.push(Word {
            space_goes_on: space_before.is_some() && last == space_before && !before,
            goes_on: is_text
                && match space_before {
                    Some(space) => space == style && !after,
                    None => last == Some(style) && !before && !after,
                },
            piece,
            style,
            space_before,
            inline: 0,
            space: 0.0,
            x: 0.0,
            width: 0.0,
        });
    }

    fn aside(&mut self, what: What) {
        self.asides.push(Aside {
            word: self.words.len(),
            what,
            after_space: self.pending_space.is_some(),
        });
    }

    /// Whether no line ends between the word `i` and the one before it: one does so only at a space
    /// or an atomic box.
    fn is_glued(&self, i: usize) -> bool {
        let text = |i: usize| matches!(self.words[i].piece, Piece::Text(_));
        i > 0 && self.words[i].space_before.is_none() && text(i) && text(i - 1)
    }
}

/// What an inline box, or the container of the lines, gives the words in it.
struct Inline {
    /// What a line with it takes above its baseline and below it (CSS 2.1 §10.8.1). This and
    /// `offset` include the boxes around it.
    above: f32,
    below: f32,
    ascent: f32,
    descent: f32,
    space: f32,
    /// How far `position: relative` moves what is in it.
    offset: (f32, f32),
}

impl Inline {
    fn of<M: TextMeasurer>(node: NodeId, around: Option<&Inline>, cb: Cb, cx: &Cx<M>) -> Inline {
        let style = style_of(cx.styled, BoxStyleRef::Node(node));
        let font = FontQuery::of(&style);
        let metrics = cx.m.line_metrics(&font);
        let (above, below) = extent(&style, &metrics);
        let mut inline = Inline {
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

/// The width of the containing block, and its height if it is known.
type Cb = (f32, Option<f32>);

/// The container of the lines and the inline boxes in it that were met so far. They are found in the
/// document, as a box split around a block is not in the tree.
struct Inlines {
    /// The container first.
    all: Vec<Inline>,
    /// Where each is in `all`, by the index of its node.
    known: BTreeMap<usize, usize>,
    cb: Cb,
}

impl Inlines {
    fn new<M: TextMeasurer>(container: NodeId, cb: Cb, cx: &Cx<M>) -> Inlines {
        // What is read of it is inherited, so an anonymous block has its element's.
        Inlines {
            all: vec![Inline::of(container, None, cb, cx)],
            known: BTreeMap::from([(container.index(), 0)]),
            cb,
        }
    }

    fn find<M: TextMeasurer>(&mut self, node: NodeId, cx: &Cx<M>) -> usize {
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
    fn around<M: TextMeasurer>(&mut self, r: BoxStyleRef, cx: &Cx<M>) -> usize {
        let parent = cx.doc.parent(r.node());
        parent.map_or(0, |p| self.find(p, cx))
    }

    /// Fill in `inline`, `space` and the `width` of a text.
    fn size<M: TextMeasurer>(&mut self, word: &mut Word, cx: &Cx<M>) {
        if let Some(run) = word.space_before {
            let run = self.find(run.node(), cx);
            word.space = self.all[run].space;
        }
        word.inline = match &word.piece {
            // The font of a `<br>` does not count, as in Chrome.
            Piece::Atom(..) | Piece::Break => self.around(word.style, cx),
            Piece::Text(_) => self.find(word.style.node(), cx),
        };
        if let Piece::Text(text) = &word.piece {
            let style = style_of(cx.styled, word.style);
            word.width = cx.m.measure(text, &FontQuery::of(&style));
        }
    }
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
        self.start + cut_up(self.text)
    }

    fn end_text(&mut self) {
        *self = Pen {
            start: self.end(),
            text: 0.0,
            drawn: self.drawn,
        };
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
        // Chrome, so that no glyph of the pages of M2 moves; use `start + text` for all when boxes
        // are drawn around words.
        let x = match word.piece {
            Piece::Text(_) => self.drawn,
            _ => self.start + self.text,
        };
        self.text += width;
        self.drawn += width;
        x
    }
}

#[derive(Default)]
struct Line {
    /// Indices in `Run::words`.
    words: Range<usize>,
    /// The boxes out of the flow met on it, each with the index of the word after it, and how far
    /// from the start of the line it was met.
    outs: Vec<(usize, BoxId, f32)>,
    /// From the top of the container's content box.
    top: f32,
    /// The band that floats leave: from the left of the content box, and its width.
    left: f32,
    avail: f32,
    pen: Pen,
    /// What it takes above and below its baseline.
    above: f32,
    below: f32,
}

impl Line {
    fn height(&self) -> f32 {
        self.above + self.below
    }

    /// How far to the right `text-align` moves what is on it.
    fn shift(&self, align: TextAlign) -> f32 {
        let slack = (self.avail - self.pen.end()).max(0.0);
        match align {
            TextAlign::Right | TextAlign::RightBlocks => slack,
            TextAlign::Center | TextAlign::CenterBlocks => cut(slack / 2.0),
            TextAlign::Left | TextAlign::Justify | TextAlign::LeftBlocks => 0.0,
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
    let mut run = Run::of(tree, container, cx.doc);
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
    let mut breaker = Breaker::new(tree, run, style.node(), cb, cb_height, floats, cx);
    breaker.break_lines();
    let content = breaker.content();
    if pass == Pass::Place {
        let children = breaker.place(style, cb_height);
        tree.get_mut(container).children = children;
    }
    content
}

/// The baseline of an atomic box from the top of its margin box: that of its last line (CSS 2.1
/// §10.8.1), in a flex container the first one, and else the bottom.
fn atom_baseline(tree: &BoxTree, id: BoxId, laid: Laid, styled: &StyledTree) -> f32 {
    let baseline = if is_flex(tree, id, styled) {
        laid.first
    } else {
        laid.last
    };
    let d = tree.get(id).dimensions;
    baseline.map_or(d.margin_box().height, |b| d.margin.top + b)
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
    /// The left edge of the first line, in page coordinates, before there were floats in the lines.
    first_left: f32,
}

impl<'a, 'c, M: TextMeasurer> Breaker<'a, 'c, M> {
    fn new(
        tree: &'a mut BoxTree,
        mut run: Run,
        element: NodeId,
        cb: Dimensions,
        cb_height: Option<f32>,
        floats: &'a mut FloatContext,
        cx: &'a Cx<'c, M>,
    ) -> Self {
        let mut inlines = Inlines::new(element, (cb.content.width, cb_height), cx);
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
            first_left: 0.0,
        };
        new.start_line(0, 0.0);
        new.first_left = cb.content.x + new.line.left;
        new
    }

    /// Greedy line breaking.
    fn break_lines(&mut self) {
        let mut asides = 0;
        let mut i = 0;
        while i < self.run.words.len() {
            let mut end = i + 1;
            while end < self.run.words.len() && self.run.is_glued(end) {
                end += 1;
            }
            asides = self.add_words(i..end, asides);
            if matches!(self.run.words[i].piece, Piece::Break) {
                let style = style_of(self.cx.styled, self.run.words[i].style);
                self.end_line(style.clear);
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
        if !self.line.words.is_empty() || self.lines.is_empty() && self.run.marker.is_some() {
            self.end_line(Clear::None);
        }
    }

    /// Put `words`, which stay together, on the line or, without room there, on the next one that
    /// has it. `aside` is the first of `Run::asides` that is not on a line; returns the next such.
    fn add_words(&mut self, words: Range<usize>, aside: usize) -> usize {
        let first = &self.run.words[words.start];
        let (is_break, has_space) = (
            matches!(first.piece, Piece::Break),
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
                    break;
                }
                after_space = after_space.or(Some(self.line.outs.len()));
            }
            self.meet(next);
            next += 1;
        }

        let (above, below) = self.extent(&words, next);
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
            let height = self.line.above.max(above) + self.line.below.max(below);
            let avail = if height > self.band_height {
                self.band(height).1
            } else {
                self.line.avail
            };
            if is_break || self.fits(&words, next, space, avail) {
                break;
            }
            if !is_empty {
                // shortcut: Chrome keeps the line in the narrower band of a higher word that then
                // does not fit; break the line again in that band when a page needs it.
                self.end_line(Clear::None);
                same_line = false;
                continue;
            }
            // Below all floats, or without one beside it, the line overflows.
            let below = self.floats.next_bottom(self.at);
            match below.filter(|_| avail < self.cb.content.width) {
                Some(y) => self.move_line(y),
                None => break,
            }
        }

        if space {
            self.line.pen.space(&self.run.words[words.start]);
        }
        if same_line && let Some(from) = after_space {
            for out in &mut self.line.outs[from..] {
                out.2 = self.line.pen.end();
            }
        }
        for i in words {
            while self.run.asides.get(next).is_some_and(|a| a.word == i) {
                self.meet(next);
                next += 1;
            }
            let word = &mut self.run.words[i];
            word.x = self.line.pen.put(word, word.width);
            self.line.words.end = i + 1;
        }
        self.line.above = self.line.above.max(above);
        self.line.below = self.line.below.max(below);
        self.fit_band();
        next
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

    /// What `words` take above and below the baseline, with the inline boxes among them from the
    /// aside `next` on.
    fn extent(&mut self, words: &Range<usize>, next: usize) -> (f32, f32) {
        let (mut above, mut below) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut add = |a: f32, b: f32| (above, below) = (above.max(a), below.max(b));
        for word in &self.run.words[words.clone()] {
            let inline = &self.inlines.all[word.inline];
            add(inline.above, inline.below);
            if let Piece::Atom(id, baseline) = word.piece {
                let height = self.tree.get(id).dimensions.margin_box().height;
                add(baseline, height - baseline);
            }
        }
        for a in self.run.asides[next..]
            .iter()
            .take_while(|a| a.word < words.end)
        {
            if let What::Open { node, .. } = a.what {
                let inline = self.inlines.find(node, self.cx);
                add(
                    self.inlines.all[inline].above,
                    self.inlines.all[inline].below,
                );
            }
        }
        (above, below)
    }

    /// Whether `words`, with the floats among them from the aside `next` on, have room after
    /// `space` at the end of the line, `avail` wide.
    fn fits(&self, words: &Range<usize>, mut next: usize, space: bool, mut avail: f32) -> bool {
        let mut pen = self.line.pen;
        words.clone().all(|i| {
            while let Some(a) = self.run.asides.get(next).filter(|a| a.word == i) {
                if let What::Out(id) = a.what
                    && self.tree.get(id).level == Level::Float
                {
                    let r = self.tree.get(id).dimensions.margin_box();
                    if r.height > 0.0 && self.fits_beside(id, pen.end(), avail) {
                        avail -= r.width;
                    }
                }
                next += 1;
            }
            let word = &self.run.words[i];
            if i == words.start && space {
                // A float right after the space does not need that.
                pen.space(word);
            }
            pen.put(word, word.width);
            pen.end() <= avail + FITS
        })
    }

    /// Take the aside `k` at the end of the line so far.
    fn meet(&mut self, k: usize) {
        let Aside { word, what, .. } = self.run.asides[k];
        match what {
            What::Open { node, .. } => {
                let inline = self.inlines.find(node, self.cx);
                self.include(inline);
            }
            What::Out(id) => {
                // The inline box it is in is on this line, too, even if none of its words are.
                let around = self.inlines.around(self.tree.get(id).style, self.cx);
                self.include(around);
                self.line.outs.push((word, id, self.line.pen.end()));
                if self.tree.get(id).level == Level::Float {
                    self.meet_float(id);
                }
            }
        }
    }

    /// Make the line as high as the inline box `i` needs.
    fn include(&mut self, i: usize) {
        let inline = &self.inlines.all[i];
        self.line.above = self.line.above.max(inline.above);
        self.line.below = self.line.below.max(inline.below);
        self.fit_band();
    }

    /// Place a float beside the line so far, or have it wait for the end of the line, if it does not
    /// fit there or has to be below an earlier one.
    fn meet_float(&mut self, id: BoxId) {
        if self.line.words.is_empty() || self.fits_beside(id, self.line.pen.end(), self.line.avail)
        {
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
        let strut = &self.inlines.all[0];
        self.line = Line {
            words: word..word,
            top,
            above: strut.above,
            below: strut.below,
            ..Line::default()
        };
        self.at = self.cb.content.y + top;
        self.band_height = self.line.height();
        self.set_band();
    }

    /// Put the line below the others, the floats that wait below it, and an empty line there. That
    /// goes below the floats that `clear`, of a `<br>`, names.
    fn end_line(&mut self, clear: Clear) {
        let line = std::mem::take(&mut self.line);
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

    /// Make the `LineBox`es with absolute geometry, and move what is in them to its place. Returns
    /// them, and what is out of the flow after the last one.
    fn place(mut self, container: BoxStyleRef, cb_height: Option<f32>) -> Vec<BoxId> {
        let element = container.node();
        let align = style_of(self.cx.styled, BoxStyleRef::Node(element)).text_align;
        let mut children: Vec<BoxId> = Vec::with_capacity(self.lines.len());
        for line in std::mem::take(&mut self.lines) {
            let mut line_box = LayoutBox::new(BoxKind::LineBox, BoxStyleRef::Anonymous(element));
            line_box.baseline = line.above;
            line_box.dimensions.content = Rect {
                x: self.cb.content.x + line.left,
                y: self.cb.content.y + line.top,
                width: line.avail,
                height: line.height(),
            };
            if let Some(id) = self.run.marker.filter(|_| children.is_empty()) {
                self.place_marker(id, &line_box, container);
                line_box.children.push(id);
            }
            let start = line_box.dimensions.content.x + line.shift(align);
            let mut outs = line.outs.iter().peekable();
            for i in line.words.clone() {
                while let Some(out) = outs.next_if(|o| o.0 <= i) {
                    self.place_out(out, &line, start, cb_height);
                    line_box.children.push(out.1);
                }
                let next = Some(i + 1).filter(|n| line.words.contains(n));
                line_box
                    .children
                    .extend(self.place_word(i, next, &line, start, cb_height));
            }
            for out in outs {
                self.place_out(out, &line, start, cb_height);
                line_box.children.push(out.1);
            }
            children.push(self.tree.push(line_box));
        }
        let rest = std::mem::take(&mut self.line);
        let start = self.cb.content.x + rest.left + rest.shift(align);
        for out in &rest.outs {
            self.place_out(out, &rest, start, cb_height);
            children.push(out.1);
        }
        children
    }

    /// Hang the marker `id` left of the border box of its list item, on the baseline of `line`. The
    /// item can be further out than `container`, which has the lines. As in Chrome, floats that were
    /// there before the item move the marker, but not those in it, nor what the boxes between the
    /// two do.
    // shortcut: with a float before `container` in the item, those outside do not move it either; tell
    // them apart when the box of the item can be found from here.
    fn place_marker(&mut self, id: BoxId, line: &LayoutBox, container: BoxStyleRef) {
        let is_box = matches!(container, BoxStyleRef::Node(_));
        let element = container.node();
        let marker = self.tree.get(id);
        let li = marker.style.node();
        let style = style_of(self.cx.styled, marker.style);
        let font = FontQuery::of(&style);
        let m = self.cx.m.line_metrics(&font);
        let (gap, width) = match marker_symbol(style.list_style_type, m.ascent) {
            Some((offset, size)) => (offset + 7.0 - size, size),
            // A number has a space after it.
            None => {
                let text = marker.text.as_deref().unwrap_or_default();
                let measure = |t: &str| self.cx.m.measure(t, &font);
                (measure(" "), measure(text))
            }
        };

        // The content box of the item, from the boxes in it.
        let mut content = self.cb.content;
        let (mut dx, mut dy) = (0.0, 0.0);
        let mut node = element;
        if element != li && is_box {
            let style = style_of(self.cx.styled, BoxStyleRef::Node(element));
            content = self.cb.margin_box();
            (dx, dy) = relative_offset(&style, content.width, None);
            node = self.cx.doc.parent(element).unwrap_or(li);
        }
        while node != li {
            let style = style_of(self.cx.styled, BoxStyleRef::Node(node));
            let (mut d, cb_width) = edges_around(&style, content.width);
            d.content = content;
            content = d.margin_box();
            let (x, y) = relative_offset(&style, cb_width, None);
            (dx, dy) = (dx + x, dy + y);
            node = self.cx.doc.parent(node).unwrap_or(li);
        }
        let d = if element == li && is_box {
            self.cb
        } else {
            edges_around(&style, content.width).0
        };

        let baseline = line.dimensions.content.y + line.baseline;
        let top = baseline - extent(&style, &m).0;
        let right = content.x + content.width;
        let (left, _) = self.floats.band(top, 0.0, content.x, right);
        let moved = if has_float_before(li, element, self.cx) {
            0.0
        } else {
            (left.min(self.first_left) - content.x).max(0.0)
        };
        let edge = content.x - d.padding.left - d.border.left + moved;
        self.tree.get_mut(id).dimensions.content = Rect {
            x: edge - width - gap - dx,
            y: baseline - m.ascent - dy,
            width,
            height: m.ascent + m.descent,
        };
    }

    /// Place the word `i` of `line`, whose words start at `start`, before the word `next`. Returns
    /// its box.
    fn place_word(
        &mut self,
        i: usize,
        next: Option<usize>,
        line: &Line,
        start: f32,
        cb_height: Option<f32>,
    ) -> Option<BoxId> {
        let word = &mut self.run.words[i];
        let inline = &self.inlines.all[word.inline];
        let baseline = self.cb.content.y + line.top;
        let x = start + word.x + inline.offset.0;
        match std::mem::replace(&mut word.piece, Piece::Break) {
            Piece::Break => None,
            Piece::Text(text) => {
                let mut run = LayoutBox::new(BoxKind::TextRun, word.style);
                run.text = Some(text);
                run.dimensions.content = Rect {
                    x,
                    y: baseline + (line.above - inline.ascent) + inline.offset.1,
                    width: word.width,
                    height: inline.ascent + inline.descent,
                };
                let next = next.map(|n| &self.run.words[n]);
                if let Some(next) = next.filter(|n| !matches!(n.piece, Piece::Break))
                    && let Some(space) = next.space_before
                {
                    run.trail = next.space;
                    run.trail_decorations = shared_decorations(self.cx.styled, run.style, space);
                }
                Some(self.tree.push(run))
            }
            Piece::Atom(id, ascent) => {
                let from = self.tree.get(id).dimensions.margin_box();
                let y = baseline + (line.above - ascent) + inline.offset.1;
                translate(self.tree, id, x - from.x, y - from.y);
                let cb_width = self.cb.content.width;
                move_relative(self.tree, id, cb_width, cb_height, self.cx.styled);
                Some(id)
            }
        }
    }

    /// Give a float its relative offsets, or a `Positioned` box its static position: an inline-level
    /// one is where it was met, and a block has a line of its own, if there is something before it.
    fn place_out(
        &mut self,
        &(word, id, x): &(usize, BoxId, f32),
        line: &Line,
        start: f32,
        cb_height: Option<f32>,
    ) {
        let b = self.tree.get(id);
        let around = self.inlines.around(b.style, self.cx);
        let (dx, dy) = self.inlines.all[around].offset;
        if b.level == Level::Float {
            translate(self.tree, id, dx, dy);
            let cb_width = self.cb.content.width;
            move_relative(self.tree, id, cb_width, cb_height, self.cx.styled);
            return;
        }
        let is_inline = matches!(
            style_of(self.cx.styled, b.style).display,
            Display::Inline | Display::InlineBlock | Display::InlineFlex | Display::InlineTable
        );
        let (x, down) = if is_inline {
            (start + x, 0.0)
        } else if word > line.words.start {
            (self.cb.content.x, line.height())
        } else {
            (self.cb.content.x, 0.0)
        };
        let y = self.cb.content.y + line.top + down;
        set_static_position(self.tree, id, x + dx, y + dy);
    }
}

/// How many of the decorations of the text `run` go on over a space in the text `space`.
fn shared_decorations(styled: &StyledTree, run: BoxStyleRef, space: BoxStyleRef) -> usize {
    let of = |r: BoxStyleRef| {
        let style = styled.get(r.node());
        style
            .and_then(|s| s.decorations.as_deref())
            .map_or(&[][..], |d| &d[..])
    };
    let both = of(run).iter().zip(of(space));
    both.take_while(|(a, b)| a == b).count()
}

/// Whether there is a left float in the list item `li` before the box of `element`.
fn has_float_before<M: TextMeasurer>(li: NodeId, element: NodeId, cx: &Cx<M>) -> bool {
    let mut stack = vec![li];
    while let Some(node) = stack.pop().filter(|n| *n != element) {
        let style = style_of(cx.styled, BoxStyleRef::Node(node));
        if style.display == Display::None {
            continue;
        }
        if node != li && style.float == Float::Left {
            return true;
        }
        stack.extend(cx.doc.children(node).into_iter().rev());
    }
    false
}

/// The edges of a block whose content is `width` wide, and the width of its containing block.
// shortcut: it fills that block, also with a `width` of its own, and `auto` margins are 0; read the
// box when it can be found from what is in it.
fn edges_around(style: &ComputedStyle, width: f32) -> (Dimensions, f32) {
    let outside = |cb_width: f32| {
        let d = edges(style, cb_width);
        d.margin_box().width
    };
    // Of a long one, as each edge is cut.
    let part = (outside(4096.0) - outside(0.0)) / 4096.0;
    let cb_width = nearest((width + outside(0.0)) / (1.0 - part).max(0.1));
    (edges(style, cb_width), cb_width)
}

/// The `(min, max)` widths of the inline children, without making lines. For `content_widths`.
/// `height` is what percentages of a height are of.
pub(crate) fn inline_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    container: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let is_block = |c: &BoxId| tree.get(*c).level == Level::Block;
    if tree.get(container).children.iter().any(is_block) {
        // Not lines: as wide as there is room.
        return (0.0, f32::INFINITY);
    }
    let mut run = Run::of(tree, container, cx.doc);
    let mut inlines = Inlines::new(tree.get(container).style.node(), (0.0, None), cx);
    // The words that stay together, the line so far, the floats beside each other since the last
    // `clear`, and the widest such row on the line.
    let (mut together, mut line) = (Pen::default(), Pen::default());
    let (mut row, mut beside) = (0.0f32, 0.0f32);
    let (mut min, mut max) = (0.0f32, 0.0f32);
    let mut last_float = Clear::None;
    let mut asides = run.asides.iter().peekable();
    let mut starts = true;
    for i in 0..=run.words.len() {
        while let Some(aside) = asides.next_if(|a| a.word == i) {
            let What::Out(id) = aside.what else { continue };
            if tree.get(id).level != Level::Float {
                continue;
            }
            let (float, clear) = {
                let style = style_of(cx.styled, tree.get(id).style);
                (style.float, style.clear)
            };
            let (narrow, wide) = outer_widths(tree, id, height, None, cx);
            min = min.max(narrow);
            // Below the last one, as Chrome has it. All of the line can be beside either.
            if last_float != Clear::None && (clear == last_float || clear == Clear::Both) {
                row = 0.0;
            }
            row += wide.max(0.0);
            beside = beside.max(row);
            last_float = match float {
                Float::Right => Clear::Right,
                _ => Clear::Left,
            };
            max = max.max(line.end() + beside);
        }
        let glued = i < run.words.len() && run.is_glued(i);
        let Some(word) = run.words.get_mut(i) else {
            break;
        };
        if matches!(word.piece, Piece::Break) {
            (line, row, beside) = (Pen::default(), 0.0, 0.0);
            (last_float, starts) = (Clear::None, true);
            continue;
        }
        inlines.size(word, cx);
        let (narrow, wide) = match word.piece {
            Piece::Atom(id, _) => outer_widths(tree, id, height, None, cx),
            _ => (word.width, word.width),
        };
        if !glued {
            together = Pen::default();
        }
        together.put(word, narrow);
        min = min.max(together.end());
        if !starts && word.space_before.is_some() {
            line.space(word);
        }
        line.put(word, wide);
        max = max.max(line.end() + beside);
        starts = false;
    }
    (min, max.max(min))
}

/// The `(min, max)` widths of the margin box of a box whose width follows its content, for the
/// widths of the box it is in. Percentages, which are of that one, count as `auto`, and as 0 at the
/// edges. Those of a height are of `cb_height`, if it is known. `height` is a content height that is
/// given in place of its own.
pub(crate) fn outer_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb_height: Option<f32>,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let b = tree.get(id);
    let (limits, outside, height) = {
        let style = style_of(cx.styled, b.style);
        let d = edges(&style, 0.0);
        let pb = d.padding.left + d.padding.right + d.border.left + d.border.right;
        let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
        let outside = d.margin.left + pb + d.margin.right;
        if b.kind == BoxKind::Image {
            let natural = cx.images.get(b.style.node());
            let (width, _) = match height {
                Some(h) => replaced_size(&with_height(&style, h, pb_v), natural, None, None),
                None => replaced_size(&style, natural, None, cb_height),
            };
            // It gives way to a percentage, down to its minimum (CSS Sizing 3 §5.2.2).
            let gives_way = style.width.has_percent() || style.max_width.has_percent();
            let min = if gives_way {
                width_limits(&style, None, pb).min
            } else {
                width
            };
            return (min + outside, width + outside);
        }
        // Percentages in an anonymous block are of the box around it.
        let height = match b.kind {
            BoxKind::AnonymousBlock => cb_height,
            _ => height.or(height_limits(&style, cb_height, pb_v).known()),
        };
        (width_limits(&style, None, pb), outside, height)
    };
    let (min, max) = match limits.size {
        Some(size) => (size, size),
        None => {
            let widths = content_widths(tree, id, height, cx);
            (widths.min, widths.max)
        }
    };
    (limits.clamp(min) + outside, limits.clamp(max) + outside)
}

/// The style of an image whose content is `height` high.
fn with_height(style: &ComputedStyle, height: f32, pb_v: f32) -> ComputedStyle {
    let outside = match style.box_sizing {
        BoxSizing::ContentBox => 0.0,
        BoxSizing::BorderBox => pb_v,
    };
    let mut style = style.clone();
    style.height = Length::Px(height + outside);
    (style.min_height, style.max_height) = (Length::Auto, Length::Auto);
    style
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::absolute::layout_absolutes;
    use crate::block::layout_block;
    use crate::boxtree::build_box_tree;
    use crate::{DefaultMeasurer, ImageSizes, Viewport};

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

    fn all(tree: &BoxTree) -> Vec<String> {
        let ids = tree.preorder().into_iter();
        ids.map(|b| format!("{b:?} {:?}", tree.get(b))).collect()
    }

    const CSS: &str = "div{font-size:10px;line-height:12px} .f{float:left;width:30px;height:17px}
        .g{float:right;clear:left;width:25%;margin:2px} .h{font-size:20px} .j{line-height:31px}
        .k{display:inline-block;margin:3px 1px} .l{display:inline-block;width:70px}
        .m{position:relative;top:10%} .n{position:absolute} .o{clear:both} .p{height:50%}
        img{max-width:90%}";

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
                _ => pick(n, &["", "h", "j", "m", "h j"]),
            };
            let inside = random_run(n, depth - 1);
            out += &format!("<{tag} class='{class}'>{inside}</{tag}>");
        }
        out
    }

    #[test]
    fn lines_measure_as_they_are_placed() {
        let mut n = 7;
        for _ in 0..400 {
            let html = random_run(&mut n, 3);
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
        for (display, want) in [("inline-flex", 5.0), ("inline-block", 11.0)] {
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
            .q{max-width:50%} .n{margin-left:-50px}";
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
        ] {
            on_a(html, css, |tree, a, cx| {
                assert_eq!(inline_widths(tree, a, None, cx), (min, max), "{html}");
            });
        }
    }

    #[test]
    fn a_line_fits_in_the_width_of_its_content() {
        let mut n = 3;
        for _ in 0..300 {
            // Without line breaks, percentages and boxes that go below others.
            let html = random_run(&mut n, 2)
                .replace("<br>", "")
                .replace("<br class=o>", "");
            let css = ".g{clear:none;width:20px} img{max-width:none} .m{top:0}";
            let lines = on_a(&html, &format!("{CSS} {css}"), |tree, a, cx| {
                let (_, max) = inline_widths(tree, a, None, cx);
                lay(tree, a, Pass::Place, max, cx).2
            });
            assert!(lines <= 1, "{lines}: {html}");
        }
    }
}
