// Ported from starfish-rs crates/paint/src/order.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// One loop sorts the boxes, where that file goes over each stacking context three times. The opacity
// of inline elements is not from it: starfish-rs paints them opaque.
//! The order in which the boxes of a page are painted (CSS 2.1 Appendix E).

use starfish_dom::{Document, NodeId};
use starfish_layout::{BoxId, BoxKind, BoxTree, LayoutBox, Level, transform_of};
use starfish_style::{ComputedStyle, Position, StyledTree};

use crate::clip::Clips;

pub(crate) enum Step {
    /// What follows is cut to the padding box of this box, and by all that cuts that. Only if it is not
    /// what it was, and before the `Open` of a box that is cut.
    Clip(Option<BoxId>),
    /// What follows up to its `Close` is one picture of this opacity, which is below 1.
    Open(f32),
    Close,
    /// The box itself, without its children. The opacity is that of the inline elements around a
    /// word or a marker; it is 1 for all other boxes.
    Paint(BoxId, f32),
    /// The joined borders of a table.
    Lines(BoxId),
    /// The picture of an `Image`, whose `Paint` is only its background and border.
    Picture(BoxId),
}

/// A box that is painted as a whole, with what is in it but for what the stacking context around
/// it has in `raised`.
struct Group {
    id: BoxId,
    opacity: f32,
    /// The blocks in the flow. With `true`: the joined borders of this table, which are above the blocks in it.
    blocks: Vec<(BoxId, bool)>,
    floats: Vec<Item>,
    /// The words, inline-blocks, images and the items of flex containers and grids.
    inlines: Vec<Item>,
    /// If the box is a stacking context: what is positioned, transformed, translucent or has a `z-index` in it, with
    /// that, which is 0 for `auto`.
    raised: Vec<(i32, Item)>,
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

    /// Moves what comes after the box itself onto the stack `todo`. This is the group `n`.
    fn put_rest(&mut self, n: usize, todo: &mut Vec<Option<Item>>) {
        if self.opacity < 1.0 {
            todo.push(None);
        }
        let mut below = std::mem::take(&mut self.raised);
        // Those with the same one stay in document order.
        below.sort_by_key(|(z, _)| *z);
        let above = below.split_off(below.partition_point(|(z, _)| *z < 0));
        todo.extend(above.into_iter().rev().map(|(_, item)| Some(item)));
        for list in [&mut self.inlines, &mut self.floats] {
            todo.extend(std::mem::take(list).into_iter().rev().map(Some));
        }
        todo.push(Some(Item::Blocks(n)));
        todo.extend(below.into_iter().rev().map(|(_, item)| Some(item)));
    }
}

#[derive(Clone, Copy)]
enum Item {
    /// An index into the groups.
    Group(usize),
    /// The blocks of a group.
    Blocks(usize),
    /// A word, a marker or a part of an inline element, and the opacity of the inline elements around it.
    Word(BoxId, f32),
    Picture(BoxId),
}

/// Calls `f` with each step, from the root on.
pub(crate) fn walk(tree: &BoxTree, doc: &Document, styled: &StyledTree, clips: &Clips, mut f: impl FnMut(Step)) {
    let mut clip = None;
    // The `Open` before the box that it is for, which tells what cuts both.
    let mut open = None;
    let mut f = |step: Step| match step {
        Step::Open(_) => open = Some(step),
        Step::Paint(id, _) | Step::Picture(id) | Step::Lines(id) => {
            let by = if matches!(step, Step::Lines(_)) { clips.of_lines(id) } else { clips.of(id) };
            if by != clip {
                clip = by;
                f(Step::Clip(by));
            }
            if let Some(open) = open.take() {
                f(open);
            }
            f(step);
        }
        _ => f(step),
    };
    let opacity = own_style(tree.get(tree.root()), styled).map_or(1.0, |s| s.opacity);
    let root = Group::new(tree.root(), opacity);
    root.begin(&mut f);
    // This paints the blocks of the root, which are next: most boxes are done when they are met.
    let mut groups = sort(root, tree, doc, styled, &mut f);
    // What is to come, the last one first. `None` closes a picture.
    let mut todo = Vec::new();
    groups[0].put_rest(0, &mut todo);
    while let Some(item) = todo.pop() {
        match item {
            None => f(Step::Close),
            Some(Item::Word(id, opacity)) => f(Step::Paint(id, opacity)),
            Some(Item::Picture(id)) => f(Step::Picture(id)),
            Some(Item::Group(n)) => {
                let group = &mut groups[n];
                group.begin(&mut f);
                group.put_rest(n, &mut todo);
            }
            Some(Item::Blocks(n)) => {
                for (id, is_lines) in std::mem::take(&mut groups[n].blocks) {
                    f(if is_lines { Step::Lines(id) } else { Step::Paint(id, 1.0) });
                }
            }
        }
    }
}

