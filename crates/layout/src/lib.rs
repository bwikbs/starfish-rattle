// Ported from starfish-rs crates/layout/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! starfish-layout — flow, float, flex and positioned layout over a styled DOM.
//!
//! Given a [`Document`], a [`StyledTree`] and a [`Viewport`], [`layout`] builds a [`BoxTree`] and computes absolute geometry for every box.

mod absolute;
mod block;
mod boxtree;
mod dimensions;
mod flex;
mod float;
pub mod inline;
mod intrinsic;
mod margins;
mod measure;
mod replaced;
mod sizes;

use starfish_dom::{Document, NodeKind};
use starfish_style::StyledTree;

use absolute::{layout_absolutes, move_relative};
use block::{Given, layout_block};
use float::FloatContext;

pub use boxtree::{BoxId, BoxKind, BoxStyleRef, BoxTree, LayoutBox, Level, marker_symbol};
pub use dimensions::{Dimensions, EdgeSizes, Rect};
pub use measure::{DefaultMeasurer, FontQuery, LineMetrics, TextMeasurer};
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

/// The natural sizes in px of the decoded images, by the index of their `<img>`. One without a size
/// is broken.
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
    #[allow(dead_code)] // Until the package INLINE.
    pub doc: &'a Document,
    pub styled: &'a StyledTree,
    pub images: &'a ImageSizes,
    pub viewport: Viewport,
    pub m: &'a M,
}

/// Build the box tree and lay it out in the initial containing block, whose top left is `(0, 0)`.
/// Without a root element the tree is a single box `Anonymous(doc.root())` of size 0.
pub fn layout<M: TextMeasurer>(
    doc: &Document,
    styled: &StyledTree,
    viewport: Viewport,
    images: &ImageSizes,
    measurer: &M,
) -> BoxTree {
    let Some(root_el) = root_element(doc) else {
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
    };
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
    layout_absolutes(&mut tree, &cx);
    tree
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_css::parse_stylesheet;
    use starfish_html::parse;
    use starfish_style::style_tree;

    /// With no images, in a viewport this wide.
    fn layout<M: TextMeasurer>(doc: &Document, t: &StyledTree, width: f32, m: &M) -> BoxTree {
        super::layout(doc, t, Viewport::from_width(width), &ImageSizes::new(), m)
    }

    fn build(html: &str, css: &str) -> (Document, StyledTree) {
        let doc = parse(html);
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
        let near = |got: f32, want: f32| assert!((got - want).abs() < 1e-3, "{got} != {want}");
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
}
