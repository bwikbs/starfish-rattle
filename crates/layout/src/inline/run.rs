// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The inline children of a block as a list of words.

use starfish_dom::NodeId;
use starfish_style::{Clear, StyledTree, WhiteSpace, WordBreak};

use crate::Cx;
use crate::boxtree::{
    BoxId, BoxKind, BoxStyleRef, BoxTree, Level, inline_edges, style_of, white_space,
};
use crate::linebreak::may_break;
use crate::measure::TextMeasurer;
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
    /// From the start of the line.
    pub(super) x: f32,
    /// Of a tab the width of a space, until it is on a line.
    pub(super) width: f32,
    /// How much of `width` is white space at the end that can go over the end of the line: all of a
    /// word of nothing else, for which this can be more.
    pub(super) hang: f32,
}

impl Word {
    pub(super) fn is_tab(&self) -> bool {
        matches!(&self.piece, Piece::Text(t) if t.is_empty())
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
    // `node` is for the pieces that are painted, which the package INLINEBOX makes.
    #[allow(dead_code)]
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
}

/// `(white-space, word-break)`.
fn wrapping(styled: &StyledTree, r: BoxStyleRef) -> (WhiteSpace, WordBreak) {
    let style = styled.get(r.node());
    style.map_or((WhiteSpace::Normal, WordBreak::Normal), |s| {
        (s.white_space, s.word_break)
    })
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
        run.collect(tree, container, width, cx);
        run
    }

    /// Flatten the inline subtree of `id`.
    fn collect<M: TextMeasurer>(&mut self, tree: &BoxTree, id: BoxId, width: f32, cx: &Cx<M>) {
        let wraps = white_space(cx.styled, tree.get(id).style.node()).wraps();
        for child in &tree.get(id).children {
            let b = tree.get(*child);
            if matches!(b.level, Level::Float | Level::Positioned) {
                self.positioned += usize::from(b.level == Level::Positioned);
                self.aside(What::Out(*child));
                continue;
            }
            match b.kind {
                BoxKind::TextRun => {
                    let how = wrapping(cx.styled, b.style);
                    let mut bits = Vec::new();
                    split(b.text.as_deref().unwrap_or_default(), how.0, &mut bits);
                    for bit in bits {
                        match bit {
                            Bit::Word(text) => self.text(text, b.style, how),
                            Bit::Newline => self.word(Piece::Break(None), b.style, true),
                            Bit::Space => {
                                let at = self.words.len();
                                if let Some(aside) = self.asides.last_mut().filter(|a| a.word == at)
                                {
                                    aside.before_space = true;
                                }
                                self.pending_space = self.pending_space.or(Some(b.style));
                                self.spaced = Some(self.spaced == Some(true) || how.0.wraps());
                            }
                        }
                    }
                }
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
                    self.can_end |= wraps;
                    self.closed |= !wraps && white_space(cx.styled, node).wraps();
                }
                BoxKind::InlineBlock | BoxKind::Image => {
                    let can_break = match self.spaced {
                        Some(spaced) => spaced,
                        None => self.can_end,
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

    /// Add a `Bit::Word`.
    fn text(&mut self, text: &str, style: BoxStyleRef, how: (WhiteSpace, WordBreak)) {
        let wraps = how.0.wraps();
        let is_space = |c: char| c == '\t' || how.0.keeps_spaces() && c == ' ';
        let first = text.chars().next().unwrap_or_default();
        let last = self.words.last().map(|w| &w.piece);
        let can_break = if is_space(first) && wraps {
            // No line ends before white space that stays, but after it.
            false
        } else {
            match (self.spaced, last) {
                // After the box, and before the space.
                (Some(spaced), Some(Piece::Atom(..))) => spaced || self.can_end,
                (Some(spaced), _) => spaced || self.closed,
                (None, Some(Piece::Text(_))) if self.closed && is_space(first) => true,
                (None, Some(Piece::Text(last))) => {
                    let mut last = last.chars().rev();
                    let a = last.next();
                    self.can_end && a.is_some_and(|a| may_break(last.next(), a, first, how.1))
                }
                (None, _) => self.can_end,
            }
        };
        let text = if text == "\t" { "" } else { text };
        self.word(Piece::Text(text.to_string()), style, can_break);
        if text.is_empty() || text.ends_with(is_space) {
            self.spaced = Some(wraps);
        }
        self.can_end = wraps;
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
        (self.spaced, self.closed) = (None, false);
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
            x: 0.0,
            width: 0.0,
            hang: 0.0,
        });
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
