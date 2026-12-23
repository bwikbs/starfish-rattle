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

use starfish_dom::NodeId;
use starfish_style::{Clear, ComputedStyle, LineHeight, TextAlign};

use crate::Cx;
use crate::block::{Content, Given, Pass, layout_fitted};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, style_of};
use crate::dimensions::Dimensions;
use crate::float::{FloatContext, place_float};
use crate::measure::{FontQuery, LineMetrics, TextMeasurer};
use crate::sizes::{cut, cut_up, nearest};
use align::{Inlines, atom_baseline, extent};
use run::{Aside, Piece, Run, What, Word};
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

/// How far the marker of the list item `li` goes above its baseline.
// Apart from what nests: a style takes a lot of stack.
pub(crate) fn marker_above<M: TextMeasurer>(tree: &BoxTree, li: BoxId, cx: &Cx<M>) -> f32 {
    let style = style_of(cx.styled, tree.get(li).style);
    extent(&style, &cx.m.line_metrics(&FontQuery::of(&style))).0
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::absolute::layout_absolutes;
    use crate::block::{Laid, layout_block};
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
