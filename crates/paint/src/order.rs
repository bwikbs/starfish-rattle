// Ported from starfish-rs crates/paint/src/order.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// One loop sorts the boxes, where that file goes over each stacking context three times. The opacity
// of inline elements is not from it: starfish-rs paints them opaque.
//! The order in which the boxes of a page are painted (CSS 2.1 Appendix E, without `z-index`).

use starfish_dom::{Document, NodeId};
use starfish_layout::{BoxId, BoxKind, BoxTree, LayoutBox, Level};
use starfish_style::{ComputedStyle, Display, Position, StyledTree};

pub(crate) enum Step {
    /// What follows up to its `Close` is one picture of this opacity, which is below 1.
    Open(f32),
    Close,
    /// The box itself, without its children. The opacity is that of the inline elements around a
    /// word or a marker; it is 1 for all other boxes.
    Paint(BoxId, f32),
    /// The picture of an `Image`, whose `Paint` is only its background and border.
    Picture(BoxId),
}

/// A box that is painted as a whole, with what is in it but for what the stacking context around
/// it has in `raised`.
struct Group {
    id: BoxId,
    opacity: f32,
    /// The blocks in the flow.
    blocks: Vec<BoxId>,
    floats: Vec<Item>,
    /// The words, inline-blocks, images and flex items.
    inlines: Vec<Item>,
    /// If the box is a stacking context: what is positioned or translucent in it.
    raised: Vec<Item>,
}

impl Group {
    fn new(id: BoxId, opacity: f32) -> Group {
        Group { id, opacity, blocks: Vec::new(), floats: Vec::new(), inlines: Vec::new(), raised: Vec::new() }
    }

    fn begin(&self, f: &mut impl FnMut(Step)) {
        if self.opacity < 1.0 {
            f(Step::Open(self.opacity));
        }
        f(Step::Paint(self.id, 1.0));
    }

    /// Moves what comes after the blocks onto the stack `todo`.
    fn put_rest(&mut self, todo: &mut Vec<Option<Item>>) {
        if self.opacity < 1.0 {
            todo.push(None);
        }
        for list in [&mut self.raised, &mut self.inlines, &mut self.floats] {
            todo.extend(std::mem::take(list).into_iter().rev().map(Some));
        }
    }
}

#[derive(Clone, Copy)]
enum Item {
    /// An index into the groups.
    Group(usize),
    /// A word or a marker, and the opacity of the inline elements around it.
    Word(BoxId, f32),
    Picture(BoxId),
}

/// Calls `f` with each step, from the root on.
pub(crate) fn walk(tree: &BoxTree, doc: &Document, styled: &StyledTree, mut f: impl FnMut(Step)) {
    let opacity = own_style(tree.get(tree.root()), styled).map_or(1.0, |s| s.opacity);
    let root = Group::new(tree.root(), opacity);
    root.begin(&mut f);
    // This paints the blocks of the root, which are next: most boxes are done when they are met.
    let mut groups = sort(root, tree, doc, styled, &mut f);
    // What is to come, the last one first. `None` closes a picture.
    let mut todo = Vec::new();
    groups[0].put_rest(&mut todo);
    while let Some(item) = todo.pop() {
        match item {
            None => f(Step::Close),
            Some(Item::Word(id, opacity)) => f(Step::Paint(id, opacity)),
            Some(Item::Picture(id)) => f(Step::Picture(id)),
            Some(Item::Group(n)) => {
                let group = &mut groups[n];
                group.begin(&mut f);
                for id in std::mem::take(&mut group.blocks) {
                    f(Step::Paint(id, 1.0));
                }
                group.put_rest(&mut todo);
            }
        }
    }
}

/// A box to be sorted.
struct Spot {
    id: BoxId,
    /// The groups around it: the nearest one, and that of its stacking context.
    group: usize,
    context: usize,
    /// Its parent is a flex container.
    is_item: bool,
}

