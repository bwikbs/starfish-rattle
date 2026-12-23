// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The inline children of a block as a list of words.

use starfish_dom::{Document, NodeId};

use crate::boxtree::{BoxId, BoxKind, BoxStyleRef, BoxTree, Level};

/// What a line is filled with.
pub(super) enum Piece {
    Text(String),
    /// An `InlineBlock` or `Image`, and its baseline from the top of its margin box.
    Atom(BoxId, f32),
    /// `<br>`. It ends its line.
    Break,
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
    /// From the start of the line.
    pub(super) x: f32,
    pub(super) width: f32,
}

/// What takes no room between the words.
#[derive(Clone, Copy)]
pub(super) struct Aside {
    /// The index of the word after it.
    pub(super) word: usize,
    pub(super) what: What,
    /// Whether the space before that word, if there is one, is before this, too.
    pub(super) after_space: bool,
}

#[derive(Clone, Copy)]
pub(super) enum What {
    /// The start of an inline box, which counts for the height of its line even if it is `empty`: if
    /// it has nothing in it but floats.
    Open { node: NodeId, empty: bool },
    /// A `Float` or `Positioned` box.
    Out(BoxId),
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
}

impl Run {
    pub(super) fn of(tree: &BoxTree, container: BoxId, doc: &Document) -> Run {
        let mut run = Run::default();
        run.collect(tree, container, doc);
        run
    }

    /// Flatten the inline subtree of `id`. Inline boxes only pass on their content (they have no box
    /// model of their own).
    pub(super) fn collect(&mut self, tree: &BoxTree, id: BoxId, doc: &Document) {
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

    pub(super) fn word(&mut self, piece: Piece, style: BoxStyleRef) {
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

    pub(super) fn aside(&mut self, what: What) {
        self.asides.push(Aside {
            word: self.words.len(),
            what,
            after_space: self.pending_space.is_some(),
        });
    }

    /// Whether no line ends between the word `i` and the one before it: one does so only at a space
    /// or an atomic box.
    pub(super) fn is_glued(&self, i: usize) -> bool {
        let text = |i: usize| matches!(self.words[i].piece, Piece::Text(_));
        i > 0 && self.words[i].space_before.is_none() && text(i) && text(i - 1)
    }
}
