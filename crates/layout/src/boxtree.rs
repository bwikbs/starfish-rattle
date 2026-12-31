// Ported from starfish-rs crates/layout/src/boxtree.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Box tree model + generation: `BoxKind`, `BoxStyleRef`, `LayoutBox`, the
//! `BoxTree` arena, whitespace collapsing, and the anonymous-block rule.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use starfish_dom::{Document, Mode, NodeId, NodeKind};
use starfish_style::{
    ComputedStyle, Control, Display, Float, Length, ListStyleType, Overflow, Position, Rgba,
    StyledTree, TextTransform, WhiteSpace,
};

use crate::block::{MeasureKey, Measured};
use crate::dimensions::{Dimensions, EdgeSizes, Rect};
use crate::intrinsic::ContentWidths;
use crate::replaced::is_replaced;
use crate::sizes::edges;
use crate::text::{collapse, is_letter, makes_a_line, transform};

/// Index into a [`BoxTree`]. Only valid for the tree that produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoxId(u32);

impl BoxId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// Block container, flex container, grid or part of a table. Its children are `Level::Block` or
    /// `LineBox`es, and either can have `Float` and `Positioned` boxes among them.
    BlockContainer,
    /// A `display: inline` element. Layout flattens it into lines. There one with something to paint
    /// or in `BoxTree::holders` has a box on each line, without children, right before the first word
    /// in it.
    InlineBox,
    /// Synthesized block wrapping a run of inline-level siblings, or an anonymous `part` of a table
    /// that is not in a line.
    AnonymousBlock,
    /// A run of text. After layout: one word, child of a `LineBox`.
    TextRun,
    /// One line produced by inline layout. Its children are the `Marker` (first), `TextRun`s,
    /// `InlineBox`es, `InlineBlock`s and `Image`s, and the `Float`s and `Positioned` boxes met on it.
    LineBox,
    /// `inline-block`, `inline-flex`, `inline-grid` or `inline-table`.
    InlineBlock,
    /// The marker of a list item. `text` is one of `"•"`, `"◦"`, `"▪"`, or a number: `"1."`.
    Marker,
    /// An `<img>` with a `src`, or an element for embedded content, such as `<iframe>`, which is only
    /// the room for it. No children.
    Image,
}

/// How a box takes part in the layout of its parent. Not from the style: an anonymous box or a text
/// has that of its element, whose `float` and `position` are not its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Block,
    Inline,
    /// `float` is not `none`, and it is not `Positioned`.
    Float,
    /// `position: absolute` or `fixed`, which wins over `float` (CSS 2.1 §9.7).
    Positioned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxStyleRef {
    /// A styled element (for a `TextRun`, its parent element).
    Node(NodeId),
    /// Anonymous box: box-model properties are initial, inherited ones come
    /// from this element.
    Anonymous(NodeId),
}

impl BoxStyleRef {
    pub fn node(&self) -> NodeId {
        match self {
            BoxStyleRef::Node(id) | BoxStyleRef::Anonymous(id) => *id,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub kind: BoxKind,
    pub style: BoxStyleRef,
    /// `Some` iff `kind` is `TextRun` or `Marker`.
    pub text: Option<String>,
    pub dimensions: Dimensions,
    pub children: Vec<BoxId>,
    /// `LineBox`: from the top of the line to its baseline. Else 0.
    pub baseline: f32,
    pub level: Level,
    /// `TextRun`: the width of the space up to the next word or atomic box on the line, 0 at its
    /// end. The lines of text decorations go on over it.
    pub trail: f32,
    /// How many decorations are on `trail`: the first ones of `ComputedStyle::decorations`.
    pub trail_decorations: usize,
    /// Of an `InlineBox`: whether its left and its right end are in this box. Else `[true, true]`.
    /// Before layout, one split around blocks has an empty box before its content and one after it,
    /// if it takes room, there is something to paint of it, or a box goes by it.
    pub ends: [bool; 2],
    /// The children of a `Table` are `Caption`s, `Group`s and `Row`s, those of a `Group` `Row`s,
    /// and those of a `Row` `Cell`s (CSS 2.1 §17.2.1). What is missing of these is an anonymous
    /// box.
    pub part: Option<TablePart>,
    /// With `border-collapse: collapse`: what a cell or table has in place of the borders of its
    /// style.
    pub borders: Option<Box<CellBorders>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePart {
    Table,
    Caption,
    Group,
    Row,
    Cell,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellBorders {
    /// Half of the lines on the top, right, bottom and left.
    pub width: [f32; 4],
    /// Of a cell: it is painted above the lines, so its background ends at them.
    pub is_raised: bool,
    /// Of a table: all its lines, in the order they are painted in.
    pub lines: Vec<Line>,
}

/// A line between two crossings.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// From the top left of the content box of the table. Before layout it is from the crossing
    /// `at`, and its length what it is longer than the way to the next one.
    pub rect: Rect,
    pub color: Rgba,
    /// The row and column that start at the crossing where it does.
    pub(crate) at: [u32; 2],
    pub(crate) is_down: bool,
}

impl LayoutBox {
    /// `level` is `Block` for a `BlockContainer` and an `AnonymousBlock`, else `Inline`.
    pub fn new(kind: BoxKind, style: BoxStyleRef) -> LayoutBox {
        let level = match kind {
            BoxKind::BlockContainer | BoxKind::AnonymousBlock => Level::Block,
            _ => Level::Inline,
        };
        LayoutBox {
            kind,
            style,
            text: None,
            dimensions: Dimensions::default(),
            children: Vec::new(),
            baseline: 0.0,
            level,
            trail: 0.0,
            trail_decorations: 0,
            ends: [true; 2],
            part: None,
            borders: None,
        }
    }

    /// `edges` of its style, but one with `borders` has these, and a table then no padding.
    pub(crate) fn edges(&self, style: &ComputedStyle, cb_width: f32) -> Dimensions {
        let mut d = edges(style, cb_width);
        if self.borders.is_some() && self.part == Some(TablePart::Table) {
            d.padding = EdgeSizes::default();
        }
        if let Some(CellBorders { width, .. }) = self.borders.as_deref() {
            let [top, right, bottom, left] = *width;
            d.border = EdgeSizes {
                top,
                right,
                bottom,
                left,
            };
        }
        d
    }

    /// True if this box participates in inline flow.
    pub fn is_inline_level(&self) -> bool {
        self.level == Level::Inline
    }
}

/// What layout keeps about a box that `build_box_tree` made, to find it once.
#[derive(Debug, Clone, Default)]
pub(crate) struct Memo {
    /// With the height `content_widths` was given, and whether it was for a `sizes_table` around
    /// the box.
    pub widths: Option<((Option<f32>, bool), ContentWidths)>,
    /// A cell or an item of a flex container or a grid, for whose widths percentages of the columns of
    /// tables in it do not count (as in Chrome).
    pub sizes_table: bool,
    /// An image in a cell with a height in px: percentages of its height are of that, and not of
    /// the height that the row gives the cell (as in Chrome).
    pub cell_height: Option<f32>,
    /// Whether the widths of its content depend on its height: percentages of that in it, or an
    /// item that is stretched to it, give an image its width.
    pub reads_height: bool,
    /// Whether percentages of a height in it are of the next box around it: in quirks mode, where it has
    /// no height of its own. Not for a block in a cell (as in Chrome). An anonymous block has that of the
    /// block it is in. For embedded content: whether it is in such a box, whose height does not count
    /// for `min-height` and `max-height` then.
    pub passes_height: bool,
    /// The marker of the list item it is a child of is on its first line.
    pub has_marker: bool,
    /// A list item with blocks and no line in them: its first child is a box with the marker,
    /// which is out of the flow.
    pub hangs_marker: bool,
    /// An anonymous block that is not the first one of its container, so its first line has no
    /// `text-indent`.
    pub after_block: bool,
    /// What `measure` was last asked, and its answer.
    pub measured: Option<(MeasureKey, Measured)>,
    /// How often a grid had the rows of its `auto-fill` when it was last laid out, 0 before that.
    pub row_repeats: u32,
    /// `Positioned`: which point of the box is at its static position (0 is the left or top edge,
    /// 0.5 the middle, 1 the right or bottom one). Only flex sets another than 0.
    pub static_align: [f32; 2],
    /// How often it was placed, and measured.
    #[cfg(test)]
    pub visits: (u32, u32),
    /// How often its `widths` were found.
    #[cfg(test)]
    pub finds: u32,
}

impl Memo {
    #[cfg(test)]
    pub(crate) fn count(&mut self, pass: crate::block::Pass) {
        match pass {
            crate::block::Pass::Place => self.visits.0 += 1,
            _ => self.visits.1 += 1,
        }
    }
}

/// Arena of boxes. Boxes are never removed: the ones inline layout replaces
/// stay behind, unreachable.
#[derive(Debug, Clone)]
pub struct BoxTree {
    boxes: Vec<LayoutBox>,
    root: BoxId,
    /// By `BoxId`. The lines and words that layout makes have none.
    pub(crate) memo: Vec<Memo>,
    /// `page_bottom`, once laid out.
    pub(crate) page_height: f32,
    /// `content_widths` is at work on what is in a `Memo::sizes_table`.
    pub(crate) in_sized: bool,
    /// How many tracks the grids have had so far, how many rows were gone through to place their items, each time that
    /// one was laid out, and what was measured again.
    pub(crate) grid_work: usize,
    /// How many of the grids around the box that is placed have measured their items again.
    pub(crate) grids_again: u32,
    /// How many `InlineBox`es layout made.
    pub(crate) fragments: usize,
    /// The `<body>`, if its `overflow` is that of the viewport, as the root has none (CSS Overflow 3
    /// §3.3).
    body: Option<BoxId>,
    /// By the index of an `absolute` element: the inline one that is its containing block.
    held: BTreeMap<usize, NodeId>,
    /// The indices of these inline elements. They have `InlineBox`es also if they are not painted.
    pub(crate) holders: BTreeSet<usize>,
}

impl BoxTree {
    pub(crate) fn with_root(root: LayoutBox) -> BoxTree {
        BoxTree {
            boxes: vec![root],
            root: BoxId(0),
            memo: Vec::new(),
            page_height: 0.0,
            in_sized: false,
            grid_work: 0,
            grids_again: 0,
            fragments: 0,
            body: None,
            held: BTreeMap::new(),
            holders: BTreeSet::new(),
        }
    }

    pub fn root(&self) -> BoxId {
        self.root
    }

    /// Number of boxes in the arena, unreachable ones included.
    // Never empty, so there is no `is_empty`.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn get(&self, id: BoxId) -> &LayoutBox {
        &self.boxes[id.index()]
    }

    pub fn get_mut(&mut self, id: BoxId) -> &mut LayoutBox {
        &mut self.boxes[id.index()]
    }

    /// Add a detached box; the caller puts its id among a parent's `children`.
    pub fn push(&mut self, b: LayoutBox) -> BoxId {
        let id = BoxId(u32::try_from(self.boxes.len()).expect("box index fits in u32"));
        self.boxes.push(b);
        id
    }

    /// All boxes in the arena.
    pub(crate) fn ids(&self) -> impl Iterator<Item = BoxId> + use<> {
        (0..self.boxes.len() as u32).map(BoxId)
    }

    /// The boxes reachable from the root, in pre-order.
    pub fn preorder(&self) -> Vec<BoxId> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            out.push(id);
            stack.extend(self.get(id).children.iter().rev().copied());
        }
        out
    }