/// Puts each box into the list that it is painted from, in document order, but for the blocks of `root`:
/// those are painted. `root` is the first group.
fn sort(
    root: Group,
    tree: &BoxTree,
    doc: &Document,
    styled: &StyledTree,
    f: &mut impl FnMut(Step),
) -> Vec<Group> {
    let inlines = Inlines::new(tree, doc, styled);
    let b = tree.get(root.id);
    let mut groups = vec![root];
    let mut stack = Vec::new();
    push_children(&mut stack, b, own_style(b, styled), 0, 0);
    while let Some(Spot { id, mut group, mut context, is_item }) = stack.pop() {
        let b = tree.get(id);
        if matches!(b.kind, BoxKind::TextRun | BoxKind::Marker) {
            // shortcut: a translucent inline element is taken apart into its words and boxes, so where
            // these overlap they show through each other; make it a group when layout keeps a box for it.
            let inline = inlines.at(b.style.node());
            let list = if inline.is_raised { &mut groups[context].raised } else { &mut groups[group].inlines };
            list.push(Item::Word(id, inline.opacity));
            continue;
        }
        let style = own_style(b, styled);
        if let Some(s) = style {
            let inline = doc.parent(b.style.node()).map_or(Inline::NONE, |p| inlines.at(p));
            let opacity = s.opacity * inline.opacity;
            let is_context = opacity < 1.0 || s.position == Position::Fixed;
            let is_raised = is_context || inline.is_raised || s.position != Position::Static;
            if b.kind != BoxKind::InlineBlock && b.level == Level::Block && !is_raised && !is_item {
                match group {
                    0 => f(Step::Paint(id, 1.0)),
                    _ => groups[group].blocks.push(id),
                }
            } else {
                let new = groups.len();
                let list = if is_raised {
                    &mut groups[context].raised
                } else if b.level == Level::Float {
                    &mut groups[group].floats
                } else {
                    &mut groups[group].inlines
                };
                list.push(Item::Group(new));
                groups.push(Group::new(id, opacity));
                group = new;
                if is_context {
                    context = new;
                }
            }
            if b.kind == BoxKind::Image {
                groups[group].inlines.push(Item::Picture(id));
            }
        }
        push_children(&mut stack, b, style, group, context);
    }
    groups
}

fn push_children(stack: &mut Vec<Spot>, b: &LayoutBox, style: Option<&ComputedStyle>, group: usize, context: usize) {
    let is_item = style.is_some_and(|s| matches!(s.display, Display::Flex | Display::InlineFlex));
    stack.extend(b.children.iter().rev().map(|&id| Spot { id, group, context, is_item }));
}

/// The style of the element that `b` is the box of. A line, an anonymous block, a word and a marker
/// only have that of the element around them.
pub(crate) fn own_style<'a>(b: &LayoutBox, styled: &'a StyledTree) -> Option<&'a ComputedStyle> {
    match b.kind {
        BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image => styled.get(b.style.node()),
        BoxKind::InlineBox | BoxKind::AnonymousBlock | BoxKind::LineBox | BoxKind::TextRun | BoxKind::Marker => None,
    }
}

/// What the inline elements around something do to it.
#[derive(Clone, Copy)]
struct Inline {
    /// The product of their opacities.
    opacity: f32,
    /// One of them is positioned or translucent.
    is_raised: bool,
}

impl Inline {
    const NONE: Inline = Inline { opacity: 1.0, is_raised: false };
}

/// The inline elements of a page. Layout leaves no box for them.
struct Inlines {
    /// By node index: the node and those around it, up to the first element with a box, which has
    /// its own place in the order. Empty if no element of the page is positioned or translucent.
    of_node: Vec<Inline>,
}

impl Inlines {
    fn new(tree: &BoxTree, doc: &Document, styled: &StyledTree) -> Inlines {
        let raises = |s: &ComputedStyle| s.opacity < 1.0 || s.position != Position::Static;
        if !(0..doc.len()).any(|i| styled.get(NodeId::from_index(i)).is_some_and(raises)) {
            return Inlines { of_node: Vec::new() };
        }
        let mut has_box = vec![false; doc.len()];
        for id in tree.preorder() {
            let b = tree.get(id);
            if own_style(b, styled).is_some() {
                has_box[b.style.node().index()] = true;
            }
        }
        let mut of_node = vec![Inline::NONE; doc.len()];
        // A parent comes before its children.
        let mut stack = vec![doc.root()];
        while let Some(node) = stack.pop() {
            if let (false, Some(s)) = (has_box[node.index()], styled.get(node)) {
                let around = doc.parent(node).map_or(Inline::NONE, |p| of_node[p.index()]);
                of_node[node.index()] =
                    Inline { opacity: around.opacity * s.opacity, is_raised: around.is_raised || raises(s) };
            }
            let mut child = doc.first_child(node);
            while let Some(c) = child {
                stack.push(c);
                child = doc.next_sibling(c);
            }
        }
        Inlines { of_node }
    }