/// A box to be sorted.
struct Spot {
    id: BoxId,
    parent: BoxId,
    /// The groups around it: the nearest one, and that of its stacking context.
    group: usize,
    context: usize,
    /// Its parent is a flex container or a grid.
    is_item: bool,
    /// Not the box, but its joined borders.
    is_lines: bool,
}

/// Puts each box into the list that it is painted from, in document order, but for the blocks of `root`:
/// those are painted, unless something may have to go below them. `root` is the first group.
fn sort(
    root: Group,
    tree: &BoxTree,
    doc: &Document,
    styled: &StyledTree,
    f: &mut impl FnMut(Step),
) -> Vec<Group> {
    let inlines = Inlines::new(tree, doc, styled);
    let below = |i: usize| styled.get(NodeId::from_index(i)).is_some_and(|s| s.z_index.is_some_and(|z| z < 0));
    let has_below = (0..doc.len()).any(below);
    let b = tree.get(root.id);
    let mut groups = vec![root];
    let mut stack = Vec::new();
    push_children(&mut stack, tree.root(), b, own_style(b, styled), 0, 0);
    // For each of `Inlines::pictures` the last line with it, and its group there.
    let mut opened: Vec<Option<(BoxId, usize)>> = vec![None; inlines.pictures.len()];
    while let Some(Spot { id, parent, mut group, mut context, is_item, is_lines }) = stack.pop() {
        if is_lines {
            match group {
                0 if !has_below => f(Step::Lines(id)),
                _ => groups[group].blocks.push((id, true)),
            }
            continue;
        }
        let b = tree.get(id);
        let style = own_style(b, styled);
        let node = b.style.node();
        let mut inline = match style {
            Some(_) => doc.parent(node).map_or(Inline::NONE, |p| inlines.at(p)),
            None => inlines.at(node),
        };
        while let Some(n) = inline.picture {
            let (of, around) = inlines.pictures[n];
            if b.kind == BoxKind::InlineBox && of == node {
                opened[n] = Some((parent, groups.len()));
            } else if let Some((_, there)) = opened[n].filter(|(line, _)| *line == parent) {
                (group, context) = (there, there);
                break;
            }
            inline = Inline { opacity: around.opacity * inline.opacity, ..around };
        }
        if matches!(b.kind, BoxKind::TextRun | BoxKind::Marker | BoxKind::InlineBox) {
            // shortcut: a translucent inline element is one picture on each line only if it is painted itself, or
            // else its words and boxes show through each other where they overlap; make it one when layout keeps
            // a box for it.
            let item = if b.kind == BoxKind::InlineBox && inline.opacity < 1.0 {
                groups.push(Group::new(id, inline.opacity));
                Item::Group(groups.len() - 1)
            } else {
                Item::Word(id, inline.opacity)
            };
            if inline.is_raised {
                groups[context].raised.push((inline.z.unwrap_or(0), item));
            } else {
                groups[group].inlines.push(item);
            }
            continue;
        }
        if let Some(s) = style {
            let opacity = s.opacity * inline.opacity;
            // That of an inline element around it holds it, too.
            let z = inline.z.or(s.z_index.filter(|_| is_item || s.position != Position::Static));
            let is_transformed = transform_of(b.kind, b.style, styled).is_some();
            let is_context = opacity < 1.0 || s.position == Position::Fixed || z.is_some() || is_transformed;
            let is_raised = is_context || inline.is_raised || s.position != Position::Static;
            if b.kind != BoxKind::InlineBlock && b.level == Level::Block && !is_raised && !is_item {
                match group {
                    0 if !has_below => f(Step::Paint(id, 1.0)),
                    _ => groups[group].blocks.push((id, false)),
                }
            } else {
                let new = groups.len();
                let item = Item::Group(new);
                if is_raised {
                    groups[context].raised.push((z.unwrap_or(0), item));
                } else if b.level == Level::Float {
                    groups[group].floats.push(item);
                } else {
                    groups[group].inlines.push(item);
                }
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
        if b.borders.as_ref().is_some_and(|borders| !borders.lines.is_empty()) {
            stack.push(Spot { id, parent, group, context, is_item, is_lines: true });
        }
        push_children(&mut stack, id, b, style, group, context);
    }
    groups
}

fn push_children(
    stack: &mut Vec<Spot>,
    parent: BoxId,
    b: &LayoutBox,
    style: Option<&ComputedStyle>,
    group: usize,
    context: usize,
) {
    let is_item = style.is_some_and(|s| s.display.holds_items());
    stack.extend(b.children.iter().rev().map(|&id| Spot { id, parent, group, context, is_item, is_lines: false }));
}

/// The style of the element that `b` is the box of. A line, an anonymous block, a word and a marker
/// only have that of the element around them.
pub(crate) fn own_style<'a>(b: &LayoutBox, styled: &'a StyledTree) -> Option<&'a ComputedStyle> {
    match b.kind {
        BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image => styled.get(b.style.node()),
        BoxKind::InlineBox | BoxKind::AnonymousBlock | BoxKind::LineBox | BoxKind::TextRun | BoxKind::Marker => None,
    }
}