    /// The first box in pre-order styled by `node` that is not a `LineBox`
    /// (those are anonymous boxes of their container's element). For tests.
    pub fn box_for(&self, node: NodeId) -> Option<BoxId> {
        self.preorder().into_iter().find(|id| {
            let b = self.get(*id);
            b.style.node() == node && b.kind != BoxKind::LineBox
        })
    }

    /// The inline element that the element `node` goes by, if it is `absolute` and the nearest
    /// positioned one around it is inline.
    pub fn holder(&self, node: NodeId) -> Option<NodeId> {
        self.held.get(&node.index()).copied()
    }

    /// How high the page is, with what overflows the root but for what one cannot scroll to.
    pub fn page_height(&self) -> f32 {
        self.page_height
    }
}

/// The `ComputedStyle::translate()` of the element that the box is of, `None` if its `transform` does not apply to
/// it. With one it is the containing block of all boxes in it that are out of the flow, and a stacking context.
pub fn transform_of(kind: BoxKind, style: BoxStyleRef, styled: &StyledTree) -> Option<[Length; 2]> {
    match (kind, style) {
        (BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image, BoxStyleRef::Node(node)) => {
            styled.get(node)?.translate()
        }
        _ => None,
    }
}

/// The lowest bottom edge of `root`, the root's margin box in the flow, and of all border boxes that are not empty.
/// Those in a `fixed` box that goes by the viewport do not count, and those in an `absolute` one without a positioned
/// ancestor only if one of them reaches over the left edge of the page (as measured in Chrome).
/// What `overflow` cuts off does not count.
pub(crate) fn page_bottom(tree: &BoxTree, styled: &StyledTree, root: Rect) -> f32 {
    let mut lowest = root.y + root.height;
    // Of each of the `holders`: whether it is clipped.
    let mut holders = BTreeMap::new();
    // The root, then the absolute boxes without a positioned ancestor.
    let mut groups = vec![tree.root()];
    while let Some(group) = groups.pop() {
        let (mut right, mut bottom) = (0.0f32, lowest);
        // With whether there is a positioned box from its ancestors down to it, whether it is in
        // one that clips it, whether an absolute box in it would be, and a fixed one, `None` if that
        // goes by the viewport.
        let mut stack = vec![(group, false, false, false, None)];
        while let Some((id, held, mut clipped, mut clips_absolute, mut clips_fixed)) = stack.pop() {
            let b = tree.get(id);
            let position = match b.kind {
                BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image => styled
                    .get(b.style.node())
                    .map_or(Position::Static, |s| s.position),
                // Their style is that of another box.
                _ => Position::Static,
            };
            let is_transformed = transform_of(b.kind, b.style, styled).is_some();
            if b.level == Level::Positioned && id != group {
                let holder = tree.holder(b.style.node());
                clipped = if position == Position::Fixed {
                    let Some(clips) = clips_fixed else { continue };
                    clips
                } else if !held && holder.is_none() {
                    groups.push(id);
                    continue;
                } else {
                    let clips_holder = holder.and_then(|n| holders.get(&n.index()).copied());
                    clips_holder.unwrap_or(clips_absolute)
                };
            }
            if b.kind == BoxKind::InlineBox {
                holders.insert(b.style.node().index(), clipped);
            }
            let r = b.dimensions.border_box();
            if r.width > 0.0 && r.height > 0.0 && !clipped {
                right = right.max(r.x + r.width);
                bottom = bottom.max(r.y + r.height);
            }
            let holds = position != Position::Static || is_transformed;
            clipped |= clips(tree, id, styled);
            if holds {
                clips_absolute = clipped;
            }
            if is_transformed {
                clips_fixed = Some(clipped);
            }
            stack.extend(
                // In document order, as a holder comes before what goes by it.
                b.children
                    .iter()
                    .rev()
                    .map(|c| (*c, held || holds, clipped, clips_absolute, clips_fixed)),
            );
        }
        if right > 0.0 || group == tree.root() {
            lowest = bottom;
        }
    }
    lowest
}

/// The `BoxTree::held` of a page.
fn find_held(doc: &Document, styled: &StyledTree) -> BTreeMap<usize, NodeId> {
    let mut held = BTreeMap::new();
    for node in (0..doc.len()).map(NodeId::from_index) {
        let of = |n: NodeId| styled.get(n).filter(|s| s.display != Display::None);
        if of(node).is_none_or(|s| s.position != Position::Absolute) {
            continue;
        }
        let mut next = doc.parent(node);
        while let Some((n, s)) = next.and_then(|n| Some((n, of(n)?))) {
            if s.position != Position::Static {
                // One that is a block all the same (CSS 2.1 §9.7) has no `InlineBox` to go by.
                if s.position == Position::Relative && s.display == Display::Inline {
                    held.insert(node.index(), n);
                }
                break;
            }
            next = doc.parent(n);
            let is_item = || next.and_then(of).is_some_and(|s| s.display.holds_items());
            if s.translate().is_some()
                && let Some((kind, ..)) = box_type(doc, styled, n, is_item())
                && transform_of(kind, BoxStyleRef::Node(n), styled).is_some()
            {
                break;
            }
        }
    }
    held
}

