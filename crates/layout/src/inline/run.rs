// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The inline children of a block as a list of words.

use starfish_dom::{Mode, NodeId};
use starfish_style::{Clear, Length, OverflowWrap, StyledTree, WhiteSpace, WordBreak};

use crate::Cx;
use crate::boxtree::{
    BoxId, BoxKind, BoxStyleRef, BoxTree, LayoutBox, Level, TablePart, inline_edges, style_of,
    white_space,
};
use crate::linebreak::{Place, Reader};
use crate::measure::{FontQuery, TextMeasurer};
use crate::text::{Bit, split};

/// What a line is filled with.
pub(super) enum Piece {
    /// A tab is one without chars.
    Text(String),
    /// An `InlineBlock` or `Image`, and its baseline from the top of its margin box.
    Atom(BoxId, f32),
    /// The end of a line: a newline that stays, or a `<br>` with its `clear`.
    Break(Option<Clear>),
}

/// A word, atomic box or line break of the flattened inline content.
pub(super) struct Word {
    pub(super) piece: Piece,
    pub(super) style: BoxStyleRef,
    /// The run whose collapsed whitespace is right before this word.
    pub(super) space_before: Option<BoxStyleRef>,
    /// The innermost inline box around it, in `Inlines::all`.
    pub(super) inline: usize,
    /// How wide `space_before` is.
    pub(super) space: f32,
    /// Whether the space is in one text with the word before it, and the word with the space or,
    /// without one, with the word before it.
    pub(super) space_goes_on: bool,
    pub(super) goes_on: bool,
    /// Whether a line can end before this.
    pub(super) can_break: bool,
    /// Whether it can only where the words that stay together are too long for any line, by which
    /// `overflow-wrap`.
    pub(super) splits: OverflowWrap,
    /// Whether it is the rest of a longer word of the text, of which the one before is a part, too.
    pub(super) is_rest: bool,
    /// From the start of the line.
    pub(super) x: f32,
    /// How far the baseline of `inline` is above that of the line.
    pub(super) rise: f32,
    /// Of a tab the width of a space, until it is on a line.
    pub(super) width: f32,
    /// How wide a part of a longer word is if a line ends after it: without the kerning with the next
    /// part, or with a hyphen. Its `width` is that in the word.
    pub(super) at_end: Option<f32>,
    /// How much of `width` is white space at the end that can go over the end of the line: all of a
    /// word of nothing else, for which this can be more.
    pub(super) hang: f32,
}

impl Word {
    pub(super) fn is_tab(&self) -> bool {
        matches!(&self.piece, Piece::Text(t) if t.is_empty())
    }

    /// Whether it ends with one, which is seen where a line ends after it.
    pub(super) fn has_soft_hyphen(&self) -> bool {
        matches!(&self.piece, Piece::Text(t) if t.ends_with(SOFT_HYPHEN))
    }

    /// The white space at the end of a line that had `hang` of it before this word, which is `width`
    /// wide there. `space_too`: the space before it is on the line.
    pub(super) fn hang_after(&self, hang: f32, width: f32, space_too: bool) -> f32 {
        if self.hang < width {
            self.hang
        } else {
            hang + if space_too { self.space } else { 0.0 } + width
        }
    }
}

/// What is between the words.
#[derive(Clone, Copy)]
pub(super) struct Aside {
    /// The index of the word after it.
    pub(super) word: usize,
    pub(super) what: What,
    /// Whether the space before that word, if there is one, is before this, too.
    pub(super) after_space: bool,
    /// Whether there is more white space, which is dropped, right after this.
    pub(super) before_space: bool,
}

#[derive(Clone, Copy)]
pub(super) enum What {
    /// The start of an inline box, which counts for the height of its line even if it is `empty`: if
    /// it has nothing in it but floats. `edge` is its left margin, border and padding.
    Open {
        node: NodeId,
        empty: bool,
        edge: f32,
    },
    /// The end of one, with those on the right.
    Close { node: NodeId, edge: f32 },
    /// A `Float` or `Positioned` box.
    Out(BoxId),
}