/// What the inline elements around something do to it, up to the `picture`.
#[derive(Clone, Copy)]
struct Inline {
    /// The product of their opacities.
    opacity: f32,
    /// One of them is positioned or translucent.
    is_raised: bool,
    /// The `z-index` of the outermost one that is a stacking context.
    // shortcut: the order of those in it is that of the document; make it a group when layout keeps a box for it.
    z: Option<i32>,
    /// The innermost one that is painted and is translucent or in one that is: its parts are groups, which
    /// have what is in it on their lines. An index into `Inlines::pictures`.
    picture: Option<usize>,
}

impl Inline {
    const NONE: Inline = Inline { opacity: 1.0, is_raised: false, z: None, picture: None };
}

/// The inline elements of a page. Layout leaves no box around what is in them.
struct Inlines {
    /// By node index: the node and those around it, up to the first element with a box, which has
    /// its own place in the order. Empty if no element of the page is positioned or translucent.
    of_node: Vec<Inline>,
    /// The elements, and what they and those around them do to their parts.
    pictures: Vec<(NodeId, Inline)>,
}

impl Inlines {
    fn new(tree: &BoxTree, doc: &Document, styled: &StyledTree) -> Inlines {
        let raises = |s: &ComputedStyle| s.opacity < 1.0 || s.position != Position::Static;
        if !(0..doc.len()).any(|i| styled.get(NodeId::from_index(i)).is_some_and(raises)) {
            return Inlines { of_node: Vec::new(), pictures: Vec::new() };
        }
        let mut has_box = vec![false; doc.len()];
        let mut is_painted = vec![false; doc.len()];
        for id in tree.preorder() {
            let b = tree.get(id);
            if own_style(b, styled).is_some() {
                has_box[b.style.node().index()] = true;
            } else if b.kind == BoxKind::InlineBox {
                is_painted[b.style.node().index()] = true;
            }
        }
        let mut of_node = vec![Inline::NONE; doc.len()];
        let mut pictures = Vec::new();
        // A parent comes before its children.
        let mut stack = vec![doc.root()];
        while let Some(node) = stack.pop() {
            if let (false, Some(s)) = (has_box[node.index()], styled.get(node)) {
                let around = doc.parent(node).map_or(Inline::NONE, |p| of_node[p.index()]);
                let z = s.z_index.filter(|_| s.position != Position::Static);
                let mut inline = Inline {
                    opacity: around.opacity * s.opacity,
                    is_raised: around.is_raised || raises(s),
                    z: around.z.or(z).or((s.opacity < 1.0).then_some(0)),
                    picture: around.picture,
                };
                if inline.opacity < 1.0 && is_painted[node.index()] {
                    pictures.push((node, inline));
                    inline = Inline { picture: Some(pictures.len() - 1), ..Inline::NONE };
                }
                of_node[node.index()] = inline;
            }
            let mut child = doc.first_child(node);
            while let Some(c) = child {
                stack.push(c);
                child = doc.next_sibling(c);
            }
        }
        Inlines { of_node, pictures }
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
        walk(&tree, &doc, &styled, &Clips::new(&tree, &doc, &styled), |step| match step {
            Step::Clip(_) => panic!("nothing cuts"),
            Step::Open(opacity) => out.push(format!("({opacity}")),
            Step::Close => out.push(")".to_string()),
            Step::Lines(_) => out.push("lines".to_string()),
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
    fn joined_borders_are_above_the_blocks_of_the_table() {
        let html = "<table id=t><tr id=r><td id=c>one<div id=d></div><p id=f style='float:left'></p>\
                    <div id=p class=r></div></table><div id=e></div>";
        let css = "table{border-collapse:collapse} td{border:1px solid}";
        assert_eq!(order(html, css).replace("? ", ""), "#t #r #c #d lines #e #f one #p");
        // Those of a group of its own are in it.
        assert_eq!(order(html, &format!("{css} #t{{opacity:.5}}")).replace("? ", ""), "#e (0.5 #t #r #c #d lines #f one #p )");
        assert_eq!(order(html, "table{border-collapse:collapse}").contains("lines"), false);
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
        for (block, inline) in [("flex", "inline-flex"), ("grid", "inline-grid")] {
            assert_eq!(order(html, &format!("#f{{display:{block}}}")), "#f #d #a #b one #c two three four");
            assert_eq!(order(html, &format!("#f{{display:{inline}}}")), "#d #f #a #b one #c two three four");
        }
        // What is in an item is not one.
        assert_eq!(order(html, ""), "#f #a #b #c #d one two three four");
    }

    #[test]
    fn order_sets_paint_order_and_abs_children_count_as_zero() {
        let items = "<div id=a style='order:2'></div><div id=p style='order:-5;position:absolute'></div>\
                     <div id=b></div><div id=c style='order:-1'></div>";
        let html = format!("<div id=f style='display:flex'>{items}</div>");
        assert_eq!(order(&html, ""), "#f #c #b #a #p");
        assert_eq!(order(&html, "#a,#b,#c{position:relative}"), "#f #c #p #b #a");
        // `z-index` counts more.
        assert_eq!(order(&html, "#a,#b{z-index:0} #c{z-index:1}"), "#f #p #b #a #c");
        assert_eq!(order(&html, "#a{z-index:-1}"), "#a #f #c #b #p");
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
    fn a_transform_makes_a_stacking_context() {
        // Above the words, and below what is positioned after it.
        let html = |css: &str| {
            let html = "<p id=z class=r></p><div id=a>one<p id=b class=r></p><p id=c class=r></p></div><div id=d></div>two<p id=e class=r></p>";
            order(html, &format!("#a{{{css}}} #b{{z-index:9}} #c{{z-index:-1}}"))
        };
        let own = "#d two #z #a #c one #b #e";
        // Its `z-index` does not count if it is `static`.
        for css in ["transform:translate(0)", "transform:scale(1)", "transform:rotate(9deg)", "transform:translate(0);z-index:9"] {
            assert_eq!(html(css), own, "{css}");
        }
        assert_eq!(html("transform:translate(0);z-index:9;position:relative"), "#d two #z #e #a #c one #b");
        for css in ["transform:none", "transform:translate(5)"] {
            assert_eq!(html(css), "#c #a #d one two #z #e #b", "{css}");
        }
        // That of a flex item does.
        let items = "<div id=f><div id=a></div><div id=b></div></div>";
        assert_eq!(order(items, "#f{display:flex} #a{transform:translate(0);z-index:1} #b{transform:translate(0)}"), "#f #b #a");
        // An inline element has none, but its box has if it floats.
        assert_eq!(order("<b>one</b><b id=a>two</b><i id=i class='b r'></i>three", "b{transform:translate(0)}"), "one two three #i");
        assert_eq!(order("<b id=a>two</b><p id=f style='float:left'></p>one", "b{transform:translate(0);float:left}"), "#f one #a two");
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
    fn boxes_go_by_their_z_index() {
        let boxes = |css: &str| order("<i id=a></i><i id=b></i><i id=c></i><p id=p>one</p><i id=d></i>", &format!("i{{position:absolute}} {css}"));
        assert_eq!(boxes(""), "#p one #a #b #c #d");
        // Those below 0 are below the blocks, and 0 is `auto`.
        assert_eq!(boxes("#a{z-index:2} #b{z-index:1} #c{z-index:0} #d{z-index:-1}"), "#d #p one #c #b #a");
        assert_eq!(boxes("#a{z-index:-1} #b{z-index:-2} #c{z-index:-1}"), "#b #a #c #p one #d");
        assert_eq!(boxes("#a{z-index:2147483647} #d{z-index:-2147483648} #b{z-index:1}"), "#d #p one #c #b #a");
        // It is only for what is positioned.
        assert_eq!(boxes("#a,#p{position:static;z-index:-1}"), "#p one #b #c #d");
    }

    #[test]
    fn a_box_below_its_context_is_over_the_background_of_that() {
        let html = |css: &str| {
            let html = "<div id=e>zero</div><div id=a class=r><i id=b style='position:absolute;z-index:-1'></i><p id=c>one</p></div>";
            order(html, &format!("#a{{{css}}}"))
        };
        assert_eq!(html(""), "#b #e zero #a #c one");
        for css in ["z-index:0", "opacity:.99", "position:fixed"] {
            let got = html(css);
            assert!(got.contains("#a #b #c one"), "{css}: {got}");
        }
        // All that is in a context goes where that goes.
        let nested = "<div id=a class=r style='z-index:1'><p id=b class=r style='z-index:99'></p></div><div id=c class=r style='z-index:2'></div>";
        assert_eq!(order(nested, ""), "#a #b #c");
        assert_eq!(order(nested, "#a{position:static}"), "#a #c #b");
    }

    #[test]
    fn flex_items_have_a_z_index() {
        let html = "<div id=f><p id=a>one</p><p id=b>two<i id=e class=b style='z-index:-9'></i></p><p id=c><i id=d class='b r' style='z-index:9'></i></p></div>";
        for kind in ["flex", "grid"] {
            let css = |css: &str| order(html, &format!("#f{{display:{kind}}} {css}"));
            assert_eq!(css("#a{z-index:1} #b{z-index:-1}"), "#b two #e #f #c #a one #d");
            assert_eq!(css("#c{z-index:0}"), "#f #a one #b two #e #c #d");
            assert_eq!(css("#f{display:block} #a{z-index:1}"), "#f #a #b #c one two #e #d");
        }
    }

    #[test]
    fn inline_elements_with_a_z_index() {
        let html = "one <span class=r style='z-index:-1'>two <b class=r style='z-index:5'>three <i id=a class='b r' style='z-index:7'></i></b></span>                    <span class=r><b class=r style='z-index:-2'>four</b></span><p id=p></p>";
        assert_eq!(order(html, ""), "four two three #a #p one");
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
    fn inline_boxes_go_with_the_words() {
        // In document order, line by line, over what is before them.
        let css = "b{background:red}";
        let html = "<p id=p>one <b id=a>two <b id=b>three<br>four</b> <i id=i class=b>five</i></b> six</p><p id=q></p>";
        assert_eq!(order(html, css), "#p #q one #a two #b three #a #b four #i five six");
        let html = |a: &str| order(&format!("<b id=a>one <b id=b>two</b></b><p id=p></p>three"), &format!("{css} #a{{{a}}}"));
        assert_eq!(html("position:relative"), "#p three #a one #b two");
        assert_eq!(html("position:relative;z-index:-1"), "#a one #b two #p three");
        // It is one picture.
        assert_eq!(html("opacity:.5"), "#p three (0.5 #a one #b two )");
        assert_eq!(html("opacity:0"), "#p three (0 #a one #b two )");
        // Floats are below it.
        assert_eq!(order("<b id=a>one <i id=f style='float:left'>two</i></b>", css), "#f two #a one");
    }

    #[test]
    fn a_translucent_inline_box_is_one_picture_on_each_line() {
        let order = |html: &str| order(html, "u{background:red} .o{opacity:.5}");
        assert_eq!(order("<u id=a class=o>one<br>two</u> three"), "three (0.5 #a one ) (0.5 #a two )");
        // One in another, with and without a background of its own.
        let nested = "<u id=a class=o>one <u id=b class=o>two <b class=o>three</b></u> four</u>";
        assert_eq!(order(nested), "(0.5 #a one four (0.5 #b two three*0.5 ) )");
        assert_eq!(order("<b class=o>one <u id=a>two</u> <u id=b class=o>three</u></b>"), "one*0.5 (0.5 #a two ) (0.25 #b three )");
        // It is a stacking context.
        let raised = "<u id=a class=o>one <b class=r>two</b> three <i id=i class='b r' style='z-index:-1'>x</i></u> four";
        assert_eq!(order(raised), "four (0.5 #a #i x one three two )");
        // The line goes on after a box with lines of its own, and floats are in it.
        let boxes = "<u id=a class=o>one <i id=i class=b>x<br><u id=b class=o>y</u></i> <i id=f style='float:left'>z</i>two</u>";
        assert_eq!(order(boxes), "(0.5 #a #f z one #i x two (0.5 #b y ) )");
        // A block that splits it is in no line.
        let split = "<u id=a class=o>one<div id=d>two</div>three</u>";
        assert_eq!(order(split), "(0.5 #a one ) (0.5 #d two ) (0.5 #a three )");
        let split = "<u class=o id=a>one<u class=o id=b>two<p id=d class=o>three</p></u></u>";
        assert_eq!(order(split), "(0.5 #a one (0.5 #b two ) ) (0.125 #d three )");
    }

    #[test]
    fn relative_inline_elements_are_raised_with_their_content() {
        let html = "one <span class=r>two <i id=a class=b>three</i> <b>four</b></span> five<p id=p class=r></p>";
        assert_eq!(order(html, ""), "one five two #a three four #p");
    }
}