/// What an element generates: the kind of its box, its level and its part of a table, or `None` for
/// no box. A float, a positioned box and an item of a flex container or a grid are blocks whatever
/// their `display` (CSS 2.1 §9.7, Flexbox §4, Grid §6), and an item does not float (Flexbox §3, Grid §5.1).
fn box_type(
    doc: &Document,
    styled: &StyledTree,
    id: NodeId,
    is_item: bool,
) -> Option<(BoxKind, Level, Option<TablePart>)> {
    let Some(s) = styled.get(id) else {
        return Some((BoxKind::InlineBox, Level::Inline, None));
    };
    let level = match s.position {
        _ if s.display == Display::None => return None,
        Position::Absolute | Position::Fixed => Level::Positioned,
        _ if is_item => Level::Block,
        _ if s.float != Float::None => Level::Float,
        _ => match s.display {
            Display::Inline
            | Display::InlineBlock
            | Display::InlineFlex
            | Display::InlineGrid
            | Display::InlineTable => Level::Inline,
            _ => Level::Block,
        },
    };
    let part = match s.display {
        Display::Table | Display::InlineTable => Some(TablePart::Table),
        // Whatever else is not in the flow of a block is one.
        _ if is_item || level != Level::Block => None,
        // Read from the document where it counts.
        Display::TableColumnGroup | Display::TableColumn => return None,
        Display::TableCaption => Some(TablePart::Caption),
        Display::TableHeaderGroup | Display::TableRowGroup | Display::TableFooterGroup => {
            Some(TablePart::Group)
        }
        Display::TableRow => Some(TablePart::Row),
        Display::TableCell => Some(TablePart::Cell),
        _ => None,
    };
    if doc.tag_name(id) == Some("img") {
        doc.get_attribute(id, "src")?;
    }
    let kind = if is_replaced(doc, id) {
        return Some((BoxKind::Image, level, None));
    } else if level != Level::Inline {
        BoxKind::BlockContainer
    } else if s.display == Display::Inline {
        BoxKind::InlineBox
    } else {
        BoxKind::InlineBlock
    };
    Some((kind, level, part))
}

/// Generate the box for one DOM node (and its subtree). `None` if the node
/// produces no box (display:none element, or neither text nor element).
/// `is_item`: the parent `holds_items`. `number`: its own among the list
/// items around it.
/// Recursion depth is that of the document (the HTML parser caps it at 512).
fn build_node(
    tree: &mut BoxTree,
    doc: &Document,
    styled: &StyledTree,
    id: NodeId,
    parent_elem: NodeId,
    is_item: bool,
    number: i32,
) -> Option<BoxId> {
    match doc.kind(id) {
        NodeKind::Text(raw) => {
            let mut b = LayoutBox::new(BoxKind::TextRun, BoxStyleRef::Node(parent_elem));
            b.text = Some(collapse(raw, white_space(styled, parent_elem)));
            Some(tree.push(b))
        }
        NodeKind::Element(_) => {
            // A `<br>` is text: it does not end the item it is in.
            let is_item = is_item && doc.tag_name(id) != Some("br");
            let (kind, level, part) = box_type(doc, styled, id, is_item)?;
            let mut new = LayoutBox::new(kind, BoxStyleRef::Node(id));
            new.level = level;
            new.part = part;
            let b = tree.push(new);
            if kind != BoxKind::Image {
                build_children(tree, doc, styled, b);
            }
            if is_list_item(doc, styled, id) {
                insert_marker(tree, doc, styled, b, number);
            }
            Some(b)
        }
        _ => None,
    }
}

/// Generate the child boxes of `parent`, an element's box, applying whitespace
/// dropping between block siblings.
fn build_children(tree: &mut BoxTree, doc: &Document, styled: &StyledTree, parent: BoxId) {
    let elem = tree.get(parent).style.node();
    let in_inline = tree.get(parent).kind == BoxKind::InlineBox;
    let has_items = holds_items(tree, parent, styled);
    // The number of the last list item.
    let mut number = match integer(doc, elem, "start") {
        Some(start) if doc.tag_name(elem) == Some("ol") => start.saturating_sub(1),
        _ => 0,
    };
    // All that is seen of a `<details>` which is not open is its first `<summary>`.
    let is_closed =
        doc.tag_name(elem) == Some("details") && doc.get_attribute(elem, "open").is_none();
    let is_summary = |n: &NodeId| doc.tag_name(*n) == Some("summary");
    let mut children = doc.children(elem);
    if is_closed {
        children = children.into_iter().find(is_summary).into_iter().collect();
    }
    let keeps_newlines = white_space(styled, elem).keeps_newlines();
    let mut raw: Vec<BoxId> = Vec::new();
    // Whether the last box that is in the flow is inline-level.
    let mut after_inline = false;
    for child in children {
        // Whitespace-only text counts only next to inline content: after an
        // inline-level box, or inside an inline element (`a<b> </b>c`), or if newlines stay.
        if let NodeKind::Text(t) = doc.kind(child)
            && t.chars().all(|c| c.is_ascii_whitespace())
            && (t.is_empty() || !after_inline && !in_inline && !keeps_newlines)
        {
            continue;
        }
        if is_list_item(doc, styled, child) {
            number = integer(doc, child, "value").unwrap_or(number.saturating_add(1));
        }
        let Some(b) = build_node(tree, doc, styled, child, elem, has_items, number) else {
            continue;
        };
        // An inline box is split around the blocks in it (CSS 2.1 §9.2.1.1).
        // Nested inline boxes were split before, so the blocks are its children.
        // Its parts are not made, but its ends if they show.
        let inner = tree.get(b);
        let is_block = |c: &BoxId| tree.get(*c).level == Level::Block;
        let at = raw.len();
        if inner.kind == BoxKind::InlineBox && inner.children.iter().any(is_block) {
            // Moved: a copy at each level would take depth times blocks.
            let mut content = std::mem::take(&mut tree.get_mut(b).children);
            let style = tree.get(b).style;
            let shows = ends_show(&style_of(styled, style))
                || tree.holders.contains(&style.node().index());
            let mut end = |ends: [bool; 2]| {
                let mut end = LayoutBox::new(BoxKind::InlineBox, style);
                end.ends = ends;
                tree.push(end)
            };
            if shows {
                raw.push(end([true, false]));
                raw.append(&mut content);
                raw.push(end([false, true]));
            } else {
                raw.append(&mut content);
            }
        } else {
            raw.push(b);
        }
        let mut last = raw[at..].iter().rev().map(|b| tree.get(*b).level);
        if let Some(level) = last.find(|l| matches!(l, Level::Block | Level::Inline)) {
            // Cells in an inline box get an inline table.
            after_inline = level == Level::Inline || in_inline && tree.get(b).part.is_some();
        }
    }
    if has_items {
        raw = wrap_item_text(tree, raw, elem);
        // Layout and paint go by the order of the children, so this is all there is to `order`. It is 0 for text,
        // for what is out of the flow, and for what an open `<details>` shows (as in Chrome).
        let is_details = doc.tag_name(elem) == Some("details");
        let order = |c: &BoxId| match tree.get(*c) {
            LayoutBox { level: Level::Block, style: BoxStyleRef::Node(n), .. } if !is_details || is_summary(n) => {
                styled.get(*n).map_or(0, |s| s.order)
            }
            _ => 0,
        };
        if raw.iter().any(|c| order(c) != 0) {
            raw.sort_by_key(order);
        }
    } else {
        raw = fix_tables(tree, raw, elem, tree.get(parent).part, in_inline);
        if !in_inline {
            raw = wrap_anonymous_blocks(tree, raw, elem);
        }
    }
    tree.get_mut(parent).children = raw;
}