impl What {
    /// How much room it takes on the line.
    pub(super) fn edge(self) -> f32 {
        match self {
            What::Open { edge, .. } | What::Close { edge, .. } => edge,
            What::Out(_) => 0.0,
        }
    }
}

/// The inline children of a block, flattened, in document order.
#[derive(Default)]
pub(super) struct Run {
    pub(super) words: Vec<Word>,
    pub(super) asides: Vec<Aside>,
    pub(super) marker: Option<BoxId>,
    /// Threads collapsed whitespace across the text boxes: a leading or trailing space sets it so
    /// that the next word records the space, even though that word may live in a different box. Of
    /// spaces that meet, the first one stays (CSS Text 3 §4.1.1).
    pub(super) pending_space: Option<BoxStyleRef>,
    /// The number of `Positioned` boxes.
    pub(super) positioned: usize,
    /// Whether there is white space, which stays or not, right after the last word, and if so
    /// whether a line can end there.
    spaced: Option<bool>,
    /// Whether the style lets a line end after the last word without that.
    can_end: bool,
    /// Whether an inline box in which lines end was closed since the last word, in one where they do
    /// not. One can end there, too, but only before a space (as in Chrome).
    closed: bool,
    /// Whether there was a `<wbr>` since the last word.
    after_wbr: bool,
    /// The last chars, if the last word is a text, and what its element lets lines do.
    reader: Reader,
    last: Wrapping,
    /// What `chars_after` says of the texts to come, the next one last.
    after: Vec<Option<char>>,
    /// Whether `overflow-wrap` lets lines end in some word.
    splits: bool,
}

/// What an element lets the lines do in its texts.
#[derive(Clone, Copy)]
struct Wrapping {
    space: WhiteSpace,
    word: WordBreak,
    overflow: OverflowWrap,
}

impl Default for Wrapping {
    fn default() -> Wrapping {
        Wrapping {
            space: WhiteSpace::Normal,
            word: WordBreak::Normal,
            overflow: OverflowWrap::Normal,
        }
    }
}

impl Wrapping {
    fn of(styled: &StyledTree, r: BoxStyleRef) -> Wrapping {
        let style = styled.get(r.node());
        style.map_or(Wrapping::default(), |s| Wrapping {
            space: s.white_space,
            word: s.word_break,
            overflow: s.overflow_wrap,
        })
    }

    /// Where a word of its text can be cut if it is too long.
    fn splits(self) -> OverflowWrap {
        match self.space.wraps() {
            true => self.overflow,
            false => OverflowWrap::Normal,
        }
    }
}

/// Seen as a `HYPHEN` where a line ends after it.
pub(super) const SOFT_HYPHEN: char = '\u{ad}';
// shortcut: Chrome takes `-` if the font has none; ask for the glyph when such a font is used.
pub(super) const HYPHEN: &str = "\u{2010}";

/// How wide that is. `letter-spacing` does not count for it.
pub(super) fn hyphen_width<M: TextMeasurer>(font: &FontQuery, cx: &Cx<M>) -> f32 {
    let font = FontQuery {
        letter_spacing: 0.0,
        ..*font
    };
    cx.m.measure(HYPHEN, &font)
}

/// The parts of `text` between the byte offsets `cuts`: each with its width in the text, and that at
/// the end of a line. Whatever their number, all of the text is measured only twice.
fn parts<'a, M: TextMeasurer>(
    text: &'a str,
    cuts: &[usize],
    style: BoxStyleRef,
    cx: &Cx<M>,
) -> Vec<(&'a str, f32, f32)> {
    let style = style_of(cx.styled, style);
    let font = FontQuery::of(&style);
    let mut widths = cx.m.char_widths(text, &font).into_iter();
    let mut from = 0;
    let mut out = Vec::with_capacity(cuts.len() + 1);
    for to in cuts.iter().copied().chain([text.len()]) {
        let part = &text[from..to];
        let of = widths.by_ref().take(part.chars().count());
        let width = of.fold(0.0, |sum, w| sum + w);
        let mut at_end = cx.m.measure(part, &font);
        if part.ends_with(SOFT_HYPHEN) {
            at_end += hyphen_width(&font, cx);
        }
        out.push((part, width, at_end));
        from = to;
    }
    out
}

