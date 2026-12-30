// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Turns the filled lines into boxes at their place.

use starfish_dom::NodeId;
use starfish_style::{ComputedStyle, Display, Float, StyledTree};

use super::align::{Inline, extent};
use super::run::{HYPHEN, Piece, SOFT_HYPHEN, What, hyphen_width};
use super::{Breaker, Line, Mark, Met};
use crate::Cx;
use crate::absolute::{move_relative, relative_offset, set_static_position};
use crate::boxtree::{
    BoxId, BoxKind, BoxStyleRef, LayoutBox, Level, marker_symbol, style_of, translate,
};
use crate::dimensions::{Dimensions, Rect};
use crate::measure::{FontQuery, TextMeasurer};
use crate::sizes::{edges, nearest};

/// The most `InlineBox`es of a page, as each line can have one for each element around it.
// shortcut: with more, those that come later are not painted, and absolute boxes go by the box around
// them; raise it if a page needs it.
pub(super) const MAX_FRAGMENTS: usize = 500_000;

/// An inline box that `has_box`, on the line that is being placed.
struct Fragment {
    /// In `Inlines::all`.
    inline: usize,
    /// None over `MAX_FRAGMENTS`.
    id: Option<BoxId>,
}

impl<M: TextMeasurer> Breaker<'_, '_, M> {
    /// Make the `LineBox`es with absolute geometry, and move what is in them to its place. Returns
    /// them, and what is out of the flow after the last one.
    pub(super) fn place(mut self, container: BoxStyleRef) -> Vec<BoxId> {
        let cb_height = self.inlines.cb.1;
        let element = container.node();
        let align = style_of(self.cx.styled, BoxStyleRef::Node(element)).text_align;
        let mut children: Vec<BoxId> = Vec::with_capacity(self.lines.len());
        // Those that go on from the line before, the outermost first.
        let mut open = self.open_at_start(element);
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
            for (i, rise) in &line.rises {
                self.inlines.all[*i].rise = *rise;
            }
            for f in &mut open {
                f.id = self.open_fragment(f.inline, start, false, &line);
                line_box.children.extend(f.id);
            }
            let mut met = line.met.iter().peekable();
            for i in line.words.clone() {
                while let Some(m) = met.next_if(|m| m.word <= i) {
                    let child = self.place_met(m, &line, start, cb_height, &mut open);
                    line_box.children.extend(child);
                }
                if self.run.words[i].is_rest && i > line.words.start {
                    continue;
                }
                let next = self.join(i, &line);
                line_box
                    .children
                    .extend(self.place_word(i, next, &line, start, cb_height));
            }
            for m in met {
                let child = self.place_met(m, &line, start, cb_height, &mut open);
                line_box.children.extend(child);
            }
            for f in &open {
                self.close_fragment(f, start + line.pen.end(), false);
            }
            for (i, _) in &line.rises {
                self.inlines.all[*i].rise = 0.0;
            }
            children.push(self.tree.push(line_box));
        }
        let rest = std::mem::take(&mut self.line);
        let start = self.cb.content.x + rest.left + rest.shift(align);
        for m in &rest.met {
            match m.what {
                Mark::Out(id) => {
                    self.place_out(id, m, &rest, start, cb_height);
                    children.push(id);
                }
                // As in Chrome, one that begins where there is no line is there for what goes by it,
                // but not one that only goes on or ends there.
                Mark::Open(inline) => children.extend(self.place_empty(inline, start + m.x, &rest)),
                Mark::Close => {}
            }
        }
        children
    }

    /// Have the word `i` be all of its text up to the end of the longer word or of `line`. Returns the
    /// word after that on the line.
    fn join(&mut self, i: usize, line: &Line) -> Option<usize> {
        let rest = &self.run.words[i + 1..line.words.end];
        let end = i + 1 + rest.iter().take_while(|w| w.is_rest).count();
        let next = Some(end).filter(|n| line.words.contains(n));
        let over = match next {
            Some(_) => 0.0,
            None => self.run.over(end - 1),
        };
        if end > i + 1 || over != 0.0 {
            let mut text = String::new();
            for word in &self.run.words[i..end] {
                if let Piece::Text(part) = &word.piece {
                    text.push_str(part);
                }
            }
            let word = &mut self.run.words[i];
            let style = style_of(self.cx.styled, word.style);
            let font = FontQuery::of(&style);
            word.width = self.cx.m.measure(&text, &font);
            if over != 0.0 && text.ends_with(SOFT_HYPHEN) {
                text.pop();
                text.push_str(HYPHEN);
                word.width += hyphen_width(&font, self.cx);
            }
            word.piece = Piece::Text(text);
        }
        next
    }

    /// The inline boxes that `has_box` and that a block split before these lines, the outermost
    /// first: those around the first word or what is before it.
    fn open_at_start(&mut self, container: NodeId) -> Vec<Fragment> {
        let parent = |n: NodeId| self.cx.doc.parent(n);
        let aside = self.run.asides.first().filter(|a| a.word == 0);
        let mut next = match (aside.map(|a| a.what), self.run.words.first()) {
            (Some(What::Open { node, .. }), _) => parent(node),
            (Some(What::Close { node, .. }), _) => Some(node),
            (Some(What::Out(id)), _) => parent(self.tree.get(id).style.node()),
            (None, Some(word)) => match word.piece {
                Piece::Text(_) | Piece::Break(None) => Some(word.style.node()),
                Piece::Atom(..) | Piece::Break(Some(_)) => parent(word.style.node()),
            },
            (None, None) => None,
        };
        let mut open = Vec::new();
        while let Some(node) = next.filter(|n| *n != container) {
            let inline = self.inlines.find(node, self.cx);
            if self.inlines.all[inline].has_box {
                open.push(Fragment { inline, id: None });
            }
            next = self.cx.doc.parent(node);
        }
        open.reverse();
        open
    }

    /// Returns the box, if there is one, that starts here.
    fn place_met(
        &mut self,
        met: &Met,
        line: &Line,
        start: f32,
        cb_height: Option<f32>,
        open: &mut Vec<Fragment>,
    ) -> Option<BoxId> {
        match met.what {
            Mark::Out(id) => {
                self.place_out(id, met, line, start, cb_height);
                Some(id)
            }
            Mark::Open(inline) => {
                let id = self.open_fragment(inline, start + met.x, true, line);
                open.push(Fragment { inline, id });
                id
            }
            Mark::Close => {
                // They nest.
                let f = open.pop()?;
                self.close_fragment(&f, start + met.x, true);
                None
            }
        }
    }

    /// A box for what is on `line` of an inline box, from `x` on. It is as high as its font, whatever
    /// the line height and the faces of its words.
    fn open_fragment(
        &mut self,
        inline: usize,
        x: f32,
        has_start: bool,
        line: &Line,
    ) -> Option<BoxId> {
        if self.tree.fragments >= MAX_FRAGMENTS {
            return None;
        }
        self.tree.fragments += 1;
        let inline = &self.inlines.all[inline];
        let mut b = LayoutBox::new(BoxKind::InlineBox, BoxStyleRef::Node(inline.node));
        b.ends = [has_start, false];
        let mut d = edges(&style_of(self.cx.styled, b.style), self.cb.content.width);
        for side in [&mut d.margin, &mut d.border, &mut d.padding] {
            side.right = 0.0;
            if !has_start {
                side.left = 0.0;
            }
        }
        d.content = Rect {
            x: x + inline.offset.0 + d.margin.left + d.border.left + d.padding.left,
            y: self.cb.content.y
                + line.top
                + (line.above - inline.rise - inline.ascent)
                + inline.offset.1,
            width: 0.0,
            height: inline.ascent + inline.descent,
        };
        b.dimensions = d;
        Some(self.tree.push(b))
    }

    /// A border box without a size for one of the `holders` that begins at `x` where there is no line.
    // shortcut: `vertical-align` does not move it; have it do so if a page needs it.
    fn place_empty(&mut self, inline: usize, x: f32, rest: &Line) -> Option<BoxId> {
        let Inline { node, offset, .. } = self.inlines.all[inline];
        if !self.cx.holders.contains(&node.index()) {
            return None;
        }
        let id = self.open_fragment(inline, x, true, rest)?;
        let d = &mut self.tree.get_mut(id).dimensions;
        d.content.height -= d.border_box().height;
        d.content.y = self.cb.content.y + rest.top + offset.1 + d.border.top + d.padding.top;
        Some(id)
    }

    /// The end of a box from `open_fragment`, at `x`.
    fn close_fragment(&mut self, f: &Fragment, x: f32, has_end: bool) {
        let Some(id) = f.id else { return };
        let b = self.tree.get_mut(id);
        let mut right = x + self.inlines.all[f.inline].offset.0;
        if has_end {
            b.ends[1] = true;
            let e = edges(&style_of(self.cx.styled, b.style), self.cb.content.width);
            let d = &mut b.dimensions;
            d.margin.right = e.margin.right;
            d.border.right = e.border.right;
            d.padding.right = e.padding.right;
            right -= e.margin.right + e.border.right + e.padding.right;
        }
        // Negative margins can leave less than nothing between the edges.
        let d = &mut b.dimensions;
        let edges = d.border.left + d.padding.left + d.padding.right + d.border.right;
        // Not `-edges`: the compilers differ in the sign of the larger one of 0 and -0.
        d.content.width = (right - d.content.x).max(0.0 - edges);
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
        match std::mem::replace(&mut word.piece, Piece::Break(None)) {
            Piece::Break(_) => None,
            Piece::Text(text) => {
                let mut run = LayoutBox::new(BoxKind::TextRun, word.style);
                run.text = Some(text);
                run.dimensions.content = Rect {
                    x,
                    y: baseline + (line.above - word.rise - inline.ascent) + inline.offset.1,
                    width: word.width,
                    height: inline.ascent + inline.descent,
                };
                let next = next.map(|n| &self.run.words[n]);
                if let Some(next) = next.filter(|n| !matches!(n.piece, Piece::Break(_)))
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
        id: BoxId,
        met: &Met,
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
            Display::Inline
                | Display::InlineBlock
                | Display::InlineFlex
                | Display::InlineGrid
                | Display::InlineTable
        );
        let (x, down) = if is_inline {
            (start + met.x, 0.0)
        } else if met.word > line.words.start {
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