/// Put anonymous boxes around the parts of a table that `raw`, the children of a box that is a
/// `part` itself, lacks (CSS 2.1 §17.2.1). What is out of the flow gets a cell, too (as in Chrome).
/// It calls itself for what is in such a box, three deep at most.
fn fix_tables(
    tree: &mut BoxTree,
    raw: Vec<BoxId>,
    elem: NodeId,
    part: Option<TablePart>,
    in_inline: bool,
) -> Vec<BoxId> {
    use TablePart::{Caption, Cell, Group, Row, Table};
    // What there is no text among. A caption and a cell hold what any block does.
    let holds: &[TablePart] = match part {
        Some(Table) => &[Caption, Group, Row],
        Some(Group) => &[Row],
        Some(Row) => &[Cell],
        Some(Caption | Cell) | None => &[],
    };
    let in_table = !holds.is_empty();
    let part_of = |tree: &BoxTree, c: BoxId| tree.get(c).part.filter(|p| *p != Table);
    if !in_table && !raw.iter().any(|c| part_of(tree, *c).is_some()) {
        return raw;
    }
    let wrapper = match part {
        Some(Table | Group) => Row,
        Some(Row) => Cell,
        _ => Table,
    };
    let is_blank = |tree: &BoxTree, c: BoxId| {
        let text = tree.get(c).text.as_deref();
        text.is_some_and(|t| t.chars().all(|c| c.is_ascii_whitespace()))
    };
    let wrap = |tree: &mut BoxTree, run: &mut Vec<BoxId>, out: &mut Vec<BoxId>| {
        let end = run
            .iter()
            .rposition(|c| !is_blank(tree, *c))
            .map_or(0, |i| i + 1);
        let rest = run.split_off(end);
        if !run.is_empty() {
            let kind = match in_inline {
                true => BoxKind::InlineBlock,
                false => BoxKind::AnonymousBlock,
            };
            let mut b = LayoutBox::new(kind, BoxStyleRef::Anonymous(elem));
            b.part = Some(wrapper);
            let inner = fix_tables(tree, std::mem::take(run), elem, b.part, false);
            b.children = wrap_anonymous_blocks(tree, inner, elem);
            out.push(tree.push(b));
        }
        if !in_table {
            out.extend(rest);
        }
    };
    let (mut out, mut run) = (Vec::new(), Vec::new());
    for c in raw {
        let own = part_of(tree, c);
        let is_wrapped = match in_table {
            true => !own.is_some_and(|p| holds.contains(&p)),
            false => own.is_some(),
        };
        // White space between two boxes that are wrapped is no reason to part them, nor to begin.
        if is_wrapped && !(run.is_empty() && is_blank(tree, c))
            || !run.is_empty() && is_blank(tree, c)
        {
            run.push(c);
        } else if !(in_table && is_blank(tree, c)) {
            wrap(tree, &mut run, &mut out);
            out.push(c);
        }
    }
    wrap(tree, &mut run, &mut out);
    out
}

/// Whether the ends of an inline box take room, or something is painted of it.
fn ends_show(style: &ComputedStyle) -> bool {
    let d = edges(style, 1000.0);
    d.margin_box().width != 0.0
        || d.border.top + d.border.bottom != 0.0
        || d.margin.left != 0.0
        || style.background_color.a > 0
        || style.background_image.is_some()
        || style.box_shadow.is_some()
}

/// How much room the left and the right end of an `InlineBox` take on their lines: the margin,
/// border and padding, if the end is in it. `cb_width` is that of the containing block.
pub(crate) fn inline_edges(styled: &StyledTree, b: &LayoutBox, cb_width: f32) -> [f32; 2] {
    let d = edges(&style_of(styled, b.style), cb_width);
    let side = |of: fn(&crate::dimensions::EdgeSizes) -> f32| {
        of(&d.margin) + of(&d.border) + of(&d.padding)
    };
    let sides = [side(|e| e.left), side(|e| e.right)];
    [0, 1].map(|i| if b.ends[i] { sides[i] } else { 0.0 })
}

pub(crate) fn white_space(styled: &StyledTree, id: NodeId) -> WhiteSpace {
    styled.get(id).map_or(WhiteSpace::Normal, |s| s.white_space)
}

/// If children mix block- and inline-level boxes, wrap each maximal run of
/// inline-level children in an `AnonymousBlock`. If all inline or all block,
/// return unchanged. Floats and positioned boxes next to inline-level ones are
/// in their run, as they do not end a line; the others stay among the blocks.
fn wrap_anonymous_blocks(tree: &mut BoxTree, children: Vec<BoxId>, elem: NodeId) -> Vec<BoxId> {
    let has = |level: Level| children.iter().any(|c| tree.get(*c).level == level);
    if !(has(Level::Block) && has(Level::Inline)) {
        return children;
    }

    let mut out: Vec<BoxId> = Vec::new();
    let mut run: Vec<BoxId> = Vec::new();
    for c in children {
        if tree.get(c).level != Level::Block {
            run.push(c);
        } else {
            flush_run(tree, &mut run, &mut out, elem);
            out.push(c);
        }
    }
    flush_run(tree, &mut run, &mut out, elem);
    out
}

fn flush_run(tree: &mut BoxTree, run: &mut Vec<BoxId>, out: &mut Vec<BoxId>, elem: NodeId) {
    if !run.iter().any(|c| tree.get(*c).is_inline_level()) {
        out.append(run);
        return;
    }
    let mut anon = LayoutBox::new(BoxKind::AnonymousBlock, BoxStyleRef::Anonymous(elem));
    anon.children = std::mem::take(run);
    out.push(tree.push(anon));
}

/// Wrap each run of text in a flex container or a grid in an anonymous item. One of only
/// whitespace is dropped (Flexbox §4, Grid §6).
fn wrap_item_text(tree: &mut BoxTree, children: Vec<BoxId>, elem: NodeId) -> Vec<BoxId> {
    let mut out: Vec<BoxId> = Vec::new();
    let mut run: Vec<BoxId> = Vec::new();
    let flush = |tree: &mut BoxTree, run: &mut Vec<BoxId>, out: &mut Vec<BoxId>| {
        let is_space = |t: &str| t.chars().all(|c| c.is_ascii_whitespace());
        let space = |c: &BoxId| tree.get(*c).text.as_deref().is_some_and(is_space);
        if run.iter().all(space) {
            run.clear();
        }
        flush_run(tree, run, out, elem);
    };
    for c in children {
        if tree.get(c).is_inline_level() {
            run.push(c);
        } else {
            flush(tree, &mut run, &mut out);
            out.push(c);
        }
    }
    flush(tree, &mut run, &mut out);
    out
}

/// An `<li>` that is a block, which the UA sheet makes it, has a marker.
// shortcut: style has no `list-item`, so `display: block` does not take the marker away as it
// should; tell them apart when style does.
pub(crate) fn is_list_item(doc: &Document, styled: &StyledTree, id: NodeId) -> bool {
    doc.tag_name(id) == Some("li") && styled.get(id).is_some_and(|s| s.display == Display::Block)
}

/// The attribute `name` as an integer.
fn integer(doc: &Document, id: NodeId, name: &str) -> Option<i32> {
    doc.get_attribute(id, name)?.trim().parse::<i32>().ok()
}

/// Put the marker of the list item `li` where its first line is going to be: before its children
/// when none is a block, else into the first block with a line, as long as that is a plain one. If
/// none has a line, it `hangs_marker`.
// shortcut: a first block that is not (flex, or a list item) gets no marker; hang it beside that
// box when pages need it.
fn insert_marker(tree: &mut BoxTree, doc: &Document, styled: &StyledTree, li: BoxId, number: i32) {
    let style = tree.get(li).style;
    let text = match styled.computed(style.node()).list_style_type {
        ListStyleType::None => return,
        ListStyleType::Disc => "\u{2022}".to_string(),
        ListStyleType::Circle => "\u{25E6}".to_string(),
        ListStyleType::Square => "\u{25AA}".to_string(),
        ListStyleType::Decimal => format!("{number}."),
        ListStyleType::Disclosure => "\u{25B8}".to_string(),
    };
    let mut marker = LayoutBox::new(BoxKind::Marker, style);
    marker.text = Some(text);
    let starts_with_list = tree.get(li).children.first().is_some_and(|c| {
        let b = tree.get(*c);
        b.level == Level::Block && matches!(doc.tag_name(b.style.node()), Some("ul" | "ol"))
    });
    let is_line = |c: &BoxId| {
        let b = tree.get(*c);
        b.level != Level::Block || b.kind == BoxKind::AnonymousBlock
    };
    let mut children = tree.get(li).children.iter();
    let first = children.find(|c| !is_line(c) || !is_blank(tree, **c, styled));
    let starts_with_block = first.is_some_and(|c| !is_line(c));
    let is_blank_block = |c: &BoxId| tree.get(*c).level != Level::Block || is_blank(tree, *c, styled);
    let mut blocks = tree.get(li).children.iter();
    let has_block = blocks.clone().any(|c| tree.get(*c).level == Level::Block);
    let hangs = has_block && blocks.all(is_blank_block);
    // Outside of a list, too, but only before a block.
    // shortcut: Chrome has this marker inside the item, and here it hangs left of it; move it when
    // pages need it.
    let has_own_line = doc.mode == Mode::Quirks
        && (starts_with_list || starts_with_block && !is_in_list(doc, style.node()));
    if has_own_line || hangs {
        let mut line = vec![tree.push(marker)];
        let mut children = Vec::new();
        flush_run(tree, &mut line, &mut children, style.node());
        children.append(&mut tree.get_mut(li).children);
        tree.get_mut(li).children = children;
        tree.memo.resize(tree.len(), Memo::default());
        tree.memo[li.index()].hangs_marker = !has_own_line;
        return;
    }
    let mut at = li;
    // The child of the item that it is in.
    let mut holder = None;
    loop {
        let children = &tree.get(at).children;
        let is_block = |c: &BoxId| tree.get(*c).level == Level::Block;
        if !children.iter().any(is_block) {
            break;
        }
        let mut blocks = children.iter().filter(|c| is_block(c));
        let Some(first) = blocks.find(|c| !is_blank(tree, **c, styled)) else {
            return;
        };
        let b = tree.get(*first);
        if b.part.is_some() {
            return;
        }
        let plain = |n: NodeId| {
            styled.get(n).is_some_and(|s| s.display == Display::Block)
                && !is_list_item(doc, styled, n)
        };
        match b.kind {
            BoxKind::AnonymousBlock => {}
            BoxKind::BlockContainer if plain(b.style.node()) => {}
            _ => return,
        }
        holder = holder.or(Some(*first));
        at = *first;
    }
    let marker = tree.push(marker);
    tree.get_mut(at).children.insert(0, marker);
    if let Some(child) = holder {
        tree.memo.resize(tree.len(), Memo::default());
        tree.memo[child.index()].has_marker = true;
    }
}