/// The char after each text in the lines of `id`, the last text first: the first one of the next text,
/// if nothing but the edges of inline boxes and what is out of the flow is between them.
fn chars_after<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Vec<Option<char>> {
    let mut out = Vec::new();
    let mut after = None;
    // From the end on.
    let mut stack = tree.get(id).children.clone();
    while let Some(id) = stack.pop() {
        let b = tree.get(id);
        let tag = cx.doc.tag_name(b.style.node());
        match b.kind {
            _ if matches!(b.level, Level::Float | Level::Positioned) => {}
            BoxKind::TextRun => {
                out.push(after);
                after = b.text.as_deref().and_then(|t| t.chars().next());
            }
            // In an `svg` also a `wbr` has children.
            BoxKind::InlineBox if tag != Some("br") => {
                after = after.filter(|_| tag != Some("wbr"));
                stack.extend_from_slice(&b.children);
            }
            _ => after = None,
        }
    }
    out
}

impl Run {
    /// `width` is that of the containing block.
    pub(super) fn of<M: TextMeasurer>(
        tree: &BoxTree,
        container: BoxId,
        width: f32,
        cx: &Cx<M>,
    ) -> Run {
        let mut run = Run::default();
        run.after = chars_after(tree, container, cx);
        run.collect(tree, container, width, cx);
        run
    }

    /// In quirks mode the least width of a cell with `width: auto` has no line that ends right after an image,
    /// or before one that follows a text (Quirks Mode 3.7, as in Chrome).
    #[inline(never)]
    pub(super) fn keep_images<M: TextMeasurer>(&mut self, tree: &BoxTree, id: BoxId, cx: &Cx<M>) {
        let b = tree.get(id);
        if cx.doc.mode != Mode::Quirks
            || b.part != Some(TablePart::Cell)
            || style_of(cx.styled, b.style).width != Length::Auto
        {
            return;
        }
        let is_image = |w: &Word| {
            matches!(w.piece, Piece::Atom(..)) && cx.images.get(w.style.node()).is_some()
        };
        for i in 1..self.words.len() {
            let (last, word) = (&self.words[i - 1], &self.words[i]);
            let is_beside = match last.piece {
                Piece::Atom(..) => is_image(last),
                Piece::Text(_) => is_image(word),
                Piece::Break(_) => false,
            };
            if is_beside && word.space_before.is_none() && !matches!(word.piece, Piece::Break(_)) {
                self.words[i].can_break = false;
            }
        }
    }

    /// Flatten the inline subtree of `id`.
    fn collect<M: TextMeasurer>(&mut self, tree: &BoxTree, id: BoxId, width: f32, cx: &Cx<M>) {
        let how = Wrapping::of(cx.styled, BoxStyleRef::Node(tree.get(id).style.node()));
        let wraps = how.space.wraps();
        for child in &tree.get(id).children {
            let b = tree.get(*child);
            if matches!(b.level, Level::Float | Level::Positioned) {
                self.positioned += usize::from(b.level == Level::Positioned);
                self.aside(What::Out(*child));
                continue;
            }
            match b.kind {
                BoxKind::TextRun => self.text_box(b, cx),
                BoxKind::InlineBox if cx.doc.tag_name(b.style.node()) == Some("br") => {
                    let clear = style_of(cx.styled, b.style).clear;
                    self.word(Piece::Break(Some(clear)), b.style, true);
                }
                BoxKind::InlineBox => {
                    let (at, before) = (self.asides.len(), (self.words.len(), self.positioned));
                    let node = b.style.node();
                    let [left, right] = inline_edges(cx.styled, b, width);
                    if b.ends[0] {
                        self.aside(What::Open {
                            node,
                            empty: false,
                            edge: left,
                        });
                    }
                    self.collect(tree, *child, width, cx);
                    // That of a box which is split goes on.
                    if b.ends == [true; 2] {
                        let empty = before == (self.words.len(), self.positioned);
                        self.asides[at].what = What::Open {
                            node,
                            empty,
                            edge: left,
                        };
                    }
                    if b.ends[1] {
                        self.aside(What::Close { node, edge: right });
                    }
                    if !self.can_end && wraps {
                        (self.can_end, self.last) = (true, how);
                    }
                    self.after_wbr |= cx.doc.tag_name(node) == Some("wbr");
                    self.closed |= !wraps && white_space(cx.styled, node).wraps();
                }
                BoxKind::InlineBlock | BoxKind::Image => {
                    let can_break = match self.spaced {
                        Some(spaced) => spaced,
                        None => self.can_end || self.after_wbr,
                    };
                    self.word(Piece::Atom(*child, 0.0), b.style, can_break);
                    self.can_end = wraps;
                }
                BoxKind::Marker => self.marker = Some(*child),
                // `build_children` leaves no block in an inline box.
                _ => {}
            }
        }
    }

