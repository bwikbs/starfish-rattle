// Ported from starfish-rs crates/layout/src/boxtree.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Box tree model + generation: `BoxKind`, `BoxStyleRef`, `LayoutBox`, the
//! `BoxTree` arena, whitespace collapsing, and the anonymous-block rule.

use std::borrow::Cow;

use starfish_dom::{Document, NodeId, NodeKind};
use starfish_style::{ComputedStyle, Display, ListStyleType, StyledTree};

use crate::block::{MeasureKey, Measured};
use crate::dimensions::Dimensions;
use crate::intrinsic::ContentWidths;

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
    /// Block container or flex container. Its children are `Level::Block` or `LineBox`es, and
    /// either can have `Float` and `Positioned` boxes among them.
    BlockContainer,
    /// A `display: inline` element. Layout flattens it into lines, so none is
    /// left in a laid-out tree.
    InlineBox,
    /// Synthesized block wrapping a run of inline-level siblings.
    AnonymousBlock,
    /// A run of text. After layout: one word, child of a `LineBox`.
    TextRun,
    /// One line produced by inline layout. Its children are the `Marker` (first), `TextRun`s,
    /// `InlineBlock`s and `Image`s, and the `Float`s and `Positioned` boxes met on it.
    LineBox,
    /// `inline-block` or `inline-flex`.
    InlineBlock,
    /// The marker of a list item. `text` is one of `"•"`, `"◦"`, `"▪"`, or a number: `"1."`.
    Marker,
    /// An `<img>` with a `src`. No children. Its natural size is that of `style.node()` in
    /// `ImageSizes`.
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
    /// `TextRun`: the width of the space up to the next word or atomic box on the line, 0 at its end.
    /// The lines of text decorations go on over it.
    pub trail: f32,
    /// How many decorations are on `trail`: the first ones of `ComputedStyle::decorations`.
    pub trail_decorations: usize,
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
        }
    }

    /// True if this box participates in inline flow.
    pub fn is_inline_level(&self) -> bool {
        self.level == Level::Inline
    }
}

/// What layout keeps about a box that `build_box_tree` made, to find it once.
#[derive(Debug, Clone, Default)]
pub(crate) struct Memo {
    #[allow(dead_code)] // Until the package FIT.
    pub widths: Option<ContentWidths>,
    /// What `measure` was last asked, and its answer.
    pub measured: Option<(MeasureKey, Measured)>,
    /// `Positioned`: which point of the box is at its static position (0 is the left or top edge,
    /// 0.5 the middle, 1 the right or bottom one). Only flex sets another than 0.
    pub static_align: [f32; 2],
    /// How often it was placed, and measured.
    #[cfg(test)]
    pub visits: (u32, u32),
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
}

impl BoxTree {
    pub(crate) fn with_root(root: LayoutBox) -> BoxTree {
        BoxTree {
            boxes: vec![root],
            root: BoxId(0),
            memo: Vec::new(),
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

    /// Bottom edge of the root's margin box.
    pub fn page_height(&self) -> f32 {
        let r = self.get(self.root).dimensions.margin_box();
        r.y + r.height
    }
}

/// Collapse runs of ASCII whitespace to a single U+0020 space. Leading/trailing
/// whitespace collapses to a single leading/trailing space (kept here; inline
/// layout drops them at line edges).
// As of starfish-rs 8866dd1: 31d09d3 turned whitespace-only text into "", which
// joined the words of `<b>a</b> <b>b</b>`.
fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_ascii_whitespace() {
            in_ws = true;
        } else {
            if in_ws {
                out.push(' ');
            }
            in_ws = false;
            out.push(c);
        }
    }
    if in_ws {
        out.push(' ');
    }
    out
}

/// Generate the box for one DOM node (and its subtree). `None` if the node
/// produces no box (display:none element, or neither text nor element).
/// Recursion depth is that of the document (the HTML parser caps it at 512).
fn build_node(
    tree: &mut BoxTree,
    doc: &Document,
    styled: &StyledTree,
    id: NodeId,
    parent_elem: NodeId,
) -> Option<BoxId> {
    match doc.kind(id) {
        NodeKind::Text(raw) => {
            let mut b = LayoutBox::new(BoxKind::TextRun, BoxStyleRef::Node(parent_elem));
            b.text = Some(collapse_ws(raw));
            Some(tree.push(b))
        }
        NodeKind::Element(_) => {
            let kind = match styled.get(id).map_or(Display::Inline, |s| s.display) {
                Display::None => return None,
                Display::Block | Display::Flex => BoxKind::BlockContainer,
                Display::Inline | Display::InlineBlock | Display::InlineFlex => BoxKind::InlineBox,
            };
            let b = tree.push(LayoutBox::new(kind, BoxStyleRef::Node(id)));
            let mut children = build_children(tree, doc, styled, id);
            if kind == BoxKind::BlockContainer {
                children = wrap_anonymous_blocks(tree, children, id);
            }
            tree.get_mut(b).children = children;
            Some(b)
        }
        _ => None,
    }
}