fn is_in_list(doc: &Document, li: NodeId) -> bool {
    let mut around = doc.parent(li);
    while let Some(node) = around {
        if matches!(doc.tag_name(node), Some("ul" | "ol" | "menu" | "dir")) {
            return true;
        }
        around = doc.parent(node);
    }
    false
}

/// A box with no line in it: of nothing but whitespace, empty inline boxes and blocks, and boxes
/// out of the flow.
fn is_blank(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let b = tree.get(id);
    match (b.level, b.kind) {
        _ if b.part == Some(TablePart::Table) => false,
        (Level::Float | Level::Positioned, _) => true,
        (_, BoxKind::BlockContainer | BoxKind::AnonymousBlock | BoxKind::InlineBox) => {
            let takes_room =
                b.kind == BoxKind::InlineBox && inline_edges(styled, b, 0.0) != [0.0; 2];
            !takes_room && b.children.iter().all(|c| is_blank(tree, *c, styled))
        }
        (_, BoxKind::TextRun) => {
            let text = b.text.as_deref().unwrap_or_default();
            !makes_a_line(text, white_space(styled, b.style.node()))
        }
        _ => false,
    }
}

/// Build the box tree from `root_element`, which is forced to a
/// `BlockContainer` (the initial containing block is block).
pub(crate) fn build_box_tree(doc: &Document, styled: &StyledTree, root_element: NodeId) -> BoxTree {
    let root = LayoutBox::new(BoxKind::BlockContainer, BoxStyleRef::Node(root_element));
    let mut tree = BoxTree::with_root(root);
    tree.held = find_held(doc, styled);
    tree.holders = tree.held.values().map(|n| n.index()).collect();
    let root = tree.root();
    build_children(&mut tree, doc, styled, root);
    tree.memo.resize(tree.len(), Memo::default());
    let ids = tree.preorder();
    transform_texts(doc, &mut tree, &ids, styled);
    let is_body = |c: &&BoxId| doc.tag_name(tree.get(**c).style.node()) == Some("body");
    let gives = styled
        .get(root_element)
        .is_none_or(|s| s.overflow == Overflow::Visible);
    tree.body = tree
        .get(root)
        .children
        .iter()
        .find(is_body)
        .copied()
        .filter(|_| gives);
    // From the innermost ones outwards.
    for id in ids.iter().rev().copied() {
        let has_items = holds_items(&tree, id, styled);
        // Not in a grid: its columns do not look at heights.
        let stretches = is_flex(&tree, id, styled);
        let is_block = |c: &&BoxId| tree.get(**c).level == Level::Block;
        let blocks: Vec<BoxId> = tree
            .get(id)
            .children
            .iter()
            .filter(is_block)
            .copied()
            .collect();
        for c in blocks.into_iter().skip(1).filter(|_| !has_items) {
            let b = tree.get(c);
            tree.memo[c.index()].after_block =
                b.kind == BoxKind::AnonymousBlock && b.part.is_none();
        }
        if has_items {
            for c in tree.get(id).children.clone() {
                tree.memo[c.index()].sizes_table = true;
            }
        }
        if tree.get(id).part == Some(TablePart::Cell) {
            tree.memo[id.index()].sizes_table = true;
        }
        if doc.mode == Mode::Quirks {
            let in_cell = tree.get(id).part == Some(TablePart::Cell);
            for c in tree.get(id).children.clone() {
                let stops = in_cell && tree.get(c).level == Level::Block;
                let passes = !stops && is_auto_high(&tree, c, styled);
                tree.memo[c.index()].passes_height = passes;
                for inner in tree.get(c).children.clone() {
                    let b = tree.get(inner);
                    if b.kind == BoxKind::AnonymousBlock && b.part.is_none() {
                        tree.memo[inner.index()].passes_height =
                            passes && !fills_height(&tree, c, doc);
                    }
                }
            }
        }
        let children = tree.get(id).children.iter();
        let reads = children.copied().any(|c| {
            let b = tree.get(c);
            let gives = match b.kind {
                BoxKind::Image => true,
                _ => tree.memo[c.index()].reads_height,
            };
            // Percentages in an inline box and an anonymous one are of the box around it.
            let passes = matches!(b.kind, BoxKind::InlineBox | BoxKind::AnonymousBlock)
                || tree.memo[c.index()].passes_height;
            gives && b.level != Level::Positioned && {
                let s = style_of(styled, b.style);
                let heights = [s.height, s.min_height, s.max_height];
                passes || stretches || heights.iter().any(|l| l.has_percent())
            }
        });
        tree.memo[id.index()].reads_height = reads;
    }
    if doc.mode == Mode::Quirks {
        for id in ids {
            let passes = tree.memo[id.index()].passes_height && !fills_height(&tree, id, doc);
            for c in tree.get(id).children.clone() {
                let b = tree.get(c);
                // shortcut: in Chrome an <img> that is not broken is as these; have it here when pages
                // need it.
                let is_embedded = b.kind == BoxKind::Image
                    && b.level != Level::Positioned
                    && doc.tag_name(b.style.node()) != Some("img");
                if is_embedded || b.kind == BoxKind::InlineBox {
                    tree.memo[c.index()].passes_height = passes;
                }
            }
        }
    }
    tree
}

/// `text-transform` for all texts, which can go on with the word of the one before.
fn transform_texts(doc: &Document, tree: &mut BoxTree, ids: &[BoxId], styled: &StyledTree) {
    let mut after_letter = false;
    for id in ids {
        let b = tree.get_mut(*id);
        match (b.kind, &mut b.text) {
            (BoxKind::TextRun, Some(text)) => {
                let how = styled
                    .get(b.style.node())
                    .map_or(TextTransform::None, |s| s.text_transform);
                if how != TextTransform::None {
                    *text = transform(text, how, after_letter);
                }
                if let Some(last) = text.chars().next_back() {
                    after_letter = is_letter(last);
                }
            }
            (BoxKind::InlineBox, _) if doc.tag_name(b.style.node()) != Some("br") => {}
            _ => after_letter = false,
        }
    }
}

/// Whether it is a box in the flow or a float, not a flex container, a grid or a part of a table, with
/// `height: auto`.
fn is_auto_high(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let b = tree.get(id);
    let is_auto = |s: &ComputedStyle| s.height == Length::Auto;
    matches!(b.kind, BoxKind::BlockContainer | BoxKind::InlineBlock)
        && b.part.is_none()
        && b.level != Level::Positioned
        && !holds_items(tree, id, styled)
        && styled.get(b.style.node()).is_some_and(is_auto)
}

/// Whether the box fills the one around it in quirks mode if it has no height: `<html>`, and `<body>`
/// as a block in the flow.
pub(crate) fn fills_height(tree: &BoxTree, id: BoxId, doc: &Document) -> bool {
    let b = tree.get(id);
    let is_block = b.kind == BoxKind::BlockContainer && b.level == Level::Block && b.part.is_none();
    let is_body = doc.tag_name(b.style.node()) == Some("body");
    doc.mode == Mode::Quirks && (id == tree.root() || is_block && is_body)
}

