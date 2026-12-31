// Ported from starfish-rs crates/layout/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! starfish-layout — flow, float, flex and positioned layout over a styled DOM.
//!
//! Given a [`Document`], a [`StyledTree`] and a [`Viewport`], [`layout`] builds a [`BoxTree`] and
//! computes absolute geometry for every box.

mod absolute;
mod block;
mod boxtree;
mod dimensions;
mod flex;
mod float;
mod grid;
pub mod inline;
mod intrinsic;
mod linebreak;
mod margins;
mod measure;
mod replaced;
mod sizes;
mod table;
mod text;

use std::collections::BTreeSet;

use starfish_dom::{Document, NodeKind};
use starfish_style::{ComputedStyle, Display, StyledTree};

use absolute::{layout_absolutes, move_relative};
use block::{Given, layout_block};
use float::FloatContext;

pub use boxtree::{
    BoxId, BoxKind, BoxStyleRef, BoxTree, CellBorders, LayoutBox, Level, Line, TablePart,
    marker_symbol, transform_of,
};
pub use dimensions::{Dimensions, EdgeSizes, Rect};
pub use measure::{DefaultMeasurer, FontQuery, LineMetrics, TextMeasurer};
pub use replaced::{ViewBox, view_box};
pub use starfish_dom::NodeId;

/// First element child of the document root (typically `<html>`).
fn root_element(doc: &Document) -> Option<NodeId> {
    doc.children(doc.root())
        .into_iter()
        .find(|id| matches!(doc.kind(*id), NodeKind::Element(_)))
}

/// The initial containing block: that of `position: fixed` boxes, and of absolute ones without a
/// positioned ancestor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
}

impl Viewport {
    /// 3 / 4 as high as wide, as in starfish-rs.
    pub fn from_width(width: f32) -> Viewport {
        Viewport {
            width,
            height: width * 0.75,
        }
    }
}

/// The natural sizes in px of the decoded images, by the index of their `<img>`. An `<img>` without
/// a size is broken.
#[derive(Debug, Clone, Default)]
pub struct ImageSizes {
    sizes: Vec<Option<(f32, f32)>>,
}

impl ImageSizes {
    pub fn new() -> ImageSizes {
        ImageSizes::default()
    }

    pub fn set(&mut self, node: NodeId, width: f32, height: f32) {
        if self.sizes.len() <= node.index() {
            self.sizes.resize(node.index() + 1, None);
        }
        self.sizes[node.index()] = Some((width, height));
    }

    pub fn get(&self, node: NodeId) -> Option<(f32, f32)> {
        *self.sizes.get(node.index())?
    }
}

/// What layout reads and does not change.
pub(crate) struct Cx<'a, M: TextMeasurer> {
    pub doc: &'a Document,
    pub styled: &'a StyledTree,
    pub images: &'a ImageSizes,
    pub viewport: Viewport,
    pub m: &'a M,
    /// A copy of `BoxTree::holders`.
    pub holders: &'a BTreeSet<usize>,
}

fn shown_root(doc: &Document, styled: &StyledTree) -> Option<NodeId> {
    root_element(doc).filter(|n| styled.get(*n).is_none_or(|s| s.display != Display::None))
}

/// Calls `f` with the style of each box that is in a line or has lines, and with the text in it: all that `layout` will
/// measure with a font. A soft hyphen in it can become a `\u{2010}`.
pub fn for_texts(doc: &Document, styled: &StyledTree, mut f: impl FnMut(&ComputedStyle, &str)) {
    let Some(root) = shown_root(doc, styled) else { return };
    let tree = boxtree::build_box_tree(doc, styled, root);
    for b in tree.preorder().into_iter().map(|id| tree.get(id)) {
        if b.is_inline_level() || b.text.is_some() || b.children.iter().any(|c| tree.get(*c).is_inline_level()) {
            f(&boxtree::style_of(styled, b.style), b.text.as_deref().unwrap_or(""));
        }
    }
}