/// Generate child boxes for an element, applying whitespace dropping between
/// block siblings.
fn build_children(
    tree: &mut BoxTree,
    doc: &Document,
    styled: &StyledTree,
    elem: NodeId,
) -> Vec<BoxId> {
    let in_inline = styled
        .get(elem)
        .is_some_and(|s| s.display == Display::Inline);
    let mut raw: Vec<BoxId> = Vec::new();
    for child in doc.children(elem) {
        // Whitespace-only text counts only next to inline content: after an
        // inline-level box, or inside an inline element (`a<b> </b>c`).
        if let NodeKind::Text(t) = doc.kind(child)
            && t.chars().all(|c| c.is_ascii_whitespace())
        {
            let after_inline = raw.last().is_some_and(|b| tree.get(*b).is_inline_level());
            if t.is_empty() || !after_inline && !in_inline {
                continue;
            }
        }
        let Some(b) = build_node(tree, doc, styled, child, elem) else {
            continue;
        };
        // An inline box is split around the blocks in it (CSS 2.1 §9.2.1.1).
        // Nested inline boxes were split before, so the blocks are its children.
        // shortcut: its parts are left out, as nothing of an inline box but its
        // text is laid out; make them when it has a border or a background.
        let inner = tree.get(b);
        let holds_block = |c: &BoxId| !tree.get(*c).is_inline_level();
        if inner.kind == BoxKind::InlineBox && inner.children.iter().any(holds_block) {
            // Moved: a copy at each level would take depth times blocks.
            raw.append(&mut std::mem::take(&mut tree.get_mut(b).children));
        } else {
            raw.push(b);
        }
    }
    raw
}

/// If children mix block- and inline-level boxes, wrap each maximal run of
/// inline-level children in an `AnonymousBlock`. If all inline or all block,
/// return unchanged.
fn wrap_anonymous_blocks(tree: &mut BoxTree, children: Vec<BoxId>, elem: NodeId) -> Vec<BoxId> {
    let has_block = children.iter().any(|c| !tree.get(*c).is_inline_level());
    let has_inline = children.iter().any(|c| tree.get(*c).is_inline_level());
    if !(has_block && has_inline) {
        return children;
    }

    let mut out: Vec<BoxId> = Vec::new();
    let mut run: Vec<BoxId> = Vec::new();
    for c in children {
        if tree.get(c).is_inline_level() {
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
    if run.is_empty() {
        return;
    }
    let mut anon = LayoutBox::new(BoxKind::AnonymousBlock, BoxStyleRef::Anonymous(elem));
    anon.children = std::mem::take(run);
    out.push(tree.push(anon));
}

/// Build the box tree from `root_element`, which is forced to a
/// `BlockContainer` (the initial containing block is block).
pub(crate) fn build_box_tree(doc: &Document, styled: &StyledTree, root_element: NodeId) -> BoxTree {
    let root = LayoutBox::new(BoxKind::BlockContainer, BoxStyleRef::Node(root_element));
    let mut tree = BoxTree::with_root(root);
    let children = build_children(&mut tree, doc, styled, root_element);
    let children = wrap_anonymous_blocks(&mut tree, children, root_element);
    let root = tree.root();
    tree.get_mut(root).children = children;
    tree.memo.resize(tree.len(), Memo::default());
    tree
}

/// Whether `id` lays its content out as a flex container.
pub(crate) fn is_flex(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let b = tree.get(id);
    let flex = |s: &ComputedStyle| matches!(s.display, Display::Flex | Display::InlineFlex);
    matches!(b.kind, BoxKind::BlockContainer | BoxKind::InlineBlock)
        && styled.get(b.style.node()).is_some_and(flex)
}

/// Whether the box has a formatting context of its own: the root, one whose `Level` is not `Block`,
/// an `InlineBlock`, an `Image` and a flex container. It keeps clear of floats outside, goes around
/// those inside, and its margins do not collapse with those of its children.
/// A flex item has one, too, which only flex knows.
pub(crate) fn own_context(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let b = tree.get(id);
    id == tree.root()
        || b.level != Level::Block
        || matches!(b.kind, BoxKind::InlineBlock | BoxKind::Image)
        || is_flex(tree, id, styled)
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
        ListStyleType::Decimal | ListStyleType::None => None,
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
    fn collapse_internal_and_edges() {
        assert_eq!(collapse_ws("a   b\n\tc"), "a b c");
        assert_eq!(collapse_ws("  hi  "), " hi ");
        // Was "" in 31d09d3 (see `collapse_ws`).
        assert_eq!(collapse_ws("   "), " ");
        assert_eq!(collapse_ws(""), "");
        assert_eq!(collapse_ws("word"), "word");
    }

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