/// Whether the `quirky_margins` at the top of the box, and at its bottom if they stay inside, do not
/// count: `<body>` and cells in quirks mode.
pub(crate) fn is_quirky_container(tree: &BoxTree, id: BoxId, doc: &Document) -> bool {
    let b = tree.get(id);
    let is_body =
        || b.kind != BoxKind::AnonymousBlock && doc.tag_name(b.style.node()) == Some("body");
    doc.mode == Mode::Quirks && (b.part == Some(TablePart::Cell) || is_body())
}

/// Whether `id` lays its content out as a flex container.
pub(crate) fn is_flex(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    lays_out_as(tree, id, styled, |d| matches!(d, Display::Flex | Display::InlineFlex))
}

/// Whether `id` lays its content out as a grid.
pub(crate) fn is_grid(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    lays_out_as(tree, id, styled, |d| matches!(d, Display::Grid | Display::InlineGrid))
}

/// Whether the children of `id` are items: `is_flex` or `is_grid`.
pub(crate) fn holds_items(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    lays_out_as(tree, id, styled, Display::holds_items)
}

fn lays_out_as(tree: &BoxTree, id: BoxId, styled: &StyledTree, is: impl Fn(Display) -> bool) -> bool {
    let b = tree.get(id);
    matches!(b.kind, BoxKind::BlockContainer | BoxKind::InlineBlock)
        && styled.get(b.style.node()).is_some_and(|s| is(s.display))
}

/// The form control that is the box, `None` too for an anonymous box in one.
pub(crate) fn control_of(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> Control {
    match tree.get(id).style {
        BoxStyleRef::Node(node) if tree.get(id).kind != BoxKind::InlineBox => {
            styled.get(node).map_or(Control::None, |s| s.control)
        }
        _ => Control::None,
    }
}

/// Whether the box has a formatting context of its own: the root, one whose `Level` is not `Block`,
/// a form control, an `InlineBlock`, an `Image`, a flex container, a grid, a part of a table, and one
/// with `overflow`. It keeps clear of floats outside, goes around those inside, and its margins do not collapse with
/// those of its children. An item has one, too, which only flex and grid know.
pub(crate) fn own_context(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let b = tree.get(id);
    id == tree.root()
        || b.level != Level::Block
        || matches!(b.kind, BoxKind::InlineBlock | BoxKind::Image)
        || holds_items(tree, id, styled)
        || control_of(tree, id, styled) != Control::None
        || b.part.is_some()
        || clips(tree, id, styled)
}

/// Whether `overflow` cuts what is in the box. That of a row does nothing.
pub(crate) fn clips(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let b = tree.get(id);
    matches!(b.kind, BoxKind::BlockContainer | BoxKind::InlineBlock)
        && matches!(b.style, BoxStyleRef::Node(_))
        && !matches!(b.part, Some(TablePart::Group | TablePart::Row))
        && styled
            .get(b.style.node())
            .is_some_and(|s| s.overflow == Overflow::Hidden)
        && id != tree.root()
        && tree.body != Some(id)
}

/// Move the `content` of `id` and of all that is in it, the static positions of `Positioned` boxes
/// included.
pub(crate) fn translate(tree: &mut BoxTree, id: BoxId, dx: f32, dy: f32) {
    if dx == 0.0 && dy == 0.0 {
        return;
    }
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        let b = tree.get_mut(id);
        b.dimensions.content.x += dx;
        b.dimensions.content.y += dy;
        stack.extend_from_slice(&b.children);
    }
}

/// How far left of its line a marker that is a shape starts, less 7 px, and how long its sides are.
/// `None` for the other kinds.
pub fn marker_symbol(kind: ListStyleType, ascent: f32) -> Option<(f32, f32)> {
    let offset = (ascent.round() * 2.0 / 3.0).floor();
    match kind {
        ListStyleType::Disc | ListStyleType::Circle | ListStyleType::Square => {
            Some((offset, ((offset + 1.0) / 2.0).floor()))
        }
        ListStyleType::Decimal | ListStyleType::Disclosure | ListStyleType::None => None,
    }
}