    /// Add the text `b`.
    // Apart from `collect`, which nests: it takes a lot of stack.
    fn text_box<M: TextMeasurer>(&mut self, b: &LayoutBox, cx: &Cx<M>) {
        let how = Wrapping::of(cx.styled, b.style);
        let mut bits = Vec::new();
        split(b.text.as_deref().unwrap_or_default(), how.space, &mut bits);
        let after = self.after.pop().flatten();
        let last = bits.len().saturating_sub(1);
        for (i, bit) in bits.into_iter().enumerate() {
            match bit {
                Bit::Word(text) => {
                    let after = after.filter(|_| i == last);
                    self.text(text, after, b.style, how, cx);
                }
                Bit::Newline => self.word(Piece::Break(None), b.style, true),
                Bit::Space => {
                    let at = self.words.len();
                    // The text starts after the triangle of a <summary>, and has no space there.
                    if let Some(last) = self.words.last()
                        && cx.doc.tag_name(last.style.node()) == Some("::marker")
                    {
                        continue;
                    }
                    if let Some(aside) = self.asides.last_mut().filter(|a| a.word == at) {
                        aside.before_space = true;
                    }
                    self.pending_space = self.pending_space.or(Some(b.style));
                    self.spaced = Some(self.spaced == Some(true) || how.space.wraps());
                }
            }
        }
    }

    /// Add a `Bit::Word`, which `next` follows in another text.
    fn text<M: TextMeasurer>(
        &mut self,
        text: &str,
        next: Option<char>,
        style: BoxStyleRef,
        how: Wrapping,
        cx: &Cx<M>,
    ) {
        let wraps = how.space.wraps();
        let is_space = |c: char| c == '\t' || how.space.keeps_spaces() && c == ' ';
        let last = self.words.last().map(|w| &w.piece);
        if self.spaced.is_some() || !matches!(last, Some(Piece::Text(_))) {
            self.reader = Reader::default();
        }
        let mut chars = text.char_indices().peekable();
        let first = chars.next().map_or('\0', |c| c.1);
        let after = chars.peek().map(|c| c.1).or(next);
        let place = self.reader.next(first, after, self.last.word);
        let mut splits = OverflowWrap::Normal;
        let can_break = if is_space(first) && wraps {
            // No line ends before white space that stays, but after it.
            false
        } else {
            match (self.spaced, last) {
                _ if self.after_wbr => true,
                // After the box, and before the space.
                (Some(spaced), Some(Piece::Atom(..))) => spaced || self.can_end,
                (Some(spaced), _) => spaced || self.closed,
                (None, Some(Piece::Text(_))) if self.closed && is_space(first) => true,
                (None, Some(Piece::Text(_))) => {
                    if self.can_end && place != Place::Inside {
                        splits = self.last.overflow;
                    }
                    self.can_end && place == Place::Free
                }
                (None, _) => self.can_end,
            }
        };
        let mut cuts = Vec::new();
        while let Some((at, c)) = chars.next() {
            let after = chars.peek().map(|c| c.1).or(next);
            if self.reader.next(c, after, how.word) == Place::Free && wraps {
                cuts.push(at);
            }
        }
        let at = self.words.len();
        if cuts.is_empty() && !text.ends_with(SOFT_HYPHEN) {
            let text = if text == "\t" { "" } else { text };
            self.word(Piece::Text(text.to_string()), style, can_break);
        } else {
            for (i, (part, width, at_end)) in parts(text, &cuts, style, cx).into_iter().enumerate()
            {
                self.word(Piece::Text(part.to_string()), style, i > 0 || can_break);
                if let Some(word) = self.words.last_mut() {
                    (word.width, word.at_end, word.is_rest) = (width, Some(at_end), i > 0);
                }
            }
        }
        self.words[at].splits = splits;
        if text == "\t" || text.ends_with(is_space) {
            self.spaced = Some(wraps);
        }
        self.can_end = wraps;
        self.last = how;
        self.splits |= how.splits() != OverflowWrap::Normal;
    }