    fn at(&self, node: NodeId) -> Inline {
        self.of_node.get(node.index()).copied().unwrap_or(Inline::NONE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page};

    /// The steps as text: the `id` of a box, a word, and `(opacity ..)` around a picture. Not `<html>` and `<body>`.
    fn order(html: &str, css: &str) -> String {
        let css = format!(".b{{display:inline-block;width:9px;height:9px}} .r{{position:relative}} {css}");
        let (doc, styled, tree) = page(html, &css, 400.0, &fonts());
        let mut out = Vec::new();
        walk(&tree, &doc, &styled, |step| match step {
            Step::Open(opacity) => out.push(format!("({opacity}")),
            Step::Close => out.push(")".to_string()),
            Step::Picture(id) => {
                out.push(format!("img{}", doc.get_attribute(tree.get(id).style.node(), "id").unwrap()));
            }
            Step::Paint(id, opacity) => {
                let b = tree.get(id);
                let node = b.style.node();
                if let Some(text) = &b.text {
                    out.push(if opacity < 1.0 { format!("{text}*{opacity}") } else { text.clone() });
                } else if let Some(id) = doc.get_attribute(node, "id") {
                    out.push(format!("#{id}"));
                } else if !matches!(doc.tag_name(node), Some("html" | "body")) {
                    out.push("?".to_string());
                }
            }
        });
        out.join(" ")
    }

    #[test]
    fn blocks_then_floats_then_the_line() {
        let html = "<div id=a>one<i id=f style='float:left'>two</i> <i id=i class=b>three</i></div>\
                    <div id=b>four<div id=c></div></div>";
        assert_eq!(order(html, ""), "#a #b #c #f two one #i three four");
    }

    #[test]
    fn floats_and_inline_blocks_are_painted_whole() {
        // Each has its own blocks, floats and text.
        let inner = |id: &str| format!("x{id}<div id=b{id}></div><p id=f{id} style='float:left'>y{id}</p>");
        let html = format!("<div id=f style='float:left'>{}</div><i id=i class=b>{}</i>", inner("1"), inner("2"));
        assert_eq!(order(&html, ""), "#f #b1 #f1 y1 x1 #i #b2 #f2 y2 x2");
    }

    #[test]
    fn flex_items_are_painted_whole() {
        let html = "<div id=f><div id=a>one<div id=b></div></div><div id=c>two</div>three</div><div id=d>four</div>";
        assert_eq!(order(html, "#f{display:flex}"), "#f #d #a #b one #c two three four");
        assert_eq!(order(html, "#f{display:inline-flex}"), "#d #f #a #b one #c two three four");
        // What is in an item is not one.
        assert_eq!(order(html, ""), "#f #a #b #c #d one two three four");
    }

    #[test]
    fn the_box_of_an_image_is_painted_with_its_kind() {
        // That of a block is among the blocks, and its picture in the line.
        let html = "<img id=a src=x style='display:block'><img id=b src=x style='float:left'>one\
                    <img id=c src=x><img id=d src=x class=r><div id=e></div>";
        assert_eq!(order(html, ""), "#a #e #b imgb imga one #c imgc #d imgd");
        assert_eq!(order("<div id=f><img id=a src=x></div><p id=p></p>", "#f{display:flex}"), "#f #p #a imga");
    }

    #[test]
    fn positioned_boxes_come_last_in_document_order() {
        let html = "<div id=a class=r>one<div id=b class=r>two</div></div>\
                    <p id=f style='float:left'><i id=c class='b r'></i></p>\
                    <i id=d style='position:absolute'>three</i><div id=e>four</div>";
        assert_eq!(order(html, ""), "#e #f four #a one #b two #c #d three");
    }

    #[test]
    fn a_stacking_context_keeps_what_is_positioned_in_it() {
        // A relative box is none: #c is behind #d for `fixed` and `opacity` only.
        let html = |css: &str| {
            let html = "<div id=a><div id=b class=r></div><p id=c class=r>one</p>two</div><div id=d class=r></div>three";
            order(html, &format!("#a{{{css}}}"))
        };
        assert_eq!(html(""), "#a two three #b #c one #d");
        assert_eq!(html("position:relative"), "three #a two #b #c one #d");
        assert_eq!(html("position:fixed"), "three #a two #b #c one #d");
        assert_eq!(html("opacity:.5"), "three (0.5 #a two #b #c one ) #d");
        // A float is not one either, so that what is positioned in it goes past #d's words.
        assert_eq!(html("float:left"), "#a two three #b #c one #d");
        // One in another.
        let nested = "<div id=a style='opacity:.5'><div id=b class=r><p id=c style='opacity:.25'>one</p></div>two</div>";
        assert_eq!(order(nested, ""), "(0.5 #a two #b (0.25 #c one ) )");
    }

    #[test]
    fn the_root_is_a_stacking_context() {
        assert_eq!(order("<div id=a class=r>one</div>two", "html{opacity:.5}"), "(0.5 two #a one )");
    }

    #[test]
    fn inline_elements_with_an_opacity() {
        // Words take it; a box is a picture of its own, with its own opacity in it.
        let html = "<span style='opacity:.5'>one <b style='opacity:.5'>two <i id=a class=b>three</i></b>\
                    <i id=c class=b style='opacity:.5'>x</i> <em style='float:left' id=d>y</em></span> four";
        assert_eq!(order(html, ""), "four one*0.5 two*0.25 (0.25 #a three ) (0.25 #c x ) (0.5 #d y )");
        // Also the blocks that split it.
        assert_eq!(order("<b style='opacity:.5'>one<div id=a>two</div></b>", ""), "one*0.5 (0.5 #a two )");
        // The opacity of a block is not that of its words.
        assert_eq!(order("<div id=a style='opacity:.5'>one <b>two</b></div>", ""), "(0.5 #a one two )");
    }

    #[test]
    fn relative_inline_elements_are_raised_with_their_content() {
        let html = "one <span class=r>two <i id=a class=b>three</i> <b>four</b></span> five<p id=p class=r></p>";
        assert_eq!(order(html, ""), "one five two #a three four #p");
    }
}