/// The box-model style of a box: `initial()` for boxes without a styled node
/// (anonymous wrappers, or robustness).
pub(crate) fn style_of(styled: &StyledTree, r: BoxStyleRef) -> Cow<'_, ComputedStyle> {
    let own = match r {
        BoxStyleRef::Node(id) => styled.get(id),
        BoxStyleRef::Anonymous(_) => None,
    };
    own.map_or_else(|| Cow::Owned(ComputedStyle::initial()), Cow::Borrowed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_in_one_child_list_at_most() {
        let html = format!("{}{}", "<span>".repeat(100), "a<p>b</p>".repeat(100));
        let doc = starfish_html::parse(&html);
        let styled = starfish_style::style_tree(&doc, &[]);
        let html = doc.children(doc.root())[0];
        let tree = build_box_tree(&doc, &styled, html);
        let listed: usize = tree.boxes.iter().map(|b| b.children.len()).sum();
        assert!(tree.preorder().len() > 400);
        assert!(listed < tree.len(), "{listed} of {}", tree.len());
    }

    #[test]
    fn a_flex_container_is_a_block_and_an_inline_one_is_not() {
        for (display, inline) in [
            ("flex", false),
            ("inline-flex", true),
            ("inline-block", true),
        ] {
            let doc = starfish_html::parse("<b>x</b>");
            let css = starfish_css::parse_stylesheet(&format!("b {{ display: {display} }}"));
            let tree = build_box_tree(
                &doc,
                &starfish_style::style_tree(&doc, &[css]),
                doc.children(doc.root())[0],
            );
            let is_b = |b: &&LayoutBox| {
                b.kind != BoxKind::TextRun && doc.tag_name(b.style.node()) == Some("b")
            };
            let b = tree.boxes.iter().find(is_b).unwrap();
            assert_eq!(b.is_inline_level(), inline, "{display}");
            assert_eq!(b.kind == BoxKind::BlockContainer, !inline, "{display}");
        }
    }

    fn built(html: &str, css: &str) -> (Document, StyledTree, BoxTree) {
        let mut doc = starfish_html::parse(html);
        doc.mode = Mode::Standards;
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let root = doc.children(doc.root())[0];
        let tree = build_box_tree(&doc, &styled, root);
        (doc, styled, tree)
    }

    /// The box that `<b>` generates in a `<div>`.
    fn b_box(css: &str, tag: &str) -> Option<(BoxKind, Level)> {
        let (doc, _, tree) = built(&format!("<div><{tag}></{tag}></div>"), css);
        let of = |b: &&LayoutBox| {
            b.kind != BoxKind::TextRun && doc.tag_name(b.style.node()) == Some(&tag[..1])
        };
        tree.boxes.iter().find(of).map(|b| (b.kind, b.level))
    }

    #[test]
    fn kind_and_level_of_each_display() {
        use BoxKind::{BlockContainer, InlineBlock, InlineBox};
        for (display, kind, level) in [
            ("block", BlockContainer, Level::Block),
            ("flex", BlockContainer, Level::Block),
            ("inline", InlineBox, Level::Inline),
            ("inline-block", InlineBlock, Level::Inline),
            ("inline-flex", InlineBlock, Level::Inline),
        ] {
            for (float, floats) in [("none", false), ("left", true), ("right", true)] {
                for (position, positioned) in [
                    ("static", false),
                    ("relative", false),
                    ("absolute", true),
                    ("fixed", true),
                ] {
                    let css = format!("b{{display:{display};float:{float};position:{position}}}");
                    let want = match (positioned, floats) {
                        (true, _) => (BlockContainer, Level::Positioned),
                        (false, true) => (BlockContainer, Level::Float),
                        _ => (kind, level),
                    };
                    assert_eq!(b_box(&css, "b"), Some(want), "{css}");
                    // A flex item is a block and does not float.
                    let level = if positioned {
                        Level::Positioned
                    } else {
                        Level::Block
                    };
                    let css = format!("div{{display:flex}} {css}");
                    assert_eq!(b_box(&css, "b"), Some((BlockContainer, level)), "{css}");
                }
            }
        }
        assert_eq!(b_box("b{display:none;float:left}", "b"), None);
    }

    /// The boxes under `<body>`, each as a letter, with its children in parentheses.
    fn shape(html: &str, css: &str) -> String {
        fn write(tree: &BoxTree, id: BoxId, out: &mut String) {
            let b = tree.get(id);
            let text = b.text.as_deref().unwrap_or_default();
            out.push_str(&match (b.level, b.kind) {
                (Level::Float, _) => "F".to_string(),
                (Level::Positioned, _) => "P".to_string(),
                (_, BoxKind::TextRun | BoxKind::Marker) => format!("'{text}'"),
                (_, BoxKind::BlockContainer) => "B".to_string(),
                (_, BoxKind::AnonymousBlock) => "A".to_string(),
                (_, BoxKind::InlineBox) => "i".to_string(),
                (_, kind) => format!("{kind:?}"),
            });
            if !b.children.is_empty() {
                out.push('(');
                b.children.iter().for_each(|c| write(tree, *c, out));
                out.push(')');
            }
        }
        let css = format!("u{{float:left}} s{{position:absolute}} q{{display:inline-block}} {css}");
        let (doc, _, tree) = built(html, &css);
        let mut out = String::new();
        let body = |b: &BoxId| doc.tag_name(tree.get(*b).style.node()) == Some("body");
        write(
            &tree,
            tree.preorder().into_iter().find(body).unwrap(),
            &mut out,
        );
        out
    }

    #[test]
    fn what_is_out_of_the_flow_is_with_the_text_next_to_it() {
        for (html, want) in [
            // Between blocks.
            ("<p></p><u></u> <s></s><p></p>", "B(BFPB)"),
            // Next to text, before or after it.
            ("<p></p><u></u>a<p></p>", "B(BA(F'a')B)"),
            ("<p></p>a <s></s> <p></p>", "B(BA('a 'P' ')B)"),
            ("a<u></u>b<s></s>", "B('a'F'b'P)"),
            ("<u></u><s></s>", "B(FP)"),
            ("<u>a<p></p></u>", "B(F(A('a')B))"),
            // White space counts by what is in the flow before it.
            ("<p></p> <u></u> a", "B(BA(F' a'))"),
            ("<b></b><u></u> <b></b>", "B(iF' 'i)"),
            // It does not split an inline box, but goes with the parts of one.
            ("<b>a<u></u>b</b>", "B(i('a'F'b'))"),
            ("<b><u></u>a<p></p><s></s></b> <i></i>", "B(A(F'a')BA(Pi))"),
        ] {
            assert_eq!(shape(html, ""), want, "{html}");
        }
    }

    #[test]
    fn what_overflow_cuts_does_not_make_the_page_longer() {
        let height = |html: &str| {
            let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
            let css = "body{margin:0} div{height:10px} p{margin:0;height:50px} .o{overflow:hidden}
                .r{position:relative} s{position:absolute;top:0;width:9px;height:70px} u{position:fixed;top:0;width:9px;height:90px}";
            let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
            let (viewport, images) = (crate::Viewport::from_width(100.0), crate::ImageSizes::new());
            crate::layout(&doc, &styled, viewport, &images, &crate::DefaultMeasurer).page_height()
        };
        for (html, want) in [
            ("<div><p>", 50.0),
            ("<div class=o><p>", 10.0),
            ("<div class=o><div class=r><p>", 10.0),
            // Not a box whose containing block is outside of it.
            ("<div class=o><s>", 70.0),
            ("<div class='o r'><s>", 10.0),
            ("<div class=o><div class=r><s>", 10.0),
            ("<div class=r><div class=o><s>", 70.0),
            ("<body class=o><p>", 50.0),
        ] {
            assert_eq!(height(html), want, "{html}");
        }
    }

    #[test]
    fn a_split_inline_box_keeps_its_ends_if_they_show() {
        let (split, plain) = ("B(A(i'a')BA('b'i))", "B(A('a')BA('b'))");
        for (css, want) in [
            ("", plain),
            ("b{color:red;padding:5px 0;margin:9px 0}", plain),
            ("b{padding-left:1px}", split),
            ("b{margin-right:-1px}", split),
            ("b{margin:0 -1px 0 1px}", split),
            ("b{border-top:1px solid}", split),
            ("b{background:red}", split),
            ("b{background:linear-gradient(red,blue)}", split),
            ("b{box-shadow:0 0 1px red}", split),
        ] {
            assert_eq!(shape("<b>a<p></p>b</b>", css), want, "{css}");
        }
        // Each has its own, and the ones in it are inside.
        let nested = shape("<b><b>a<p></p>b</b></b>", "b{padding:1px}");
        assert_eq!(nested, "B(A(ii'a')BA('b'ii))");
        let (_, _, tree) = built("<b>a<p></p>b</b>", "b{padding:1px}");
        let ends = tree.preorder().into_iter().map(|b| tree.get(b));
        let ends: Vec<[bool; 2]> = ends
            .filter(|b| b.kind == BoxKind::InlineBox)
            .map(|b| b.ends)
            .collect();
        assert_eq!(ends, [[true, false], [false, true]]);
    }

    #[test]
    fn only_the_summary_of_closed_details_has_a_box() {
        for (html, want) in [
            (
                "<details>a<summary>b</summary>c<p>d</p><summary>e</summary></details>",
                "B(B(B('b')))",
            ),
            (
                "<details open>a<summary>b</summary>c</details>",
                "B(B(A('a')B('b')A('c')))",
            ),
            (
                "<details>a<span><summary>b</summary></span></details>",
                "B(B)",
            ),
            (
                "<details><summary>a</summary><details><summary>b</summary></details></details>",
                "B(B(B('a')))",
            ),
        ] {
            assert_eq!(shape(html, ""), want, "{html}");
        }
    }

    #[test]
    fn white_space_between_blocks_counts_if_newlines_stay() {
        let html = "<p></p> <b><p></p></b>\n<p></p>";
        for (how, want) in [
            ("normal", "B(BBB)"),
            ("nowrap", "B(BBB)"),
            ("pre", "B(BA(' ')BA('\n')B)"),
            ("pre-line", "B(BA(' ')BA('\n')B)"),
        ] {
            assert_eq!(
                shape(html, &format!("body{{white-space:{how}}}")),
                want,
                "{how}"
            );
        }
        // But not in a flex container.
        assert_eq!(
            shape(html, "body{white-space:pre;display:flex}"),
            "B(BB(B)B)"
        );
    }

    #[test]
    fn atomic_boxes_and_images() {
        for (html, css, want) in [
            ("a<q>b<p></p></q>", "", "B('a'InlineBlock(A('b')B))"),
            ("<img src=x>a", "", "B(Image'a')"),
            ("<img src=x>a", "img{display:block}", "B(ImageA('a'))"),
            ("<img src=x>", "img{float:right}", "B(F)"),
            // Without a source there is no image, and never one of no `display`.
            ("a<img>", "", "B('a')"),
            ("a<img src=x>", "img{display:none}", "B('a')"),
            ("a<br>b", "", "B('a'i'b')"),
        ] {
            assert_eq!(shape(html, css), want, "{html} {css}");
        }
    }

    #[test]
    fn flex_items() {
        for (html, want) in [
            ("<p></p> <b>a</b> <q></q>", "B(BB('a')B)"),
            // Text is wrapped, with the line breaks in it.
            (
                "a <b></b> b<br>c <img src=x>",
                "B(A('a ')BA(' b'i'c ')Image)",
            ),
            ("<br>", "B(A(i))"),
            // `float` counts for nothing here, but a positioned box is no item.
            ("<u>a</u>b<s></s>", "B(B('a')A('b')P)"),
            // An item is a block container, whatever its `display`.
            ("<b>a<p></p></b>", "B(B(A('a')B))"),
        ] {
            assert_eq!(shape(html, "body{display:flex}"), want, "{html}");
        }
        let nested = shape("<q>a <b></b></q>", "q{display:inline-flex}");
        assert_eq!(nested, "B(InlineBlock(A('a ')B))");
    }

    #[test]
    fn order_sorts_the_children_of_a_flex_container() {
        let flex = "body{display:flex} .x{order:1} .y{order:-1}";
        for (html, css, want) in [
            // Those with the same one stay as they are.
            ("<b class=x>a</b><b>b</b><b class=y>c</b><b>d</b><b class=y>e</b><b class=x>f</b>", flex, "cebdaf"),
            // Text has 0, whatever its container has, also with a `<br>` in it.
            ("a<b>b</b>", "body{display:flex;order:1}", "ab"),
            ("a<b class=x>b</b>c<b class=y>d</b>e<br class=y>f", flex, "dacefb"),
            // So has a positioned box, but not one that would float.
            ("<s class=x>a</s><b>b</b><s class=y>c</s><b class=y>d</b>", flex, "dabc"),
            ("<b>a</b><u class=y>b</u>", flex, "ba"),
            ("<table class=x><td>a</table><q>b</q>", flex, "ba"),
            ("<q><b class=x>a</b><b>b</b></q>", "q{display:inline-flex} .x{order:1}", "ba"),
            // Not in what is in an item, nor outside of a flex container.
            ("<b><p class=x>a</p><p>b</p></b>c", flex, "abc"),
            ("<b class=x>a</b>b<p class=y>c</p>", ".x{order:1} .y{order:-1}", "abc"),
            ("<details open><summary class=x>a</summary><b class=x>b</b><b class=y>c</b></details>", "details{display:flex} .x{order:1} .y{order:-1}", "bca"),
            // The numbers of a list are in the order of the document.
            ("<ol><li class=x>a<li>b<li class=y>c", "ol{display:flex} .x{order:1} .y{order:-1}", "3.c2.b1.a"),
        ] {
            let letters: String = shape(html, css).split('\'').skip(1).step_by(2).collect();
            assert_eq!(letters, want, "{html}");
        }
    }

    #[test]
    fn a_marker_is_where_the_first_line_is_going_to_be() {
        for (html, css, want) in [
            ("<li>a", "", "B(B('•''a'))"),
            ("<li>", "", "B(B('•'))"),
            ("<li>a", "li{list-style:circle}", "B(B('◦''a'))"),
            ("<li>a", "li{list-style:square}", "B(B('▪''a'))"),
            ("<li>a", "li{list-style:none}", "B(B('a'))"),
            ("<li>a", "li{display:inline}", "B(i('a'))"),
            ("<li>a", "li{display:flex}", "B(B(A('a')))"),
            ("<li><u></u>a", "", "B(B('•'F'a'))"),
            ("<li><u></u>", "", "B(B('•'F))"),
            // In the first plain block that has text.
            ("<li><p>a</p>b", "", "B(B(B('•''a')A('b')))"),
            ("<li>a<p></p>", "", "B(B(A('•''a')B))"),
            ("<li><div><p>a", "", "B(B(B(B('•''a'))))"),
            ("<li><b></b> <p>a", "", "B(B(A(i' ')B('•''a')))"),
            ("<li><u></u><p>a", "", "B(B(FB('•''a')))"),
            // An inline box that takes room makes a line.
            (
                "<li><b></b> <p>a",
                "b{padding:1px}",
                "B(B(A('•'i' ')B('a')))",
            ),
            // Not in an empty one before it, and beside them if all are.
            ("<li><div></div>a", "", "B(B(BA('•''a')))"),
            ("<li><p></p><p>a", "", "B(B(BB('•''a')))"),
            (
                "<li><ul><li></ul>a",
                "li li{list-style:none}",
                "B(B(B(B)A('•''a')))",
            ),
            (
                "<li><ul></ul><p><u>b</u></p>a",
                "",
                "B(B(BB(F('b'))A('•''a')))",
            ),
            ("<li><p></p><p></p>", "", "B(B(A('•')BB))"),
            ("<li><p>a", "p{display:flex}", "B(B(B(A('a'))))"),
            ("<li><ul><li>a", "", "B(B(B(B('•''a'))))"),
        ] {
            let css = format!("ul{{list-style:disc}} {css}");
            assert_eq!(shape(html, &css), want, "{html} {css}");
        }
    }

    #[test]
    fn list_items_are_numbered() {
        for (html, want) in [
            ("<ol><li><li><li></ol>", "1. 2. 3."),
            ("<ol start=5><li><li></ol>", "5. 6."),
            (
                "<ol start=-1><li><li value=9><p></p><li></ol>",
                "-1. 9. 10.",
            ),
            ("<ol start=x><li><li value=1.5></ol>", "1. 2."),
            // The first item has no place for its marker; the 1 is that of the list in it.
            ("<ol><li><ol><li>a</ol><li></ol>", "1. 2."),
            // An item that is none is not counted, and one without a marker is.
            ("<ol><li><li class=n><li class=m><li></ol>", "1. 3."),
            ("<ul start=5><li></ul>", "1."),
            (
                "<ol start=2147483647><li><li></ol>",
                "2147483647. 2147483647.",
            ),
            (
                "<ol start=-2147483648><li><li></ol>",
                "-2147483647. -2147483646.",
            ),
        ] {
            let css = "ul,ol{list-style:decimal} .n{display:inline} .m{list-style:none}";
            let (_, _, tree) = built(html, css);
            let markers = tree.preorder().into_iter().map(|b| tree.get(b));
            let markers = markers.filter(|b| b.kind == BoxKind::Marker);
            let texts: Vec<&str> = markers.map(|b| b.text.as_deref().unwrap()).collect();
            assert_eq!(texts.join(" "), want, "{html}");
        }
    }

    #[test]
    fn marker_shapes() {
        // DejaVu Sans at 16 px.
        assert_eq!(marker_symbol(ListStyleType::Disc, 14.85), Some((10.0, 5.0)));
        assert_eq!(marker_symbol(ListStyleType::Circle, 14.4), Some((9.0, 5.0)));
        assert_eq!(
            marker_symbol(ListStyleType::Square, 26.0),
            Some((17.0, 9.0))
        );
        assert_eq!(marker_symbol(ListStyleType::Decimal, 15.0), None);
        assert_eq!(marker_symbol(ListStyleType::None, 15.0), None);
    }

    #[test]
    fn who_has_a_formatting_context_of_its_own() {
        for (tag, css, want) in [
            ("b", "b{display:block}", false),
            ("b", "b{display:block;position:relative}", false),
            ("b", "b{display:flex}", true),
            ("b", "b{display:inline-flex}", true),
            ("b", "b{display:inline-block}", true),
            ("b", "b{float:left}", true),
            ("b", "b{position:absolute}", true),
            ("img src=x", "img{display:block}", true),
            ("b", "b{display:block;overflow:hidden}", true),
            ("b", "b{display:table}", true),
            ("td", "", true),
            // `overflow` of this one is that of the page, but only if the root has none.
            ("body", "body{overflow:hidden}", false),
            ("body", "html,body{overflow:hidden}", true),
        ] {
            let html = match tag {
                "td" => "<table><td>".to_string(),
                _ => format!("<{tag}>"),
            };
            let (doc, styled, tree) = built(&html, css);
            let tag = tag.split(' ').next();
            let of = |b: &BoxId| doc.tag_name(tree.get(*b).style.node()) == tag;
            let b = tree.preorder().into_iter().find(of).unwrap();
            assert_eq!(own_context(&tree, b, &styled), want, "{css}");
            assert!(own_context(&tree, tree.root(), &styled));
        }
        // An anonymous block has none, whatever the style it shows.
        let (_, styled, tree) = built("<div>a<p></p></div>", "div{float:left}");
        let anonymous = |b: &BoxId| tree.get(*b).kind == BoxKind::AnonymousBlock;
        let anonymous = tree.preorder().into_iter().find(anonymous).unwrap();
        assert!(!own_context(&tree, anonymous, &styled));
        assert!(!is_flex(&tree, anonymous, &styled));
    }

    #[test]
    fn many_floats_and_items_take_linear_time() {
        let html = format!("a{}", "<u></u> <li>x</li> ".repeat(20_000));
        let (_, _, tree) = built(&html, "u{float:left} li{list-style:decimal}");
        assert!(tree.len() > 80_000);
    }

    #[test]
    fn preorder_skips_unreachable_boxes() {
        let node = Document::new().root();
        let style = BoxStyleRef::Node(node);
        let mut t = BoxTree::with_root(LayoutBox::new(BoxKind::BlockContainer, style));
        let mut add = |parent: BoxId, kind: BoxKind| {
            let id = t.push(LayoutBox::new(kind, style));
            t.get_mut(parent).children.push(id);
            id
        };
        let root = BoxId(0);
        let a = add(root, BoxKind::AnonymousBlock);
        let b = add(root, BoxKind::BlockContainer);
        let a1 = add(a, BoxKind::LineBox);
        t.push(LayoutBox::new(BoxKind::TextRun, style));
        assert_eq!(t.preorder(), [root, a, a1, b]);
        assert_eq!(t.len(), 5);
        assert_eq!(t.box_for(node), Some(root));
        assert_eq!(b.index(), 2);
    }
}