    fn word(&mut self, piece: Piece, style: BoxStyleRef, can_break: bool) {
        let at = self.words.len();
        let last = self.words.last();
        let after_break = last.is_none_or(|w| matches!(w.piece, Piece::Break(_)));
        // A tab is a text of its own.
        let is_text = |p: &Piece| matches!(p, Piece::Text(t) if !t.is_empty());
        let last = last.filter(|w| is_text(&w.piece)).map(|w| w.style);
        // An aside ends a text.
        let (mut before, mut after) = (false, false);
        for aside in self.asides.iter().rev().take_while(|a| a.word == at) {
            (before, after) = (before || !aside.after_space, after || aside.after_space);
        }
        let space_before = self.pending_space.take();
        let is_text = is_text(&piece);
        (self.spaced, self.closed, self.after_wbr) = (None, false, false);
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
            can_break: can_break || after_break,
            splits: OverflowWrap::Normal,
            is_rest: false,
            x: 0.0,
            rise: 0.0,
            width: 0.0,
            at_end: None,
            hang: 0.0,
        });
    }

    /// How much wider the word `i` is if a line ends after it.
    pub(super) fn over(&self, i: usize) -> f32 {
        let (Some(word), Some(next)) = (self.words.get(i), self.words.get(i + 1)) else {
            return 0.0;
        };
        let ends = next.can_break || next.splits != OverflowWrap::Normal;
        // Before a space there is nothing to kern with, but the hyphen is seen if the text goes on after it.
        let goes_on = word.has_soft_hyphen()
            && next.space_before == Some(word.style)
            && next.style == word.style;
        let is_beside =
            (next.space_before.is_none() || goes_on) && !matches!(next.piece, Piece::Break(_));
        match word.at_end {
            Some(at_end) if ends && is_beside => at_end - word.width,
            _ => 0.0,
        }
    }

    /// Give each word that a ligature is cut into the same part of its width, as Chrome does.
    // shortcut: at the start of a line what is left of it keeps that, though its own glyph differs by up
    // to 1 px; measure it again there when a page breaks such words.
    pub(super) fn share_ligatures(&mut self) {
        let mut first = 0;
        for i in 0..self.words.len() {
            let word = &self.words[i];
            let is_in = word.is_rest && word.width == 0.0 && !word.has_soft_hyphen();
            if !is_in || word.at_end == Some(0.0) {
                first = i;
                continue;
            }
            // The words before have the same part of it.
            let count = (i - first) as f32;
            let share = self.words[first].width * count / (count + 1.0);
            for word in &mut self.words[first..=i] {
                word.width = share;
            }
        }
    }

    /// Cut the words, whose widths are known, at each place where `overflow-wrap` lets a line end. With a
    /// `limit` only those among words that stay together and are wider than that. Without one only those
    /// with `anywhere`, where lines can end then as they do elsewhere: for the least width.
    pub(super) fn split_words<M: TextMeasurer>(&mut self, limit: Option<f32>, cx: &Cx<M>) {
        if !self.splits {
            return;
        }
        let words = std::mem::take(&mut self.words);
        let mut new: Vec<Word> = Vec::with_capacity(words.len());
        let mut asides = self.asides.iter_mut().peekable();
        // Where the words that stay together with this one end, and whether they are too wide.
        let (mut end, mut is_wide) = (0, true);
        let width = |w: &Word| w.space + w.width.max(w.at_end.unwrap_or(0.0));
        let mut widths = words.iter().map(|w| (w.can_break, width(w)));
        let mut next = widths.next();
        let mut groups: Vec<(usize, bool)> = Vec::new();
        while let Some((_, mut width)) = next {
            end += 1;
            next = widths.next();
            while let Some((false, more)) = next {
                width += more;
                end += 1;
                next = widths.next();
            }
            groups.push((end, limit.is_none_or(|limit| width > limit)));
        }
        let mut groups = groups.into_iter();
        end = 0;
        for (i, mut word) in words.into_iter().enumerate() {
            while let Some(aside) = asides.next_if(|a| a.word == i) {
                aside.word = new.len();
            }
            if i == end {
                (end, is_wide) = groups.next().unwrap_or((usize::MAX, false));
            }
            if limit.is_none() {
                word.can_break |= word.splits == OverflowWrap::Anywhere;
            }
            let how = Wrapping::of(cx.styled, word.style).splits();
            let applies = match limit {
                Some(_) => is_wide && how != OverflowWrap::Normal,
                None => how == OverflowWrap::Anywhere,
            };
            match &word.piece {
                Piece::Text(text) if applies => {
                    let text = text.clone();
                    split_word(word, &text, limit.is_none(), how, cx, &mut new);
                }
                _ => new.push(word),
            }
        }
        for aside in asides {
            aside.word = new.len();
        }
        self.words = new;
    }

    /// Whether the aside `k` is the end of an inline box that comes right after the word `i`.
    pub(super) fn closes_after(&self, i: usize, k: usize) -> bool {
        let aside = self.asides.get(k);
        aside.is_some_and(|a| a.word == i + 1 && matches!(a.what, What::Close { .. }))
    }

    fn aside(&mut self, what: What) {
        self.asides.push(Aside {
            word: self.words.len(),
            what,
            after_space: self.pending_space.is_some(),
            before_space: false,
        });
    }
}