/// Build the box tree and lay it out in the initial containing block, whose top left is `(0, 0)`.
/// Without a root element, or one that is shown, the tree is a single box `Anonymous(doc.root())`
/// of size 0.
pub fn layout<M: TextMeasurer>(
    doc: &Document,
    styled: &StyledTree,
    viewport: Viewport,
    images: &ImageSizes,
    measurer: &M,
) -> BoxTree {
    let Some(root_el) = shown_root(doc, styled) else {
        let style = BoxStyleRef::Anonymous(doc.root());
        return BoxTree::with_root(LayoutBox::new(BoxKind::BlockContainer, style));
    };

    let mut tree = boxtree::build_box_tree(doc, styled, root_el);
    let cx = Cx {
        doc,
        styled,
        images,
        viewport,
        m: measurer,
        holders: &tree.holders.clone(),
    };
    table::collapse_borders(&mut tree, &cx);
    let mut initial_cb = Dimensions::default();
    initial_cb.content.width = viewport.width;
    let root = tree.root();
    let given = Given {
        cb_height: Some(viewport.height),
        ..Given::default()
    };
    layout_block(
        &mut tree,
        root,
        initial_cb,
        given,
        &mut FloatContext::default(),
        &cx,
    );
    move_relative(&mut tree, root, viewport.width, given.cb_height, styled);
    // Its `transform` does not take the end of the flow along.
    let root_box = tree.get(root).dimensions.margin_box();
    layout_absolutes(&mut tree, &cx);
    tree.page_height = boxtree::page_bottom(&tree, styled, root_box);
    tree
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{MeasureKey, Measured, Pass, measure};
    use crate::intrinsic::content_widths;
    use starfish_css::parse_stylesheet;
    use starfish_html::parse;
    use starfish_style::style_tree;

    /// With no images, in a viewport this wide.
    fn layout<M: TextMeasurer>(doc: &Document, t: &StyledTree, width: f32, m: &M) -> BoxTree {
        super::layout(doc, t, Viewport::from_width(width), &ImageSizes::new(), m)
    }

    fn build(html: &str, css: &str) -> (Document, StyledTree) {
        let doc = parse(&format!("<!DOCTYPE html>{html}"));
        let tree = style_tree(&doc, &[parse_stylesheet(css)]);
        (doc, tree)
    }

    fn by_id<'a>(t: &'a BoxTree, doc: &Document, id: &str) -> &'a LayoutBox {
        let found = t.preorder().into_iter().find(|b| {
            let b = t.get(*b);
            b.kind != BoxKind::LineBox && doc.get_attribute(b.style.node(), "id") == Some(id)
        });
        t.get(found.expect("a box with that id"))
    }

    fn kids<'a>(t: &'a BoxTree, b: &LayoutBox) -> Vec<&'a LayoutBox> {
        b.children.iter().map(|c| t.get(*c)).collect()
    }

    fn find(doc: &Document, tag: &str) -> NodeId {
        (0..doc.len())
            .map(NodeId::from_index)
            .find(|n| doc.tag_name(*n) == Some(tag))
            .expect("an element with that tag")
    }

    #[test]
    fn two_divs_stack_y() {
        // No margins to keep arithmetic clean.
        let (doc, t) = build(
            "<html><body><div id='a'>x</div><div id='b'>y</div></body></html>",
            "body{margin:0} div{margin:0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        let b = by_id(&root, &doc, "b");
        assert_eq!(
            b.dimensions.content.y,
            a.dimensions.margin_box().y + a.dimensions.margin_box().height
        );
    }

    #[test]
    fn stacking_collapses_margins() {
        // 31d09d3 added the two margins (`stacking_adds_margins`).
        let (doc, t) = build(
            "<html><body><div id='a'>x</div><div id='b'>y</div></body></html>",
            "body{margin:0} div{margin:10px 0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        let b = by_id(&root, &doc, "b");
        let expected = a.dimensions.margin_box().y + a.dimensions.margin_box().height;
        assert_eq!(b.dimensions.content.y, expected);
    }

    #[test]
    fn nested_child_offset_by_parent_padding() {
        let (doc, t) = build(
            "<html><body><div id='outer'><div id='inner'>x</div></div></body></html>",
            "body{margin:0} #outer{margin:0;padding:20px;border:0} #inner{margin:0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let outer = by_id(&root, &doc, "outer");
        let inner = by_id(&root, &doc, "inner");
        // outer's own content origin is pushed in by its padding (body x=0).
        assert_eq!(outer.dimensions.content.x, 20.0);
        assert_eq!(outer.dimensions.content.y, 20.0);
        // inner (no margin/border/padding) sits at outer's content origin,
        // i.e. offset from outer's border-box by outer's padding-left/top.
        assert_eq!(inner.dimensions.content.x, outer.dimensions.content.x);
        assert_eq!(inner.dimensions.content.y, outer.dimensions.content.y);
        assert_eq!(
            inner.dimensions.content.x,
            outer.dimensions.border_box().x + outer.dimensions.padding.left
        );
    }

    #[test]
    fn auto_width_fills_minus_body_margin() {
        let (doc, t) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "div{margin:0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        // body has UA margin 8px each side.
        let body = root.get(root.box_for(find(&doc, "body")).unwrap());
        assert_eq!(body.dimensions.content.width, 800.0 - 16.0);
        let a = by_id(&root, &doc, "a");
        assert_eq!(a.dimensions.content.width, 800.0 - 16.0);
    }

    #[test]
    fn percent_width() {
        let (doc, t) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "body{margin:0} #a{width:50%;margin:0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        assert_eq!(a.dimensions.content.width, 400.0);
    }

    #[test]
    fn fixed_width_padding_border_right_margin_absorbs() {
        let (doc, t) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "body{margin:0} #a{width:200px;padding:10px;border:5px solid black;margin:0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        assert_eq!(a.dimensions.content.width, 200.0);
        assert_eq!(a.dimensions.padding.left, 10.0);
        assert_eq!(a.dimensions.border.left, 5.0);
        // right margin absorbs underflow = 800 - (200+20+10) = 570
        assert_eq!(a.dimensions.margin.right, 570.0);
        assert_eq!(a.dimensions.margin.left, 0.0);
    }

    #[test]
    fn auto_margin_centers() {
        let (doc, t) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "body{margin:0;width:300px} #a{width:100px;margin:0 auto}",
        );
        let root = layout(&doc, &t, 300.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        assert_eq!(a.dimensions.content.width, 100.0);
        assert_eq!(a.dimensions.margin.left, 100.0);
        assert_eq!(a.dimensions.margin.right, 100.0);
    }

    #[test]
    fn auto_height_sums_children() {
        let (doc, t) = build(
            "<html><body id='bd'><div id='a'>x</div><div id='b'>y</div></body></html>",
            "body{margin:0} div{margin:0;height:50px}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let bd = by_id(&root, &doc, "bd");
        assert_eq!(bd.dimensions.content.height, 100.0);
    }

    #[test]
    fn explicit_height_overrides() {
        let (doc, t) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "body{margin:0} #a{height:120px;margin:0}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        assert_eq!(a.dimensions.content.height, 120.0);
    }

    #[test]
    fn mixed_children_wrap_anonymous() {
        let (doc, t) = build(
            "<html><body><div id='d'><p>a</p>text<p>b</p></div></body></html>",
            "",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let d = by_id(&root, &doc, "d");
        let kinds: Vec<BoxKind> = kids(&root, d).iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            vec![
                BoxKind::BlockContainer,
                BoxKind::AnonymousBlock,
                BoxKind::BlockContainer
            ]
        );
        // anonymous block wraps a TextRun (flowed into a LineBox after layout)
        let anon = kids(&root, d)[1];
        assert_eq!(kids(&root, anon)[0].kind, BoxKind::LineBox);
    }

    #[test]
    fn display_none_removed() {
        let (doc, t) = build(
            "<html><body><div id='d'><p class='hidden'>x</p><p id='y'>y</p></div></body></html>",
            ".hidden{display:none}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let d = by_id(&root, &doc, "d");
        // only one block child (the visible <p>)
        let blocks = kids(&root, d);
        assert_eq!(blocks.len(), 1);
        assert_eq!(doc.get_attribute(blocks[0].style.node(), "id"), Some("y"));
    }

    #[test]
    fn whitespace_only_between_blocks_dropped() {
        let (doc, t) = build(
            "<html><body><div id='d'><p>a</p>   <p>b</p></div></body></html>",
            "",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let d = by_id(&root, &doc, "d");
        // no anonymous block: only the two <p> blocks.
        let kinds: Vec<BoxKind> = kids(&root, d).iter().map(|c| c.kind).collect();
        assert_eq!(
            kinds,
            vec![BoxKind::BlockContainer, BoxKind::BlockContainer]
        );
    }

    #[test]
    fn nested_percent_width() {
        // outer width:400, inner width:50% → 200 (resolved against outer's 400).
        let (doc, t) = build(
            "<html><body><div id='outer'><div id='inner'>x</div></div></body></html>",
            "body{margin:0} #outer{margin:0;width:400px} #inner{margin:0;width:50%}",
        );
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let outer = by_id(&root, &doc, "outer");
        let inner = by_id(&root, &doc, "inner");
        assert_eq!(outer.dimensions.content.width, 400.0);
        assert_eq!(inner.dimensions.content.width, 200.0);
    }

    #[test]
    fn over_constrained_auto_margins_no_panic() {
        // Explicit width that exactly fills the CB leaves zero slack; both auto
        // margins resolve to 0 (and one-auto likewise). No panic, sane values.
        let (doc, t) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "body{margin:0;width:200px} #a{width:200px;margin:0 auto}",
        );
        let root = layout(&doc, &t, 200.0, &DefaultMeasurer);
        let a = by_id(&root, &doc, "a");
        assert_eq!(a.dimensions.content.width, 200.0);
        assert_eq!(a.dimensions.margin.left, 0.0);
        assert_eq!(a.dimensions.margin.right, 0.0);

        // One auto margin with no slack → that margin is 0.
        let (doc2, t2) = build(
            "<html><body><div id='a'>x</div></body></html>",
            "body{margin:0;width:200px} #a{width:200px;margin-left:auto;margin-right:0}",
        );
        let root2 = layout(&doc2, &t2, 200.0, &DefaultMeasurer);
        let a2 = by_id(&root2, &doc2, "a");
        assert_eq!(a2.dimensions.content.width, 200.0);
        assert_eq!(a2.dimensions.margin.left, 0.0);
        assert_eq!(a2.dimensions.margin.right, 0.0);
    }

    #[test]
    fn one_auto_margin_takes_what_is_left() {
        for (css, left, right) in [
            ("width:100px;margin:0 20px 0 auto", 180.0, 20.0),
            ("width:100px;margin:0 auto 0 20px", 20.0, 180.0),
            // Too wide: `auto` is 0, and the right margin takes the overflow.
            ("width:400px;margin:0 20px 0 auto", 0.0, -100.0),
            ("width:400px;margin:0 auto", 0.0, -100.0),
        ] {
            let (doc, t) = build(
                "<div id='a'>x</div>",
                &format!("body{{margin:0}} #a{{{css}}}"),
            );
            let tree = layout(&doc, &t, 300.0, &DefaultMeasurer);
            let d = by_id(&tree, &doc, "a").dimensions;
            assert_eq!((d.margin.left, d.margin.right), (left, right), "{css}");
        }
    }

    #[test]
    fn smoke_page_has_height_and_ordering() {
        let html = "<html><body>\
            <h1 id='h'>Hello</h1>\
            <p id='p'>some words here that may wrap onto lines</p>\
            <div><p>nested</p></div>\
            </body></html>";
        let (doc, t) = build(html, "body{margin:0}");
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        assert!(root.get(root.root()).dimensions.border_box().height > 0.0);
        let h = by_id(&root, &doc, "h");
        let p = by_id(&root, &doc, "p");
        // heading sits above paragraph.
        assert!(h.dimensions.content.y < p.dimensions.content.y);
        // page height equals root border-box height.
        assert_eq!(
            root.get(root.root()).dimensions.border_box().height,
            root.get(root.root()).dimensions.content.height
        );
    }

    #[test]
    fn empty_document_returns_zero_box() {
        let doc = parse("");
        let t = style_tree(&doc, &[]);
        let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
        // parse("") still yields an html skeleton; ensure no panic and a block.
        assert_eq!(root.get(root.root()).kind, BoxKind::BlockContainer);
    }

    /// The numbers are those of Chrome (starfish-rs `margins.rs`, without the
    /// `overflow: hidden` block; M1 has neither that nor `style` attributes).
    #[test]
    fn margins_meet() {
        // Siblings, and the first and last child with the parents.
        assert_eq!(
            tops(
                "",
                "<div id=a><div id=b><p id=c>x</p></div></div><p id=d>x</p>"
            ),
            [(16.0, 10.0), (16.0, 10.0), (16.0, 10.0), (42.0, 10.0)]
        );
        // Padding and a height keep them apart.
        assert_eq!(
            tops(
                "#a{padding:1px 0} #b{height:20px}",
                "<div id=a><p>x</p></div><div id=b><p>x</p></div><p id=c>x</p>",
            ),
            [(8.0, 44.0), (68.0, 20.0), (104.0, 10.0)]
        );
        // Negative ones add to the largest; an empty block lets them through.
        assert_eq!(
            tops(
                "#a{margin:20px 0 -10px} #b{margin:-5px 0 30px} #c{margin:40px 0 50px}",
                "<div id=a>x</div><div id=b>x</div><div id=c></div><p id=d>x</p>",
            ),
            [(20.0, 10.0), (20.0, 10.0), (70.0, 0.0), (80.0, 10.0)]
        );
    }

    #[test]
    fn an_empty_block_has_no_height_with_a_negative_margin() {
        assert_eq!(
            tops(
                "#a,#c{height:10px} #b{margin-top:-4px}",
                "<div id=a></div><div id=b></div><div id=c></div>",
            ),
            [(8.0, 10.0), (14.0, 0.0), (14.0, 10.0)]
        );
    }

    #[test]
    fn the_margins_of_an_empty_block_meet_unless_something_is_under_it() {
        let html = "<div id=a><div id=b></div></div><p id=c>x</p>";
        for (css, want) in [
            ("height:0", [(30.0, 0.0), (30.0, 0.0), (30.0, 10.0)]),
            (
                "border-style:solid;border-width:0 0 5px",
                [(20.0, 5.0), (20.0, 5.0), (55.0, 10.0)],
            ),
            (
                "padding-bottom:5px",
                [(20.0, 5.0), (20.0, 5.0), (55.0, 10.0)],
            ),
        ] {
            let css = format!("#b{{margin:20px 0 30px;{css}}}");
            assert_eq!(tops(&css, html), want, "{css}");
        }
    }

    #[test]
    fn what_is_under_the_last_child_keeps_its_margin_inside() {
        let html = "<div id=a><p id=b>x</p></div><div id=c>x</div>";
        for (css, want) in [
            (
                "border-style:solid;border-width:0 0 5px",
                [(16.0, 31.0), (16.0, 10.0), (47.0, 10.0)],
            ),
            (
                "padding-bottom:5px",
                [(16.0, 31.0), (16.0, 10.0), (47.0, 10.0)],
            ),
            ("height:12px", [(16.0, 12.0), (16.0, 10.0), (28.0, 10.0)]),
        ] {
            assert_eq!(tops(&format!("#a{{{css}}}"), html), want, "{css}");
        }
    }

    #[test]
    fn percentage_margins_are_of_the_width_of_the_parent() {
        assert_eq!(
            tops(
                "#a{width:100px} #b{margin-top:50%}",
                "<div id=a><div id=b>x</div></div>"
            ),
            [(50.0, 10.0), (50.0, 10.0)]
        );
    }

    #[test]
    fn borders_and_inline_text_part_margins() {
        // The empty span makes no line, so its anonymous block lets margins by.
        assert_eq!(
            tops(
                "#a{border:2px solid red}",
                "<div id=a><p>x</p></div><div id=b>text<p>x</p></div>\
                 <div id=c><span></span><p id=d>x</p></div>",
            ),
            [(8.0, 46.0), (54.0, 36.0), (106.0, 10.0), (106.0, 10.0)]
        );
    }

    /// The top and height of the border boxes of `#a`, `#b`, … in `html`, in a
    /// window 800 px wide with 10 px lines.
    fn tops(css: &str, html: &str) -> Vec<(f32, f32)> {
        let (doc, t) = build(
            &format!("<!DOCTYPE html><body>{html}"),
            &format!("body{{margin:8px;font-size:10px;line-height:10px}} p{{margin:16px 0}} {css}"),
        );
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let boxes = ["a", "b", "c", "d"]
            .into_iter()
            .filter(|id| html.contains(&format!("id={id}>")));
        boxes
            .map(|id| by_id(&tree, &doc, id).dimensions.border_box())
            .map(|r| (r.y, r.height))
            .collect()
    }

    /// The whole-pixel metrics of DejaVu Sans at the demo's two sizes.
    struct DemoMeasurer;
    impl TextMeasurer for DemoMeasurer {
        fn measure(&self, text: &str, font: &FontQuery) -> f32 {
            DefaultMeasurer.measure(text, font)
        }
        fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
            let (ascent, descent) = match font.size {
                16.0 => (15.0, 4.0),
                28.0 => (26.0, 7.0),
                size => panic!("no metrics for {size}px"),
            };
            LineMetrics {
                ascent,
                descent,
                line_gap: 0.0,
                x_height: 0.0,
            }
        }
    }

    // A copy of starfish-rs docs/examples/demo.html.
    const DEMO: &str = r#"<!DOCTYPE html>
<html>
<head>
<style>
  body { margin: 16px; background-color: #f0f4f8; font-family: sans; }
  h1 { color: #1a3d6d; font-size: 28px; font-weight: normal; }
  .card {
    background-color: #ffffff;
    border: 4px solid #e07b39;
    padding: 12px;
    margin: 10px 0;
    width: 60%;
  }
  .tag { color: #2e8b57; }
  p { color: #333333; font-size: 16px; }
</style>
</head>
<body>
  <h1>starfish-rs</h1>
  <div class="card">
    <p>A from-scratch <span class="tag">Rust</span> web engine.</p>
    <p>HTML, CSS, style, layout and paint — rendered to PNG.</p>
  </div>
  <p>The quick brown fox jumps over the lazy dog.</p>
</body>
</html>
"#;

    #[test]
    fn demo_page() {
        let css = DEMO
            .split("<style>")
            .nth(1)
            .unwrap()
            .split("</style>")
            .next()
            .unwrap();
        let (doc, t) = build(DEMO, css);
        let tree = layout(&doc, &t, 800.0, &DemoMeasurer);
        // Each length is cut to 1/64 px, and three of them add up here.
        let near = |got: f32, want: f32| assert!((got - want).abs() < 0.05, "{got} != {want}");
        let boxed = |tag: &str| tree.get(tree.box_for(find(&doc, tag)).unwrap());

        let h1 = boxed("h1");
        near(h1.dimensions.border_box().y, 18.76);
        near(h1.dimensions.border_box().height, 33.0);
        near(tree.get(h1.children[0]).baseline, 26.0);

        let card = boxed("div");
        let r = card.dimensions.border_box();
        near(r.x, 16.0);
        near(r.y, 70.52);
        near(r.width, 492.8);
        near(r.height, 118.0);

        // The three paragraphs: 16 px margins, 19 px lines.
        let body = boxed("body");
        let p: Vec<&LayoutBox> = [kids(&tree, card), kids(&tree, body)[2..].to_vec()].concat();
        assert_eq!(p.len(), 3);
        for (p, y) in p.iter().zip([102.52, 137.52, 204.52]) {
            near(p.dimensions.border_box().y, y);
            near(p.dimensions.border_box().height, 19.0);
        }
        near(tree.page_height(), 239.52);
    }

    #[test]
    fn no_root_element_gives_a_zero_box() {
        let doc = Document::new();
        let tree = layout(&doc, &style_tree(&doc, &[]), 800.0, &DefaultMeasurer);
        assert_eq!(tree.len(), 1);
        let root = tree.get(tree.root());
        assert_eq!(root.style, BoxStyleRef::Anonymous(doc.root()));
        assert_eq!(root.dimensions, Dimensions::default());
        assert_eq!(tree.page_height(), 0.0);
        // Nor does one that is not shown have a size.
        let (doc, t) = build("<p>x", "* { display: none; height: 114px; margin: -82px }");
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        assert_eq!((tree.len(), tree.page_height()), (1, 0.0));
    }

    #[test]
    fn deep_nesting_does_not_run_out_of_stack() {
        for tag in ["div", "span"] {
            let html = format!("<body>{}x", format!("<{tag}>").repeat(600));
            let (doc, t) = build(&html, "body{margin:0;font-size:10px}");
            let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
            assert_eq!(tree.page_height(), 12.0);
        }
    }

    #[test]
    fn huge_and_negative_values_end() {
        // Every one of them is a value style lets through.
        let (doc, t) = build(
            &format!(
                "<body>{}a b <span>c</span> d{}<p>x y</p>",
                "<div>".repeat(9),
                "</div>".repeat(9)
            ),
            "div{font-size:1000000000px;width:1000000000%;margin:1000000000%;padding:-3px}
             p{width:-50px;padding:-20px;border-width:-9px;font-size:-4px;height:-7px}",
        );
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let runs = tree.preorder().into_iter();
        let runs = runs.filter(|b| tree.get(*b).kind == BoxKind::TextRun);
        assert_eq!(runs.count(), 6);
        assert!(!tree.page_height().is_finite());
        let tree = layout(&doc, &t, f32::NAN, &DefaultMeasurer);
        assert!(tree.len() > 6);
    }

    /// What `layout` needs for a page of its own.
    fn built(html: &str, css: &str) -> (Document, StyledTree, BoxTree) {
        let (doc, t) = build(html, css);
        let tree = boxtree::build_box_tree(&doc, &t, root_element(&doc).unwrap());
        (doc, t, tree)
    }

    const VIEWPORT: Viewport = Viewport {
        width: 400.0,
        height: 300.0,
    };

    /// The tree of `html` without `Memo`s, after `f` has worked on `#a` with the box tree as built.
    fn on_a<R>(
        html: &str,
        css: &str,
        f: impl Fn(&mut BoxTree, BoxId, &Cx<DefaultMeasurer>) -> R,
    ) -> (R, BoxTree) {
        let (doc, styled, mut tree) = built(html, css);
        let a = |b: &BoxId| doc.get_attribute(tree.get(*b).style.node(), "id") == Some("a");
        let a = tree.preorder().into_iter().find(a).expect("#a");
        let images = ImageSizes::new();
        let cx = Cx {
            doc: &doc,
            styled: &styled,
            images: &images,
            viewport: VIEWPORT,
            m: &DefaultMeasurer,
            holders: &tree.holders.clone(),
        };
        (f(&mut tree, a, &cx), tree)
    }

    /// One of each kind of box, with a height that depends on the width.
    const MIXED: &str = "<div id=a><p>aa bb cc dd</p><b>aa <i>bb</i><img src=x>\
        <span>cc dd ee ff</span></b> <u>aa</u><nav><p>aa bb</p>cc dd<img src=x></nav>\
        <ul><li>aa<li><p>bb</p></ul><address>aa <s>bb</s></address>\
        <section>aa<p>bb</p><s>cc</s><b>dd <i>ee</i></b> ff</section></div>";
    const MIXED_CSS: &str = "div,p,ul{margin:0} p{margin:5px 0} span{display:inline-block}
        nav{display:flex} u{float:left;width:30px} address{position:relative;top:3px}
        section{display:grid;grid-template-columns:auto 1fr;grid-auto-rows:1fr;height:50px}
        s{position:absolute} #a{font-size:10px;line-height:10px;padding:7px 0}";

    fn boxes(tree: &BoxTree) -> Vec<String> {
        tree.preorder()
            .into_iter()
            .map(|b| format!("{:?}", tree.get(b)))
            .collect()
    }

    fn shape(tree: &BoxTree) -> Vec<String> {
        let of = |b: BoxId| {
            let b = tree.get(b);
            format!("{:?} {:?} {:?} {:?}", b.kind, b.level, b.text, b.children)
        };
        tree.preorder().into_iter().map(of).collect()
    }

    /// A cell gives its content a height for percentages without having it itself.
    #[test]
    fn a_basis_is_what_percentages_are_of_and_no_height() {
        let heights = |css: &str, basis: Option<f32>| {
            let html = "<div id=a><p></p></div>";
            let css = format!("p{{margin:0;height:50%}} {css}");
            let (_, tree) = on_a(html, &css, |tree, a, cx| {
                let mut cb = Dimensions::default();
                cb.content.width = 100.0;
                let given = Given {
                    basis,
                    ..Given::default()
                };
                layout_block(tree, a, cb, given, &mut FloatContext::default(), cx);
            });
            let a = tree.preorder().into_iter().find(|b| {
                tree.get(*b).children.len() == 1 && {
                    let child = tree.get(tree.get(*b).children[0]);
                    child.kind == BoxKind::BlockContainer && child.children.is_empty()
                }
            });
            let a = tree.get(a.unwrap());
            [a, tree.get(a.children[0])].map(|b| b.dimensions.content.height)
        };
        assert_eq!(heights("", None), [0.0, 0.0]);
        assert_eq!(heights("", Some(80.0)), [40.0, 40.0]);
        assert_eq!(heights("#a{height:60px}", None), [60.0, 30.0]);
        assert_eq!(heights("#a{height:60px}", Some(80.0)), [60.0, 40.0]);
    }

    /// Whatever is measured is what `Place` gives then, and nothing of the measuring is left,
    /// neither before `Place` nor after it. Returns what `#a` measures.
    fn check_measure(html: &str, css: &str, width: f32, cb_height: Option<f32>) -> Measured {
        let cb_width = 2.0 * width;
        let key = MeasureKey {
            pass: Pass::Measure,
            width,
            cb_width,
            cb_height,
        };
        let place = |tree: &mut BoxTree, a: BoxId, cx: &Cx<DefaultMeasurer>| {
            let mut cb = Dimensions::default();
            cb.content.width = cb_width;
            let given = Given {
                width: Some(width),
                cb_height,
                ..Given::default()
            };
            let laid = layout_block(tree, a, cb, given, &mut FloatContext::default(), cx);
            layout_absolutes(tree, cx);
            Measured {
                height: tree.get(a).dimensions.content.height,
                first: laid.first,
            }
        };
        let (placed, untouched) = on_a(html, css, place);
        let (measured, after) = on_a(html, css, |tree, a, cx| {
            let before = (shape(tree), tree.len());
            measure(
                tree,
                a,
                MeasureKey {
                    width: width / 3.0,
                    ..key
                },
                cx,
            );
            let measured = measure(tree, a, key, cx);
            assert_eq!((shape(tree), tree.len()), before, "{html}");
            place(tree, a, cx);
            measured
        });
        assert_eq!(measured, placed, "{html}");
        assert_eq!(boxes(&after), boxes(&untouched), "{html}");
        measured
    }

    #[test]
    fn measuring_leaves_the_tree_as_it_was() {
        let wide = check_measure(MIXED, MIXED_CSS, 60.0, None);
        let narrow = check_measure(MIXED, MIXED_CSS, 30.0, None);
        assert_eq!(wide.first, Some(7.0 + 5.0 + 8.0));
        assert!(narrow.height > wide.height);
    }

    /// A tree of boxes of all kinds, which `n` decides.
    fn random_page(n: &mut u32, depth: u32) -> String {
        let mut pick = |of: &[&str]| {
            *n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            of[(*n >> 16) as usize % of.len()].to_string()
        };
        let kinds = ["a", "b", "c", "d", "e", "f", "g"];
        let classes = [
            &kinds,
            &["h", "i", "j", "k", "", "", ""],
            &["l", "m", "n", "", "", "", ""],
        ];
        let classes = classes.map(|c| pick(c)).join(" ");
        let mut inside = pick(&["aa ", "bb cc", "", "", "<img src=x>"]);
        if depth > 0 {
            for _ in 0..pick(&["1", "2", "3"]).parse::<u32>().unwrap() {
                inside += &random_page(n, depth - 1);
                inside += if *n % 3 == 0 { " dd ee" } else { " " };
            }
        }
        format!("<div class='{classes}'>{inside}</div>")
    }

    #[test]
    fn random_pages_measure_as_they_are_placed() {
        // Items do not stretch: the baseline of one can depend on its height, which is not known
        // yet when it is measured.
        let css = "div{font-size:10px;line-height:12px;align-items:flex-start} .b{display:DISPLAY} .c{display:inline-block}
            .d{float:left} .e{display:inline-flex;margin:3px} .f{position:absolute} .g{display:inline}
            .h{height:40px} .i{height:50%} .j{min-height:30px;padding:2%} .k{max-height:20px;margin:9px 0}
            .l{width:70px} .m{max-width:50px;box-sizing:border-box} .n{position:relative;top:5px}";
        let mut n = 1;
        for i in 0..400 {
            let css = &css.replace("DISPLAY", ["flex", "grid;grid-template-columns:auto 1fr"][i % 2]);
            let html = format!("<div id=a>{}</div>", random_page(&mut n, 4));
            check_measure(&html, css, 90.0, Some(80.0));
            let (doc, t) = build(&html, css);
            assert_placed_once(&layout(&doc, &t, 90.0, &DefaultMeasurer));
        }
    }

    #[test]
    fn a_measure_ignores_or_heeds_the_height() {
        let html = "<div id=a><p>x</p></div>";
        for (css, own, content) in [
            ("", 10.0, 10.0),
            ("#a{height:50px}", 50.0, 10.0),
            ("#a{height:50%}", 100.0, 10.0),
            ("#a{height:50px;max-height:30px}", 30.0, 10.0),
            ("#a{min-height:25px}", 25.0, 10.0),
            ("#a{max-height:4px}", 4.0, 10.0),
            (
                "#a{min-height:10%;padding:3px;box-sizing:border-box}",
                14.0,
                10.0,
            ),
            // Its children get `Measure`, but the height they see is not known.
            ("p{height:50px}", 50.0, 50.0),
            ("#a{height:80px} p{height:50%}", 80.0, 10.0),
        ] {
            let css = format!("p{{margin:0;font-size:10px;line-height:10px}} {css}");
            let ((), _) = on_a(html, &css, |tree, a, cx| {
                let mut of = |pass: Pass, cb_height: Option<f32>| {
                    measure(
                        tree,
                        a,
                        MeasureKey {
                            pass,
                            width: 60.0,
                            cb_width: 60.0,
                            cb_height,
                        },
                        cx,
                    )
                    .height
                };
                assert_eq!(of(Pass::Measure, Some(200.0)), own, "{css}");
                assert_eq!(of(Pass::MeasureContent, None), content, "{css}");
                assert_eq!(of(Pass::Measure, Some(200.0)), own, "{css}");
            });
        }
    }

    /// The numbers are those of Chrome, in flex containers 200 px high.
    #[test]
    fn a_measure_takes_percentage_padding_of_the_width_of_the_container() {
        // The content width, height and first baseline (8 px into the first line) of `#a` in a
        // container 400 px wide, then in one of 200. The width is the same, but for one.
        for (css, wide, narrow) in [
            ("padding-top:10%", (100.0, 10.0, 48.0), (100.0, 10.0, 28.0)),
            (
                "height:60px;padding-top:10%",
                (100.0, 60.0, 48.0),
                (100.0, 60.0, 28.0),
            ),
            (
                "height:60px;padding:10% 0 5%;box-sizing:border-box",
                (100.0, 0.0, 48.0),
                (100.0, 30.0, 28.0),
            ),
            (
                "padding:5%;box-sizing:border-box;min-height:90px",
                (60.0, 50.0, 28.0),
                (80.0, 70.0, 18.0),
            ),
            (
                "padding-top:10%;box-sizing:border-box;max-height:45px",
                (100.0, 5.0, 48.0),
                (100.0, 10.0, 28.0),
            ),
            (
                "padding-top:10%;box-sizing:border-box;height:50%",
                (100.0, 60.0, 48.0),
                (100.0, 80.0, 28.0),
            ),
        ] {
            let css = format!("p{{margin:0;font-size:10px;line-height:10px}} #a{{{css}}}");
            on_a("<div id=a><p>x</p></div>", &css, |tree, a, cx| {
                for (cb_width, (width, height, first)) in [(400.0, wide), (200.0, narrow)] {
                    let mut of = |pass: Pass, cb_height: Option<f32>| {
                        measure(
                            tree,
                            a,
                            MeasureKey {
                                pass,
                                width,
                                cb_width,
                                cb_height,
                            },
                            cx,
                        )
                    };
                    let want = |height: f32| Measured {
                        height,
                        first: Some(first),
                    };
                    let got = of(Pass::Measure, Some(200.0));
                    assert_eq!(got, want(height), "{css} in {cb_width}");
                    // Without its own height, the baseline is where it was.
                    let got = of(Pass::MeasureContent, None);
                    assert_eq!(got, want(10.0), "{css} in {cb_width}");
                }
            });
        }
    }

    #[test]
    fn a_measure_is_kept_for_its_key() {
        let ((), _) = on_a("<div id=a><p>x</p></div>", "", |tree, a, cx| {
            let key = MeasureKey {
                pass: Pass::Measure,
                width: 60.0,
                cb_width: 80.0,
                cb_height: Some(9.0),
            };
            let mut visits = |key: MeasureKey| {
                measure(tree, a, key, cx);
                tree.memo[a.index()].visits
            };
            assert_eq!([visits(key), visits(key)], [(0, 1); 2]);
            assert_eq!(visits(MeasureKey { width: 61.0, ..key }), (0, 2));
            assert_eq!(
                visits(MeasureKey {
                    cb_height: None,
                    ..key
                }),
                (0, 3)
            );
            assert_eq!(
                visits(MeasureKey {
                    cb_width: 81.0,
                    ..key
                }),
                (0, 4)
            );
            assert_eq!(
                visits(MeasureKey {
                    pass: Pass::MeasureContent,
                    ..key
                }),
                (0, 5)
            );
        });
    }

    #[test]
    fn borders_of_a_cell_take_the_place_of_those_of_its_style() {
        let html = "<table id=a><tr><td><p>x</table>";
        let css = "table{border-spacing:0} td{padding:0;border:9px solid}
                   p{margin:0;width:20px;height:10px}";
        for (width, want) in [
            (None, (38.0, 28.0)),
            (Some([1.0, 2.0, 3.0, 4.0]), (26.0, 14.0)),
        ] {
            on_a(html, css, |tree, a, cx| {
                let mut boxes = tree.preorder().into_iter();
                let cell = boxes.find(|c| tree.get(*c).part == Some(TablePart::Cell));
                tree.get_mut(cell.unwrap()).borders = width.map(|width| {
                    Box::new(CellBorders {
                        width,
                        is_raised: false,
                        lines: Vec::new(),
                    })
                });
                let widths = content_widths(tree, a, None, cx);
                let key = MeasureKey {
                    pass: Pass::Measure,
                    width: widths.min,
                    cb_width: 300.0,
                    cb_height: None,
                };
                let height = measure(tree, a, key, cx).height;
                assert_eq!((widths.min, height), want);
                let d = tree.get(cell.unwrap()).dimensions;
                let left = width.map_or(9.0, |w| w[3]);
                assert_eq!((d.border.left, d.content.width), (left, 20.0));
            });
        }
    }

    /// Each box of `tree` with a layout of its own was placed exactly once, and measured at most
    /// once for each box around it (PLAN-M2 3.4, promises 1 and 3).
    fn assert_placed_once(tree: &BoxTree) {
        let mut placed = 0;
        let mut stack = vec![(tree.root(), 0)];
        while let Some((id, depth)) = stack.pop() {
            let b = tree.get(id);
            stack.extend(b.children.iter().map(|c| (*c, depth + 1)));
            // A line, or a word in it.
            let Some(memo) = tree.memo.get(id.index()) else {
                continue;
            };
            let once = match b.kind {
                BoxKind::TextRun | BoxKind::InlineBox | BoxKind::Marker | BoxKind::LineBox => 0,
                // Only the place of its cells.
                _ if matches!(b.part, Some(TablePart::Group | TablePart::Row)) => 0,
                _ => 1,
            };
            let (places, measures) = memo.visits;
            assert_eq!(places, once, "{b:?}");
            assert!(measures <= depth, "{measures} at depth {depth}: {b:?}");
            placed += once;
        }
        assert!(placed > 1);
    }

    #[test]
    fn every_box_is_placed_once() {
        let (doc, t) = build(MIXED, MIXED_CSS);
        let tree = layout(&doc, &t, 100.0, &DefaultMeasurer);
        assert_placed_once(&tree);
        // The boxes that were built are all there, but the text and inline boxes the lines replace.
        let made = built(MIXED, MIXED_CSS).2;
        let kept = |tree: &BoxTree| {
            let mut kinds = Vec::new();
            for id in tree
                .preorder()
                .into_iter()
                .filter(|b| b.index() < tree.memo.len())
            {
                let b = tree.get(id);
                if !matches!(b.kind, BoxKind::TextRun | BoxKind::InlineBox) {
                    kinds.push((id.index(), format!("{:?} {:?}", b.kind, b.level)));
                }
            }
            kinds.sort();
            kinds
        };
        assert_eq!(kept(&tree), kept(&made));
    }

    /// As deep as the HTML parser lets elements be. What nests must keep its frames small: a style
    /// takes a lot of stack (promise 11).
    #[test]
    fn deep_boxes_of_each_kind() {
        for css in [
            "display:flex",
            "display:flex;flex-direction:column;flex-wrap:wrap",
            "display:inline-flex",
            "display:grid",
            "display:inline-grid;grid-auto-rows:1fr;height:50%",
            "display:inline-block",
            "float:left",
            "position:absolute",
            "position:relative;top:1px",
            "max-width:90%",
        ] {
            for text in ["", "x "] {
                let html = format!("<body>{}x", format!("<div>{text}").repeat(509));
                let css = format!("body{{margin:0;font-size:10px;line-height:10px}} div{{{css}}}");
                let (doc, t) = build(&html, &css);
                let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
                assert_placed_once(&tree);
                assert!(tree.page_height() >= 10.0, "{css}: {}", tree.page_height());
            }
        }
    }

    /// Each is laid out twice, once for its height and once in its place, however wide or high it
    /// is (promise 14), and however many tables are around it.
    #[test]
    fn a_cell_is_measured_once() {
        let html = "<table id=t1><tr><td id=a colspan=2>x<td id=b rowspan=2 style='height:90px'>y<tr><td>z</table>";
        let nested = format!(
            "<table style='height:200px'><tr><td id=c><table><tr><td>{html}</table></table>"
        );
        for html in [html.to_string(), nested] {
            let (doc, t) = build(&html, "td{height:50%}");
            let tree = layout(&doc, &t, 300.0, &DefaultMeasurer);
            assert_placed_once(&tree);
            for id in ["a", "b"] {
                let cell = tree.box_for(by_id(&tree, &doc, id).style.node()).unwrap();
                assert_eq!(tree.memo[cell.index()].visits, (1, 1), "{id}");
            }
        }
        // Three boxes for each element: more of them would go over the stack of a test (see
        // tests/table.rs).
        let html = "<div>x ".repeat(200);
        let (doc, t) = build(&html, "div{display:table}");
        assert_placed_once(&layout(&doc, &t, 300.0, &DefaultMeasurer));
    }

    /// Only when it is placed is it known how high such a grid is. Then it has other rows, and so other columns.
    #[test]
    fn nested_grids_that_get_other_rows_are_measured_a_few_times() {
        let css = "body{margin:0} div,main{display:grid;grid-auto-flow:column;grid-auto-columns:1px;
            grid-template:repeat(auto-fill,1px)/1fr} main{width:900px;height:3px}
            div,p{grid-area:1/1/-1} p{margin:0} b{height:0}";
        // How often the text was measured, and how wide it is.
        let of = |depth: usize, text: &str| {
            let html = format!("<main><b></b><b></b>{}<p>{text}", "<div><b></b><b></b>".repeat(depth));
            let (doc, t) = build(&html, css);
            let tree = layout(&doc, &t, 1000.0, &DefaultMeasurer);
            let p = tree.preorder().into_iter().find(|b| doc.tag_name(tree.get(*b).style.node()) == Some("p")).unwrap();
            (tree.memo[p.index()].visits.1, tree.get(p).dimensions.content.width)
        };
        // If it is not too much work, each has its two boxes in one column.
        assert_eq!(of(2, "x"), (3, 897.0));
        let (measured, _) = of(400, "x");
        assert!(measured < 10, "{measured}");
        let (measured, _) = of(400, &"a ".repeat(100_000));
        assert!(measured < 5, "{measured}");
    }

    #[test]
    fn widths_of_nested_tables_are_found_a_few_times() {
        // A table that is too narrow for its columns asks for them from flex and shrink-to-fit
        // boxes, too. More depth must not mean more questions for each box.
        let css = "f{display:flex} c{display:flex;flex-direction:column} b{display:inline-block}
                   i{float:left} table{width:9px;height:50%} img{height:50%}";
        let most = |around: &str, inside: &str, depth: usize| {
            let html = around.repeat(depth) + inside;
            let (doc, t) = build(&html, css);
            let tree = layout(&doc, &t, 300.0, &DefaultMeasurer);
            assert_placed_once(&tree);
            tree.memo.iter().map(|m| m.finds).max().unwrap()
        };
        for around in [
            "<f><table><tr><td>x",
            "<c><table><tr><td>x",
            "<f><b><table><tr><td>x",
            "<c><i><table><tr><td>x",
            "<i><table><tr><td>x<f><table><tr><td>",
            "<b><table style='max-width:5px'><tr><td style='height:9px'>",
        ] {
            let few = most(around, "xy<img>", 6);
            assert_eq!(most(around, "xy<img>", 24), few, "{around}");
            assert!(few <= 4, "{around} {few:?}");
        }
    }

    #[test]
    fn relative_shifts_paint_only_sibling_reserved() {
        let html = "<html><body><div id='a'>x</div><div id='b'>y</div></body></html>";
        let css = "body{margin:0} #a{height:30px;margin:0} #b{height:10px;margin:0}";
        let (doc, t) = build(
            html,
            &format!("{css} #a{{position:relative;left:20px;top:10px}}"),
        );
        let root = layout(&doc, &t, 300.0, &DefaultMeasurer);
        let (doc0, t0) = build(html, css);
        let root0 = layout(&doc0, &t0, 300.0, &DefaultMeasurer);
        let of = |tree: &BoxTree, doc: &Document, id: &str| by_id(tree, doc, id).dimensions.content;
        let (a, a0) = (of(&root, &doc, "a"), of(&root0, &doc0, "a"));
        // a shifted by (20,10) vs the baseline position, with what is in it.
        assert_eq!((a.x, a.y), (a0.x + 20.0, a0.y + 10.0));
        let line = kids(&root, by_id(&root, &doc, "a"))[0];
        assert_eq!(kids(&root, line)[0].dimensions.content.x, 20.0);
        // b unmoved (space reserved by a's pre-translation slot).
        assert_eq!(of(&root, &doc, "b").y, of(&root0, &doc0, "b").y);
    }

    #[test]
    fn a_relative_box_takes_what_is_in_it_along() {
        // An inline-block, the static position of an absolute box and a float; two move on their
        // own.
        let html = "<div id=a><p><b id=d></b></p><p id=c></p><p id=b></p></div>";
        let css = "body,p{margin:0} p,b{height:9px;width:9px} #a,#b,#d{position:relative;left:10px}
                   #b{float:left} #c{position:absolute} b{display:inline-block}";
        let (doc, t) = build(html, css);
        let tree = layout(&doc, &t, 300.0, &DefaultMeasurer);
        let x = ["a", "b", "c", "d"].map(|id| by_id(&tree, &doc, id).dimensions.content.x);
        assert_eq!(x, [10.0, 20.0, 10.0, 20.0]);
    }

    #[test]
    fn a_limit_is_as_a_specified_width() {
        let html = "<div id='a'>x</div>";
        for (css, width, left, right) in [
            ("max-width:100px;margin:0 auto", 100.0, 100.0, 100.0),
            ("max-width:50%;margin:0 0 0 auto", 150.0, 150.0, 0.0),
            ("max-width:100px", 100.0, 0.0, 200.0),
            ("max-width:none;margin:0 auto", 300.0, 0.0, 0.0),
            ("min-width:400px;margin:0 auto", 400.0, 0.0, -100.0),
            (
                "width:50px;min-width:100px;max-width:70px;margin:0 auto",
                100.0,
                100.0,
                100.0,
            ),
            (
                "width:100px;padding:0 20px;box-sizing:border-box;margin:0 auto",
                60.0,
                100.0,
                100.0,
            ),
        ] {
            let (doc, t) = build(html, &format!("body{{margin:0}} #a{{{css}}}"));
            let tree = layout(&doc, &t, 300.0, &DefaultMeasurer);
            let d = by_id(&tree, &doc, "a").dimensions;
            assert_eq!(
                (d.content.width, d.margin.left, d.margin.right),
                (width, left, right),
                "{css}"
            );
            assert_eq!(d.border_box().x, left, "{css}");
        }
    }

    #[test]
    fn heights_and_their_limits() {
        // The viewport is 300 px high.
        for (css, a, b) in [
            ("html,body,#a{height:100%} #b{height:50%}", 300.0, 150.0),
            // Not known: `auto`.
            ("#a{height:100%} #b{height:50%}", 10.0, 10.0),
            (
                "#a{height:80px;max-height:60px} #b{height:50%;min-height:75%}",
                60.0,
                45.0,
            ),
            ("#a{min-height:80px} #b{height:50%}", 80.0, 10.0),
            ("#a{max-height:6px}", 6.0, 10.0),
            (
                "#a{height:80px;padding:10px 0;box-sizing:border-box} #b{height:100%}",
                60.0,
                60.0,
            ),
        ] {
            let css = format!("body,div{{margin:0;font-size:10px;line-height:10px}} {css}");
            let (doc, t) = build("<div id=a><div id=b>x</div></div>", &css);
            let tree = layout(&doc, &t, 400.0, &DefaultMeasurer);
            let h = ["a", "b"].map(|id| by_id(&tree, &doc, id).dimensions.content.height);
            assert_eq!(h, [a, b], "{css}");
        }
        // Nor does an anonymous block hide it from what is in it.
        let css = "#a{height:80px} #b{display:inline-block;height:50%}";
        let (doc, t) = build("<div id=a>x<div id=b></div><p></p></div>", css);
        let tree = layout(&doc, &t, 400.0, &DefaultMeasurer);
        assert_eq!(by_id(&tree, &doc, "b").dimensions.content.height, 40.0);
    }

    #[test]
    fn a_height_of_its_own_keeps_margins_inside() {
        let html = "<div id=a><p id=b>x</p></div><div id=c>x</div>";
        for (css, height, next) in [
            ("height:26px", 26.0, 42.0),
            ("min-height:40px", 40.0, 56.0),
            ("max-height:10px", 10.0, 26.0),
            // A limit that does nothing lets them out.
            ("min-height:26px", 26.0, 242.0),
        ] {
            let a = tops(
                &format!("#a{{{css}}} #b{{margin-bottom:200px;height:26px}}"),
                html,
            );
            assert_eq!((a[0], a[2].0), ((16.0, height), next), "{css}");
        }
    }

    #[test]
    fn the_content_of_an_image_is_its_picture() {
        let css = "img{display:block;height:50px;min-height:60px}";
        let (doc, styled, mut tree) = built("<img src=x>", css);
        let img = tree.box_for(find(&doc, "img")).unwrap();
        let mut images = ImageSizes::new();
        images.set(find(&doc, "img"), 40.0, 20.0);
        let cx = Cx {
            doc: &doc,
            styled: &styled,
            images: &images,
            viewport: VIEWPORT,
            m: &DefaultMeasurer,
            holders: &tree.holders.clone(),
        };
        // Whatever its height, which only `Measure` heeds.
        let key = MeasureKey {
            pass: Pass::MeasureContent,
            width: 40.0,
            cb_width: 400.0,
            cb_height: None,
        };
        let want = Measured {
            height: 20.0,
            first: None,
        };
        assert_eq!(measure(&mut tree, img, key, &cx), want);
    }

    /// The content box of the box with the id `a`, in a page 800 px wide.
    fn content_of_a(html: &str, css: &str) -> Rect {
        let (doc, t) = build(html, &format!("body,p{{margin:0}} {css}"));
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        by_id(&tree, &doc, "a").dimensions.content
    }

    #[test]
    fn svg_box_sized_from_attrs_inline_replaced() {
        let (doc, t) = build(
            "<svg id=a width=100 height=100><rect/>x<p>y</svg>",
            "body{margin:0}",
        );
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let svg = by_id(&tree, &doc, "a");
        assert_eq!((svg.kind, svg.level), (BoxKind::Image, Level::Inline));
        assert!(svg.children.is_empty(), "no box for what is in it");
        let size = svg.dimensions.content;
        assert_eq!((size.width, size.height), (100.0, 100.0));
    }

    #[test]
    fn svg_attrs_are_its_natural_size_under_css() {
        // `auto` and not the `max-content` of starfish-rs, which is not read here.
        let css = "svg{display:block;height:auto}";
        let size = |attrs: &str| {
            let r = content_of_a(&format!("<svg id=a {attrs} viewBox='0 0 4 1'></svg>"), css);
            (r.width, r.height)
        };
        assert_eq!(size("height=40"), (160.0, 40.0));
        assert_eq!(size("width=40 height=40"), (40.0, 40.0));
        // In whole 1/64 px, as all lengths.
        assert_eq!(size("style=width:auto width=20.7").0, 20.6875);
    }

    #[test]
    fn svg_box_default_300x150() {
        let r = content_of_a("<svg id=a><rect/></svg>", "");
        assert_eq!((r.width, r.height), (300.0, 150.0));
    }

    #[test]
    fn svg_box_from_viewbox_only() {
        let r = content_of_a("<svg id=a viewBox='0 0 40 20'><rect/></svg>", "");
        assert_eq!((r.width, r.height), (800.0, 400.0));
    }

    #[test]
    fn block_svg_negative_top_margin_centred() {
        let html = "<div><p id=b>x</p><svg id=a width=44 height=44></svg><p id=c>y</p></div>";
        let css = "body,p{margin:0} div{width:600px} svg{display:block;margin:-10px auto 0}";
        let (doc, t) = build(html, css);
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let [svg, b, c] = ["a", "b", "c"].map(|id| by_id(&tree, &doc, id).dimensions.content);
        assert_eq!((svg.x, svg.width, svg.height), (278.0, 44.0, 44.0));
        assert_eq!(svg.y, b.y + b.height - 10.0);
        assert_eq!(c.y, svg.y + 44.0);
    }

    #[test]
    fn a_block_image_has_its_size_and_auto_margins() {
        let (doc, t) = build(
            "<img id=a src=x><p id=b>x</p><img id=c src=broken>",
            "body,p{margin:0} img{display:block;margin:5px auto;padding:3px}",
        );
        let mut images = ImageSizes::new();
        let id = |s: &str| {
            let mut nodes = (0..doc.len()).map(NodeId::from_index);
            nodes
                .find(|n| doc.get_attribute(*n, "id") == Some(s))
                .unwrap()
        };
        images.set(id("a"), 40.0, 20.0);
        assert_eq!(
            (images.get(id("a")), images.get(id("c"))),
            (Some((40.0, 20.0)), None)
        );
        let tree = super::layout(&doc, &t, VIEWPORT, &images, &DefaultMeasurer);
        let (a, c) = (by_id(&tree, &doc, "a"), by_id(&tree, &doc, "c"));
        assert_eq!((a.kind, a.level), (BoxKind::Image, Level::Block));
        assert_eq!(
            a.dimensions.border_box(),
            Rect {
                x: 177.0,
                y: 5.0,
                width: 46.0,
                height: 26.0
            }
        );
        assert_eq!(by_id(&tree, &doc, "b").dimensions.content.y, 36.0);
        assert_eq!(
            (c.dimensions.content.width, c.dimensions.content.height),
            (0.0, 0.0)
        );
    }

    #[test]
    fn what_is_not_a_plain_block_keeps_margins_inside() {
        for (css, top) in [
            ("", 16.0),
            ("#a{display:flex}", 0.0),
            ("#a{float:left}", 0.0),
            ("#a{position:absolute}", 0.0),
        ] {
            let (doc, t) = build(
                "<div id=a><p id=b>x</p></div>",
                &format!("body{{margin:0}} {css}"),
            );
            let tree = layout(&doc, &t, 400.0, &DefaultMeasurer);
            let y = ["a", "b"].map(|id| by_id(&tree, &doc, id).dimensions.border_box().y);
            assert_eq!(y, [top, 16.0], "{css}");
        }
    }

    #[test]
    fn an_atomic_box_makes_a_line() {
        // Margins do not go through it. Without a line in it, its bottom is on the baseline.
        let html = "<div id=a><b id=b></b></div><p id=c>x</p>";
        let css = "#b{display:inline-block;height:20px;width:30px;margin:1px} #a{margin:9px 0}";
        assert_eq!(tops(css, html), [(9.0, 24.0), (10.0, 20.0), (49.0, 10.0)]);
    }

    #[test]
    fn the_page_is_as_high_as_what_can_be_scrolled_to() {
        // The numbers are those of Chrome (`scrollHeight`). A `<p>` is 50 px wide and 30 px high.
        for (html, css, want) in [
            // What overflows a height.
            ("<div><p></p></div>", "div{height:10px}", 30.0),
            (
                "<div>x<b>x</b><i>x</i></div>",
                "div{height:10px;width:1px} b,i{display:block}",
                60.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px;margin-bottom:50px}",
                60.0,
            ),
            // An empty box overflows nothing.
            ("<div><p></p></div>", "div{height:10px} p{width:0}", 10.0),
            (
                "<div><p></p></div>",
                "div{height:10px} p{width:0;border-style:solid;border-width:0 1px}",
                30.0,
            ),
            // Left of the page counts, for what is in the flow and for floats.
            (
                "<div><p></p></div>",
                "div{height:10px} p{margin-left:-100px}",
                30.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px} p{margin-left:-100px;float:left}",
                30.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px} p{left:-100px;position:relative}",
                30.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px} p{top:15px;position:relative}",
                45.0,
            ),
            // An absolute box counts, but not one that is all left of the page,
            (
                "<div><p></p></div>",
                "div{height:10px} p{position:absolute}",
                30.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px} p{position:absolute;margin-left:-50px}",
                10.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px} p{position:absolute;margin-left:-49px}",
                30.0,
            ),
            // with what is in it, some of which can be on the page,
            (
                "<p><b></b></p>",
                "p{position:absolute;margin-left:-60px} b{display:block;height:40px}",
                0.0,
            ),
            (
                "<p><b></b></p>",
                "p{position:absolute;margin-left:-60px} b{display:block;height:40px;width:70px}",
                40.0,
            ),
            // unless its containing block is a box of the page.
            (
                "<div><p></p></div>",
                "div{height:10px;position:relative} p{position:absolute;margin-left:-60px}",
                30.0,
            ),
            // A fixed box never counts, nor does what is in it.
            (
                "<div><p>x<b>x</b></p></div>",
                "div{height:10px} p{position:fixed} b{position:absolute}",
                10.0,
            ),
            (
                "<p><b><i></i></b></p>",
                "p{position:absolute;height:5px} b{position:fixed;height:90px;width:9px}
                 i{position:absolute;height:99px;width:9px}",
                5.0,
            ),
            // Where a `transform` puts a box counts, but it does not make the flow shorter, that of the root neither.
            ("<p></p>", "p{transform:translateY(70px)}", 100.0),
            ("<p></p>", "p{transform:translateY(-20px)}", 30.0),
            ("<div><p></p></div>", "div{height:10px} p{transform:translateY(-15px)}", 15.0),
            ("<p></p>", "html{transform:translateY(-20px)}", 30.0),
            ("<p></p>", "html{transform:translateY(20px)}", 50.0),
            ("<p></p>", "p{transform:translateY(70px);height:0}", 0.0),
            ("<p></p>", "p{position:absolute;transform:translateX(-100%)}", 0.0),
            // A fixed box in a transformed one counts, unless that is in a fixed one.
            ("<p></p>", "p{position:fixed;transform:translateY(70px)}", 0.0),
            (
                "<div><p></p></div>",
                "div{height:10px;transform:scale(1)} p{position:fixed;top:40px}",
                70.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px;transform:scale(1)} p{position:absolute;top:40px;margin-left:-60px}",
                70.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px;position:fixed;transform:scale(1)} p{position:fixed;top:40px}",
                0.0,
            ),
            // What is cut off does not, and it is cut as where it goes by.
            (
                "<div><p></p></div>",
                "div{height:10px;overflow:hidden} p{transform:translateY(70px)}",
                10.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px;overflow:hidden;transform:scale(1)} p{position:fixed;top:40px}",
                10.0,
            ),
            (
                "<div><p></p></div>",
                "div{height:10px;overflow:hidden;transform:scale(1)} p{position:absolute;top:40px}",
                10.0,
            ),
            (
                "<div><b><p></p></b></div>",
                "div{height:10px;transform:scale(1)} b{display:block;height:9px;overflow:hidden} p{position:fixed;top:40px}",
                70.0,
            ),
        ] {
            let reset =
                "body,p{margin:0;font-size:10px;line-height:20px} p{width:50px;height:30px}";
            let (doc, t) = build(html, &format!("{reset} {css}"));
            let tree = layout(&doc, &t, 400.0, &DefaultMeasurer);
            assert_eq!(tree.page_height(), want, "{html} {css}");
        }
    }

    #[test]
    fn a_static_position_can_be_any_point_of_the_box() {
        let css = "b{position:absolute;width:20px;height:10px;margin:1px 2px 3px 4px}";
        // The margin box is 26 px wide and 14 px high.
        for (align, x, y) in [([0.0, 0.0], 50.0, 60.0), ([0.5, 1.0], 37.0, 46.0)] {
            let (content, _) = on_a("<b id=a></b>", css, |tree, a, cx| {
                absolute::set_static_position(tree, a, 50.0, 60.0);
                tree.memo[a.index()].static_align = align;
                layout_absolutes(tree, cx);
                tree.get(a).dimensions.margin_box()
            });
            assert_eq!((content.x, content.y), (x, y), "{align:?}");
        }
    }

    #[test]
    fn baselines_are_those_of_the_first_and_the_last_line() {
        // The ascent is 8 px. Boxes without a line have none.
        let html = "<div id=a><p></p><p>x y</p><p>z</p><p></p></div>";
        let css = "p{margin:0;font-size:10px;line-height:10px;min-height:5px}
            #a{padding-top:2px;border-style:solid;border-width:1px 0 0}";
        let place = |tree: &mut BoxTree, a: BoxId, cx: &Cx<DefaultMeasurer>| {
            let given = Given {
                width: Some(8.0),
                ..Given::default()
            };
            let cb = Dimensions::default();
            layout_block(tree, a, cb, given, &mut FloatContext::default(), cx)
        };
        let (laid, _) = on_a(html, css, place);
        assert_eq!(
            (laid.first, laid.last),
            (Some(3.0 + 5.0 + 8.0), Some(3.0 + 25.0 + 8.0))
        );
        let (laid, _) = on_a("<div id=a><p></p></div>", css, place);
        assert_eq!((laid.first, laid.last), (None, None));
    }

    #[test]
    fn the_viewport_is_three_quarters_as_high_as_wide() {
        assert_eq!(
            Viewport::from_width(800.0),
            Viewport {
                width: 800.0,
                height: 600.0
            }
        );
    }
}