/// Add the least parts of `word`, which is `text`, to `out`.
fn split_word<M: TextMeasurer>(
    mut word: Word,
    text: &str,
    can_break: bool,
    how: OverflowWrap,
    cx: &Cx<M>,
    out: &mut Vec<Word>,
) {
    let mut reader = Reader::default();
    let mut cuts = Vec::new();
    for (at, c) in text.char_indices() {
        let place = reader.next(c, None, WordBreak::Normal);
        if place != Place::Inside && at > 0 {
            cuts.push(at);
        }
    }
    if cuts.is_empty() {
        return out.push(word);
    }
    // The last part is as wide as it is in the word, also as the end of a ligature.
    let over = word.at_end.map_or(0.0, |w| w - word.width);
    let parts = parts(text, &cuts, word.style, cx);
    let (total, hang, last) = (word.width, word.hang, parts.len().saturating_sub(1));
    let mut before = 0.0;
    word.hang = 0.0;
    for (i, (part, width, at_end)) in parts.into_iter().enumerate() {
        let is_last = i == last;
        let width = if is_last { total - before } else { width };
        before += width;
        let part = Word {
            piece: Piece::Text(part.to_string()),
            style: word.style,
            space_before: word.space_before.take(),
            inline: word.inline,
            space: std::mem::take(&mut word.space),
            space_goes_on: std::mem::take(&mut word.space_goes_on),
            goes_on: std::mem::replace(&mut word.goes_on, true),
            can_break: std::mem::replace(&mut word.can_break, can_break),
            splits: std::mem::replace(&mut word.splits, how),
            is_rest: std::mem::replace(&mut word.is_rest, true),
            x: 0.0,
            rise: 0.0,
            width,
            at_end: Some(if is_last { width + over } else { at_end }),
            hang: if is_last { hang } else { 0.0 },
        };
        out.push(part);
    }
}
