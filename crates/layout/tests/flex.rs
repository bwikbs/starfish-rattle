// Ported from starfish-rs crates/layout/src/lib.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! Flex containers: the tests of starfish-rs, and pages with the numbers of Chrome.

use starfish_css::parse_stylesheet;
use starfish_dom::Document;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, BoxTree, DefaultMeasurer, FontQuery, ImageSizes, LineMetrics, NodeId, Rect,
    TextMeasurer, Viewport, layout,
};
use starfish_style::style_tree;

/// A page laid out 300 px wide.
struct Page {
    doc: Document,
    tree: BoxTree,
}

fn build(html: &str, css: &str) -> Page {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(css)]);
    let viewport = Viewport::from_width(300.0);
    let tree = layout(
        &doc,
        &styled,
        viewport,
        &ImageSizes::new(),
        &DefaultMeasurer,
    );
    Page { doc, tree }
}

impl Page {
    /// The content box of the element with this `id`.
    fn content(&self, id: &str) -> Rect {
        let is_it = |b: &NodeId| self.doc.get_attribute(*b, "id") == Some(id);
        let node = (0..self.doc.len()).map(NodeId::from_index).find(is_it);
        let b = self.tree.box_for(node.expect("an element with that id"));
        self.tree.get(b.expect("a box")).dimensions.content
    }
}

/// Three children of a 300-wide flex container with the given per-child CSS.
fn flex3(container_css: &str, item_css: &str) -> Page {
    build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div><div id='c'>c</div>\
         </div></body></html>",
        &format!(
            "body{{margin:0}} #f{{margin:0;display:flex;width:300px;height:100px;{container_css}}} \
             #a,#b,#c{{margin:0;{item_css}}}"
        ),
    )
}

fn flex_xs(page: &Page) -> Vec<f32> {
    ["a", "b", "c"]
        .iter()
        .map(|id| page.content(id).x)
        .collect()
}
fn flex_ws(page: &Page) -> Vec<f32> {
    ["a", "b", "c"]
        .iter()
        .map(|id| page.content(id).width)
        .collect()
}

#[test]
fn flex_three_items_split_equally() {
    let page = flex3("", "flex:1 1 0");
    assert_eq!(flex_ws(&page), vec![100.0, 100.0, 100.0]);
    assert_eq!(flex_xs(&page), vec![0.0, 100.0, 200.0]);
}

#[test]
fn flex_three_items_split_with_gap() {
    // gap:30 → (300 - 60)/3 = 80; x = 0, 110, 220.
    let page = flex3("gap:30px", "flex:1 1 0");
    assert_eq!(flex_ws(&page), vec![80.0, 80.0, 80.0]);
    assert_eq!(flex_xs(&page), vec![0.0, 110.0, 220.0]);
}

#[test]
fn flex_grow_1_vs_2() {
    // Container 300, two items basis 0, grow 1 and 2 → 100 and 200.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:300px;height:50px} \
         #a{margin:0;flex:1 1 0} #b{margin:0;flex:2 1 0}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.width, 100.0);
    assert_eq!(b.width, 200.0);
    assert_eq!(b.x, 100.0);
}

#[test]
fn flex_shrink_proportional() {
    // Container 100, two items width 80, shrink 1 → each shrinks 30 → 50, 50.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:100px;height:50px} \
         #a{margin:0;width:80px} #b{margin:0;width:80px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.width, 50.0);
    assert_eq!(b.width, 50.0);
}

#[test]
fn flex_shrink_zero_keeps_size() {
    // Container 100, A width 80 shrink 0, B width 80 shrink 1 → A 80, B 20.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:100px;height:50px} \
         #a{margin:0;width:80px;flex-shrink:0} #b{margin:0;width:80px;flex-shrink:1}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.width, 80.0);
    assert_eq!(b.width, 20.0);
}

#[test]
fn justify_content_center() {
    // Container 300, two items width 50, no grow → lead 100 → x 100, 150.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:300px;height:50px;justify-content:center} \
         #a{margin:0;width:50px} #b{margin:0;width:50px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.x, 100.0);
    assert_eq!(b.x, 150.0);
}

#[test]
fn justify_content_space_between() {
    // Container 300, three items width 50 → between 75 → x 0, 125, 250.
    let page = flex3("justify-content:space-between", "width:50px");
    assert_eq!(flex_xs(&page), vec![0.0, 125.0, 250.0]);
}

#[test]
fn justify_content_space_around() {
    // Container 300, two items width 50 → leftover 200, between 100, lead 50.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:300px;height:50px;justify-content:space-around} \
         #a{margin:0;width:50px} #b{margin:0;width:50px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.x, 50.0);
    assert_eq!(b.x, 200.0);
}

#[test]
fn justify_content_space_evenly() {
    // Container 300, two items width 50 → between 200/3, lead 200/3.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:300px;height:50px;justify-content:space-evenly} \
         #a{margin:0;width:50px} #b{margin:0;width:50px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert!((a.x - 200.0 / 3.0).abs() < 1.0 / 64.0);
    assert!((b.x - (200.0 / 3.0 + 50.0 + 200.0 / 3.0)).abs() < 1.0 / 64.0);
}

#[test]
fn align_items_center_cross() {
    // Row container height 100, item height 40 → content.y = 30 (centered).
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:200px;height:100px;align-items:center} \
         #a{margin:0;width:50px;height:40px}",
    );
    let a = page.content("a");
    assert_eq!(a.y, 30.0);
}

#[test]
fn align_items_stretch_default() {
    // Row container height 100. Item A auto height → fills 100; B height 40.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:200px;height:100px} \
         #a{margin:0;width:50px} #b{margin:0;width:50px;height:40px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.height, 100.0);
    assert_eq!(b.height, 40.0);
}

#[test]
fn align_self_override() {
    // Container align-items flex-start; A overrides to flex-end → A at bottom.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:200px;height:100px;align-items:flex-start} \
         #a{margin:0;width:50px;height:40px;align-self:flex-end} \
         #b{margin:0;width:50px;height:40px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    // A flex-end: y = 100 - 40 = 60. B flex-start: y = 0.
    assert_eq!(a.y, 60.0);
    assert_eq!(b.y, 0.0);
}

#[test]
fn flex_direction_column_stacks() {
    // Column, three items height 30, gap 0 → y = 0, 30, 60; container h 90.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div><div id='c'>c</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;flex-direction:column;width:200px} \
         #a,#b,#c{margin:0;height:30px}",
    );
    let ys: Vec<f32> = ["a", "b", "c"]
        .iter()
        .map(|id| page.content(id).y)
        .collect();
    assert_eq!(ys, vec![0.0, 30.0, 60.0]);
    let f = page.content("f");
    assert_eq!(f.height, 90.0);
}

#[test]
fn flex_direction_row_reverse() {
    // Two items width 50 in container 300 → first DOM child sits at the right.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;flex-direction:row-reverse;width:300px;height:50px} \
         #a{margin:0;width:50px} #b{margin:0;width:50px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    // row-reverse: first DOM child (a) at the main-start = right end.
    assert!(a.x > b.x);
    assert_eq!(a.x, 250.0);
    assert_eq!(b.x, 200.0);
}

#[test]
fn flex_direction_column_reverse_auto_height() {
    // column-reverse, auto height, two items height 30 → first DOM child (a) at
    // the bottom, b above it; container content height 60; both Ys non-negative.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;flex-direction:column-reverse;width:200px} \
         #a{margin:0;height:30px} #b{margin:0;height:30px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    // Reversed: a (first DOM child) sits at the bottom, b above.
    assert_eq!(a.y, 30.0);
    assert_eq!(b.y, 0.0);
    assert!(a.y >= 0.0);
    assert!(b.y >= 0.0);
    let f = page.content("f");
    assert_eq!(f.height, 60.0);
}

#[test]
fn flex_direction_column_reverse_explicit_height() {
    // column-reverse with explicit height: items still mirror against the
    // container main size, anchored to the bottom (regression guard).
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;flex-direction:column-reverse;width:200px;height:100px} \
         #a{margin:0;height:30px} #b{margin:0;height:30px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    // Mirrored against 100px: a at bottom (70), b above it (40).
    assert_eq!(a.y, 70.0);
    assert_eq!(b.y, 40.0);
    let f = page.content("f");
    assert_eq!(f.height, 100.0);
}

#[test]
fn flex_direction_row_reverse_unaffected() {
    // Sanity: row-reverse main axis is the definite content width; positions
    // unchanged by the column-reverse fix.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;flex-direction:row-reverse;width:300px;height:50px} \
         #a{margin:0;width:50px} #b{margin:0;width:50px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.x, 250.0);
    assert_eq!(b.x, 200.0);
}

#[test]
fn flex_wrap_second_line() {
    // Container 250, three items width 100, wrap → two on line 0, third wraps.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div><div id='c'>c</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;flex-wrap:wrap;width:250px} \
         #a,#b,#c{margin:0;width:100px;height:20px}",
    );
    let a = page.content("a");
    let b = page.content("b");
    let c = page.content("c");
    assert_eq!(a.x, 0.0);
    assert_eq!(b.x, 100.0);
    assert_eq!(a.y, 0.0);
    assert_eq!(b.y, 0.0);
    // Third wraps to line 1.
    assert_eq!(c.x, 0.0);
    assert_eq!(c.y, 20.0);
    let f = page.content("f");
    assert_eq!(f.height, 40.0);
}

#[test]
fn nested_flex() {
    // Outer row 300 with one flex:1 item that is itself display:flex with two
    // flex:1 children → outer item 300; inner children each 150.
    let page = build(
        "<html><body><div id='outer'>\
         <div id='item'><div id='x'>x</div><div id='y'>y</div></div>\
         </div></body></html>",
        "body{margin:0} #outer{margin:0;display:flex;width:300px;height:50px} \
         #item{margin:0;flex:1 1 0;display:flex;height:50px} \
         #x{margin:0;flex:1 1 0} #y{margin:0;flex:1 1 0}",
    );
    let item = page.content("item");
    let x = page.content("x");
    let y = page.content("y");
    assert_eq!(item.width, 300.0);
    assert_eq!(x.width, 150.0);
    assert_eq!(y.width, 150.0);
    assert_eq!(x.x, 0.0);
    assert_eq!(y.x, 150.0);
}

#[test]
fn flex_basis_explicit_vs_auto() {
    // A flex-basis:120px (no grow/shrink) keeps 120; B width:60 keeps 60.
    let page = build(
        "<html><body><div id='f'>\
         <div id='a'>a</div><div id='b'>b</div></div></body></html>",
        "body{margin:0} #f{margin:0;display:flex;width:300px;height:50px} \
         #a{margin:0;flex:0 0 120px} #b{margin:0;width:60px;flex-shrink:0}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.width, 120.0);
    assert_eq!(b.width, 60.0);
    assert_eq!(b.x, 120.0);
}

#[test]
fn inline_flex_lays_out_children() {
    // An inline-flex container is an atomic inline; its two flex:1 children
    // still split its width.
    let page = build(
        "<html><body><div id='wrap'><span id='f'>\
         <div id='a'>a</div><div id='b'>b</div></span></div></body></html>",
        "body{margin:0} #wrap{margin:0} \
         #f{margin:0;display:inline-flex;width:200px;height:30px} \
         #a{margin:0;flex:1 1 0} #b{margin:0;flex:1 1 0}",
    );
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.width, 100.0);
    assert_eq!(b.width, 100.0);
}

const ORDERED: &str = "<div id=a style='order:2;width:10px;height:5px'></div>\
    <div id=p style='order:-5;position:absolute'></div>\
    <div id=b style='width:20px;height:5px'></div>\
    <div id=d style='width:5px;height:5px'></div>\
    <div id=c style='order:-1;width:30px;height:5px'></div>";

#[test]
fn order_sorts_items_stably_along_the_main_axis() {
    for (css, want) in [
        ("", [[0.0, 0.0], [30.0, 0.0], [50.0, 0.0], [55.0, 0.0]]),
        ("flex-direction:row-reverse", [[270.0, 0.0], [250.0, 0.0], [245.0, 0.0], [235.0, 0.0]]),
        ("flex-direction:column", [[0.0, 0.0], [0.0, 5.0], [0.0, 10.0], [0.0, 15.0]]),
        ("flex-direction:column-reverse", [[0.0, 15.0], [0.0, 10.0], [0.0, 5.0], [0.0, 0.0]]),
        ("flex-wrap:wrap;width:50px", [[0.0, 0.0], [30.0, 0.0], [0.0, 5.0], [5.0, 5.0]]),
    ] {
        let page = build(&format!("<div style='display:flex;{css}'>{ORDERED}</div>"), "body{margin:0}");
        assert_eq!(["c", "b", "d", "a"].map(|id| [page.content(id).x, page.content(id).y]), want, "{css}");
        // One out of the flow is where a sole item would be.
        let reversed = [css.contains("row-reverse"), css.contains("column-reverse")];
        let p = page.content("p");
        assert_eq!([p.x, p.y], [if reversed[0] { 300.0 } else { 0.0 }, if reversed[1] { 20.0 } else { 0.0 }], "{css}");
    }
}

#[test]
fn flex_no_regression_normal_block() {
    // A normal block/inline doc lays out identically regardless of the flex
    // machinery (regression guard).
    let html = "<html><body><div id='a'>x</div><div id='b'>y</div></body></html>";
    let page = build(html, "body{margin:0} div{margin:0;height:20px}");
    let a = page.content("a");
    let b = page.content("b");
    assert_eq!(a.y, 0.0);
    assert_eq!(b.y, 20.0);
    assert_eq!(a.width, 300.0);
}

/// 10 px for each character, with the baseline 15 px into a line of 20.
struct Tens;

impl TextMeasurer for Tens {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    fn line_metrics(&self, _: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: 15.0,
            descent: 4.0,
            line_gap: 0.0,
            x_height: 0.0,
        }
    }
}

/// `<..>` is a `<div>` with that style and `<i ..>` a 40 x 20 image. `flex`, `inline-flex` and `abs`
/// stand for the declarations. `</>` ends a `<div>`.
fn expand(page: &str) -> String {
    let mut html = String::new();
    for (i, piece) in page.split('<').enumerate() {
        let Some((tag, text)) = piece.split_once('>').filter(|_| i > 0) else {
            html += piece;
            continue;
        };
        html += &match tag.split(';').next().unwrap_or("") {
            "/" => "</div>".to_string(),
            "br" | "span" | "/span" => format!("<{tag}>"),
            "flex" | "inline-flex" => format!("<div style='display:{tag}'>"),
            "abs" => format!("<div style='position:absolute{}'>", &tag[3..]),
            _ => match tag.strip_prefix("i ") {
                Some(style) => format!("<img src=x style='{style}'>"),
                None => format!("<div style='{tag}'>"),
            },
        };
        html += text;
    }
    html
}

fn lay_out(html: &str, css: &str) -> BoxTree {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(css)]);
    let mut images = ImageSizes::new();
    for node in (0..doc.len()).map(NodeId::from_index) {
        images.set(node, 40.0, 20.0);
    }
    layout(&doc, &styled, Viewport::from_width(400.0), &images, &Tens)
}

/// Pages with the content boxes `x y width height` of their elements, to 0.1 px.
fn check(pages: &[(&str, &str)]) {
    for (page, want) in pages {
        let css = "body{margin:0;position:relative;line-height:20px}";
        let tree = lay_out(&expand(page), css);
        let mut got = Vec::new();
        for id in tree.preorder() {
            let b = tree.get(id);
            if !matches!(
                b.kind,
                BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image
            ) {
                continue;
            }
            let r = b.dimensions.content;
            let tenths = |v: f32| (v * 10.0).round() / 10.0 + 0.0;
            let [x, y, w, h] = [r.x, r.y, r.width, r.height].map(tenths);
            got.push(format!("{x} {y} {w} {h}"));
        }
        // Without the root and the body.
        assert_eq!(got[2..].join(", "), *want, "{page}");
    }
}

/// What a limit keeps an item from taking goes to the others (§9.7).
#[test]
fn limits_are_shared_by_the_others() {
    check(&[
        (
            "<flex;width:300px><flex:1;max-width:50px></><flex:1></><flex:1></></>",
            "0 0 300 0, 0 0 50 0, 50 0 125 0, 175 0 125 0",
        ),
        (
            "<flex;width:300px><flex:1 1 0;max-width:50px></><flex:2 1 0;max-width:120px></><flex:1 1 0></></>",
            "0 0 300 0, 0 0 50 0, 50 0 120 0, 170 0 130 0",
        ),
        (
            "<flex;width:100px><width:80px;min-width:70px></><width:80px></></>",
            "0 0 100 0, 0 0 70 0, 70 0 30 0",
        ),
        (
            "<flex;width:300px><flex:1 1 0;min-width:200px></><flex:1 1 0></><flex:1 1 0;max-width:20px></></>",
            "0 0 300 0, 0 0 200 0, 200 0 80 0, 280 0 20 0",
        ),
        // Weighed by the base size.
        (
            "<flex;width:100px><width:150px;min-width:0></><width:50px></></>",
            "0 0 100 0, 0 0 75 0, 75 0 25 0",
        ),
        (
            "<flex;width:100px><width:150px;padding:0 10px></><width:50px;flex-shrink:3></></>",
            "0 0 100 0, 10 0 80 0, 100 0 0 0",
        ),
        // Factors under 1 take that part of the space.
        (
            "<flex;width:200px><flex:.25 0 20px></><flex:.25 0 40px></></>",
            "0 0 200 0, 0 0 55 0, 55 0 75 0",
        ),
        (
            "<flex;width:100px><flex:0 .25 100px></><flex:0 .25 100px></></>",
            "0 0 100 0, 0 0 75 0, 75 0 75 0",
        ),
        (
            "<flex;width:300px><flex:.2 0 150px;max-width:60px></><flex:.5 0 20px></></>",
            "0 0 300 0, 0 0 60 0, 60 0 130 0",
        ),
        (
            "<flex;width:100px><flex:0 .2 30px;min-width:50px></><flex:0 .5 90px></></>",
            "0 0 100 0, 0 0 50 0, 50 0 70 0",
        ),
        // The base sizes do not know the limits, but the lines do.
        (
            "<flex;width:200px><flex:1 1 150px;max-width:60px></><flex:1 1 20px></></>",
            "0 0 200 0, 0 0 60 0, 60 0 140 0",
        ),
        (
            "<flex;width:100px;flex-direction:column;height:90px><flex:1></><flex:2 0 30px></></>",
            "0 0 100 90, 0 0 100 20, 0 20 100 70",
        ),
    ]);
}

/// An item is not made smaller than its content (§4.5).
#[test]
fn automatic_minimum_sizes() {
    check(&[
        (
            "<flex;width:60px><>aaaaa bb</><>cc dd</></>",
            "0 0 60 40, 0 0 50 40, 50 0 20 40",
        ),
        (
            "<flex;width:60px><width:90px;min-width:0>aaaaa</><width:30px>cc</></>",
            "0 0 60 20, 0 0 40 20, 40 0 20 20",
        ),
        (
            "<flex;width:60px><width:30px>aaaaa</><width:90px>cc</></>",
            "0 0 60 20, 0 0 30 20, 30 0 30 20",
        ),
        (
            "<flex;width:60px><max-width:20px>aaaaa</><width:90px>cc</></>",
            "0 0 60 20, 0 0 20 20, 20 0 40 20",
        ),
        (
            "<flex;flex-direction:column;height:100px><height:200px></><height:200px></></>",
            "0 0 400 100, 0 0 400 50, 0 50 400 50",
        ),
        (
            "<flex;flex-direction:column;height:30px><>a</><>b<br>c</></>",
            "0 0 400 30, 0 0 400 20, 0 20 400 40",
        ),
        (
            "<flex;flex-direction:column;height:30px><height:10px>a</><min-height:0>b<br>c</></>",
            "0 0 400 30, 0 0 400 10, 0 10 400 20",
        ),
        // What is cut has none, an image neither, but for its `min-width`.
        (
            "<flex;width:60px><overflow:hidden>aaaaa bb</><>cc dd</></>",
            "0 0 60 40, 0 0 36.9 40, 36.9 0 23.1 40",
        ),
        (
            "<flex;width:60px><width:90px;overflow:hidden>aaaaa</><flex:none>cc dd</></>",
            "0 0 60 20, 0 0 10 20, 10 0 50 20",
        ),
        (
            "<flex;width:60px><width:90px;overflow:hidden;min-width:20px>a</><flex:none>cc dd</></>",
            "0 0 60 20, 0 0 20 20, 20 0 50 20",
        ),
        (
            "<flex;width:60px><i width:40px;height:20px;overflow:hidden><flex:none>cc dd</></>",
            "0 0 60 20, 0 0 10 20, 10 0 50 20",
        ),
        (
            "<flex;flex-direction:column;height:30px><overflow:hidden>a</><flex:none>b</></>",
            "0 0 400 30, 0 0 400 10, 0 10 400 20",
        ),
        // A percentage of a height that is not known is no minimum at all.
        (
            "<flex;flex-direction:column;max-height:20px><min-height:50%><height:30px></></><flex:none>b</></>",
            "0 0 400 20, 0 0 400 0, 0 0 400 30, 0 0 400 20",
        ),
    ]);
}

#[test]
fn base_sizes() {
    check(&[
        (
            "<flex;width:300px><flex-basis:50%></><flex-basis:20px;width:90px></><width:30px></></>",
            "0 0 300 0, 0 0 150 0, 150 0 20 0, 170 0 30 0",
        ),
        (
            "<flex;width:300px><flex-basis:50px;padding:0 10px></><flex-basis:50px;padding:0 10px;box-sizing:border-box></><flex-basis:5px;padding:0 10px;box-sizing:border-box></></>",
            "0 0 300 0, 10 0 50 0, 80 0 30 0, 130 0 0 0",
        ),
        // A percentage of a height that is not known is the content: not 0, and not the height.
        (
            "<flex;flex-direction:column;width:50px><>a</><flex:1;min-height:0>b<br>c</></>",
            "0 0 50 60, 0 0 50 20, 0 20 50 40",
        ),
        (
            "<flex;flex-direction:column;width:50px><>a</><flex:1 1 0px;min-height:0>b<br>c</></>",
            "0 0 50 20, 0 0 50 20, 0 20 50 0",
        ),
        (
            "<flex;flex-direction:column;width:50px><height:10px;flex-basis:40%></><height:10px;flex-basis:40%>b</></>",
            "0 0 50 20, 0 0 50 0, 0 0 50 20",
        ),
        (
            "<flex;flex-direction:column;width:50px;height:100px><flex:0 0 40%></><flex:1></></>",
            "0 0 50 100, 0 0 50 40, 0 40 50 60",
        ),
        (
            "<flex;flex-direction:column;width:50px;min-height:100px><>a</><flex:1></></>",
            "0 0 50 100, 0 0 50 20, 0 20 50 80",
        ),
        (
            "<flex;flex-direction:column;width:50px;max-height:50px><height:80px></><height:20px></></>",
            "0 0 50 50, 0 0 50 40, 0 40 50 10",
        ),
    ]);
}

#[test]
fn gaps_and_lines() {
    check(&[
        (
            "<flex;width:100px;gap:3px 10px;flex-wrap:wrap><width:46px;height:9px></><width:46px;height:9px></></>",
            "0 0 100 21, 0 0 46 9, 0 12 46 9",
        ),
        (
            "<flex;width:100px;gap:3px 10px;justify-content:flex-end><width:20px;height:9px></><width:20px></></>",
            "0 0 100 9, 50 0 20 9, 80 0 20 9",
        ),
        (
            "<flex;width:100px;gap:3px 10px><flex:1></><flex:1></></>",
            "0 0 100 0, 0 0 45 0, 55 0 45 0",
        ),
        (
            "<flex;width:100px;height:50px;flex-direction:column;gap:3px 10px><flex:1></><flex:1></></>",
            "0 0 100 50, 0 0 100 23.5, 0 26.5 100 23.5",
        ),
        (
            "<flex;flex-wrap:wrap;width:100px;gap:10px><width:45px;height:5px></><width:45px;height:15px></><width:45px;height:5px></></>",
            "0 0 100 30, 0 0 45 5, 55 0 45 15, 0 25 45 5",
        ),
        (
            "<flex;flex-wrap:wrap;width:100px;gap:10px><width:46px;height:5px></><width:45px;height:15px></><width:45px></></>",
            "0 0 100 30, 0 0 46 5, 0 15 45 15, 55 15 45 15",
        ),
        (
            "<flex;width:200px;gap:20% 10%><width:10px;height:10px></><width:10px></></>",
            "0 0 200 10, 0 0 10 10, 30 0 10 10",
        ),
        // Percentages between lines are of the height, if it is known.
        (
            "<flex;flex-wrap:wrap;width:20px;height:100px;gap:20% 10%><width:20px;height:10px></><width:20px></></>",
            "0 0 20 100, 0 0 20 10, 0 65 20 35",
        ),
        (
            "<flex;flex-wrap:wrap;width:20px;gap:20% 10%><width:20px;height:10px></><width:20px;height:10px></></>",
            "0 0 20 20, 0 0 20 10, 0 10 20 10",
        ),
        // The lines share what is left, and one line of a container that wraps is still a line.
        (
            "<flex;flex-wrap:wrap;width:50px;height:100px><width:50px;height:10px></><width:50px>a</><width:20px;align-self:flex-end>b</></>",
            "0 0 50 100, 0 0 50 10, 0 26.7 50 36.7, 0 80 20 20",
        ),
        (
            "<flex;flex-wrap:wrap;width:50px;height:30px><width:50px;height:40px></><width:50px;height:50px></></>",
            "0 0 50 30, 0 0 50 40, 0 40 50 50",
        ),
        (
            "<flex;width:50px;height:30px;align-items:center><width:50px;height:40px></></>",
            "0 0 50 30, 0 -5 50 40",
        ),
        (
            "<flex;flex-wrap:wrap;width:50px;min-height:60px;align-items:flex-end><width:20px;height:10px></></>",
            "0 0 50 60, 0 50 20 10",
        ),
        (
            "<flex;width:50px;min-height:60px;max-height:80px><width:20px;height:10px></><></></>",
            "0 0 50 60, 0 0 20 10, 20 0 0 60",
        ),
        (
            "<flex;width:50px;max-height:30px><height:40px;width:10px></><></></>",
            "0 0 50 30, 0 0 10 40, 10 0 0 30",
        ),
        (
            "<flex;flex-wrap:wrap;flex-direction:column;width:100px;height:50px><height:30px></><height:30px></><height:10px;width:20px></></>",
            "0 0 100 50, 0 0 40 30, 40 0 60 30, 40 30 20 10",
        ),
        (
            "<flex;flex-wrap:wrap;flex-direction:column;width:100px;max-height:50px><height:30px></><height:30px>aaa</></>",
            "0 0 100 30, 0 0 35 30, 35 0 65 30",
        ),
        (
            "<flex;flex-wrap:wrap;flex-direction:column;width:100px><height:30px></><height:30px>aaa</></>",
            "0 0 100 60, 0 0 100 30, 0 30 100 30",
        ),
    ]);
}

/// What does not fit leaves the container at both edges, or at its end.
#[test]
fn where_items_go() {
    check(&[
        (
            "<flex;width:100px;height:9px;justify-content:flex-end><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 50 0 20 9, 70 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:flex-end><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, -20 0 90 9, 70 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:flex-end;flex-direction:row-reverse><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 30 0 20 9, 0 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:flex-end;flex-direction:row-reverse><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 30 0 90 9, 0 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:center><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 25 0 20 9, 45 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:center><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, -10 0 90 9, 80 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:center;flex-direction:row-reverse><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 55 0 20 9, 25 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:center;flex-direction:row-reverse><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 20 0 90 9, -10 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-between><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 0 0 20 9, 70 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-between><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 0 0 90 9, 90 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-between;flex-direction:row-reverse><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 80 0 20 9, 0 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-between;flex-direction:row-reverse><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 10 0 90 9, -20 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-around><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 12.5 0 20 9, 57.5 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-around><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 0 0 90 9, 90 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-around;flex-direction:row-reverse><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 67.5 0 20 9, 12.5 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-around;flex-direction:row-reverse><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 30 0 90 9, 0 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-evenly><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 16.7 0 20 9, 53.3 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-evenly><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 0 0 90 9, 90 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-evenly;flex-direction:row-reverse><flex:none;width:20px></><flex:none;width:30px></></>",
            "0 0 100 9, 63.3 0 20 9, 16.7 0 30 9",
        ),
        (
            "<flex;width:100px;height:9px;justify-content:space-evenly;flex-direction:row-reverse><flex:none;width:90px></><flex:none;width:30px></></>",
            "0 0 100 9, 30 0 90 9, 0 0 30 9",
        ),
        (
            "<flex;flex-direction:column-reverse;width:9px;height:100px;justify-content:space-around><flex:none;height:90px></><flex:none;height:30px></></>",
            "0 0 9 100, 0 30 9 90, 0 0 9 30",
        ),
        (
            "<flex;width:100px;justify-content:space-between><width:20px;height:9px></></>",
            "0 0 100 9, 0 0 20 9",
        ),
        (
            "<flex;flex-wrap:wrap;flex-direction:row-reverse;width:50px><width:30px;height:9px></><width:30px;height:9px></><width:10px;height:9px></></>",
            "0 0 50 18, 20 0 30 9, 20 9 30 9, 10 9 10 9",
        ),
        (
            "<flex;height:50px;align-items:center><width:10px;height:10px></><width:10px;height:70px></><width:10px;align-self:flex-end;margin-bottom:5px>a</><width:10px;align-self:stretch></></>",
            "0 0 400 50, 0 20 10 10, 10 -10 10 70, 20 25 10 20, 30 0 10 50",
        ),
        (
            "<flex;flex-direction:column;width:50px;align-items:flex-end><width:10px;height:10px></><>aa</><width:70px;height:5px></><align-self:center>aa</><align-self:stretch;margin:0 5px>a</></>",
            "0 0 50 75, 40 0 10 10, 30 10 20 20, -20 30 70 5, 15 35 20 20, 5 55 40 20",
        ),
        (
            "<flex><position:relative;top:3px;left:10px;width:10px;height:10px></><width:10px></></>",
            "0 0 400 10, 10 3 10 10, 10 0 10 10",
        ),
    ]);
}

#[test]
fn edges_count() {
    check(&[
        (
            "<flex;width:100px><width:90px;padding:0 10px></></>",
            "0 0 100 0, 10 0 80 0",
        ),
        (
            "<flex;width:60px;flex-direction:column><>aa bb cc</><margin-left:20px;align-self:flex-start>aa bb cc</><padding:10% 0>aa bb</></>",
            "0 0 60 132, 0 0 60 40, 20 40 40 60, 0 106 60 20",
        ),
        (
            "<flex;width:60px;flex-direction:column><><padding-top:10%>aa bb cc</></><height:9px></></>",
            "0 0 60 55, 0 0 60 46, 0 6 60 40, 0 46 60 9",
        ),
        (
            "<flex;width:100px;height:60px><border:solid;border-width:1px 2px 3px 4px;padding:5px 6px 7px 8px;margin:9px 10px 11px 12px;box-sizing:border-box;width:50px;max-height:35px>a</><flex:1></></>",
            "0 0 100 60, 24 15 30 19, 72 0 28 60",
        ),
        (
            "<flex;width:100px;height:60px><border:solid;border-width:1px 2px 3px 4px;padding:5px 6px 7px 8px;margin:9px 10px 11px 12px></><flex:1></></>",
            "0 0 100 60, 24 15 0 24, 42 0 58 60",
        ),
        (
            "<flex;width:100px;height:100px;flex-direction:column><border:solid;border-width:1px 2px 3px 4px;padding:5px 6px 7px 8px;margin:9px 10px 11px 12px></><flex:1></></>",
            "0 0 100 100, 24 15 58 0, 0 36 100 64",
        ),
        (
            "<flex;width:100px;height:100px;flex-direction:column;align-items:flex-end><border:solid;border-width:1px 2px 3px 4px;padding:5px 6px 7px 8px;margin:9px 10px 11px 12px;box-sizing:border-box;height:50px;max-width:35px>a</><flex:1>bb</></>",
            "0 0 100 100, 72 15 10 34, 80 70 20 30",
        ),
    ]);
}

#[test]
fn stretched_items() {
    check(&[
        (
            "<flex;height:50px><margin:5px 0;padding:3px>a</><height:10px></><max-height:20px>a</><min-height:70px>a</></>",
            "0 0 400 50, 3 8 10 34, 16 0 0 10, 16 0 10 20, 26 0 10 70",
        ),
        (
            "<flex;height:50px><box-sizing:border-box;padding:3px;max-height:20px>a</><height:50%></></>",
            "0 0 400 50, 3 3 10 14, 16 0 0 25",
        ),
        // Percentages inside see that height.
        (
            "<flex;height:50px><width:10px><height:50%></></><width:10px;height:20px><height:50%></></><width:10px;align-self:flex-start><height:50%>a</></></>",
            "0 0 400 50, 0 0 10 50, 0 0 10 25, 10 0 10 20, 10 0 10 10, 20 0 10 20, 20 0 10 20",
        ),
        (
            "<flex><width:10px><height:50%></></><width:10px;height:20px></></>",
            "0 0 400 20, 0 0 10 20, 0 0 10 10, 10 0 10 20",
        ),
        (
            "<flex;height:60px;width:200px><width:10px;height:50%><height:50%>a</></><position:relative;top:10%;width:10px></></>",
            "0 0 200 60, 0 0 10 30, 0 0 10 15, 10 6 10 60",
        ),
        (
            "<flex;height:20px><flex;width:30px;align-items:flex-end><width:5px;height:5px></></></>",
            "0 0 400 20, 0 0 30 20, 0 15 5 5",
        ),
        (
            "<flex;flex-direction:column;width:50px><margin:0 5px>a</><max-width:20px>a</><min-width:70px>a</><width:auto;margin-left:auto>a</></>",
            "0 0 50 80, 5 0 40 20, 0 20 20 20, 0 40 70 20, 40 60 10 20",
        ),
    ]);
}

/// They take what is left before `justify-content` and `align-self` do, but give nothing.
#[test]
fn auto_margins() {
    check(&[
        (
            "<flex;width:100px;justify-content:center><width:10px;height:9px></><width:10px;margin-left:auto></><width:10px></></>",
            "0 0 100 9, 0 0 10 9, 80 0 10 9, 90 0 10 9",
        ),
        (
            "<flex;width:100px><width:10px;height:9px;margin:0 auto></><width:20px;margin-left:auto></></>",
            "0 0 100 9, 23.3 0 10 9, 80 0 20 9",
        ),
        (
            "<flex;width:100px;flex-direction:row-reverse><width:10px;height:9px;margin-left:auto></><width:20px></></>",
            "0 0 100 9, 90 0 10 9, 0 0 20 9",
        ),
        (
            "<flex;width:100px;height:50px;align-items:flex-end><width:10px;margin:auto>a</><width:10px;margin-top:auto>a</><width:10px;margin-bottom:auto>a</></>",
            "0 0 100 50, 35 15 10 20, 80 30 10 20, 90 0 10 20",
        ),
        (
            "<flex;width:20px;justify-content:flex-end><flex:none;width:30px;height:9px;margin-right:auto></></>",
            "0 0 20 9, -10 0 30 9",
        ),
        (
            "<flex;height:10px><width:10px;height:30px;margin:auto 0></><width:10px;height:30px;margin-top:auto></></>",
            "0 0 400 10, 0 0 10 30, 10 0 10 30",
        ),
        (
            "<flex;width:50px;flex-direction:column;height:60px><height:10px;margin:auto></><height:10px;width:5px></></>",
            "0 0 50 60, 25 20 0 10, 0 50 5 10",
        ),
        (
            "<flex;width:50px;flex-direction:column><width:70px;height:10px;margin:0 auto></><height:10px;margin:0 auto>a</></>",
            "0 0 50 20, 0 0 70 10, 20 10 10 10",
        ),
        (
            "<flex;align-items:baseline><margin-bottom:auto>a</><padding-top:7px>a</><width:5px;height:5px></></>",
            "0 0 400 27, 0 0 10 20, 10 7 10 20, 20 17 5 5",
        ),
        // Nor does the baseline of an item with one move the others.
        (
            "<flex;align-items:baseline><margin-bottom:auto;padding-top:9px>a</><>b</></>",
            "0 0 400 29, 0 9 10 20, 10 0 10 20",
        ),
    ]);
}

#[test]
fn baselines() {
    check(&[
        (
            "<flex;align-items:baseline><>a</><padding-top:20px>b</><margin-top:7px>c<br>d</><width:5px;height:30px></></>",
            "0 0 400 60, 0 20 10 20, 10 20 10 20, 20 20 10 40, 30 5 5 30",
        ),
        (
            "<flex;align-items:baseline><height:5px>a</><margin-bottom:9px;width:5px;height:3px></></>",
            "0 0 400 24, 0 0 10 5, 10 12 5 3",
        ),
        (
            "<flex;width:100px;align-items:baseline><margin-left:auto>a</><padding-top:9px>b</></>",
            "0 0 100 29, 80 9 10 20, 90 9 10 20",
        ),
        (
            "<flex;align-items:baseline><width:5px;height:5px;padding:3px 0 4px;margin:1px 0 2px></><>a</></>",
            "0 0 400 20, 0 6 5 5, 5 0 10 20",
        ),
        (
            "<flex;align-items:baseline;height:90px><>a</><padding-top:20px>b</><width:5px></></>",
            "0 0 400 90, 0 20 10 20, 10 20 10 20, 20 35 5 0",
        ),
        (
            "<flex;align-items:baseline;flex-wrap:wrap;width:20px><>a</><padding-top:20px>b</><>c</><padding-top:9px>d</></>",
            "0 0 20 69, 0 20 10 20, 10 20 10 20, 0 49 10 20, 10 49 10 20",
        ),
        (
            "<flex><align-self:baseline>a</><padding-top:9px;align-self:baseline>b</><>c</></>",
            "0 0 400 29, 0 9 10 20, 10 9 10 20, 20 0 10 29",
        ),
        // In a column the left edges are in line.
        (
            "<flex;flex-direction:column;align-items:baseline><margin-left:5px>a</><margin-left:-9px>b</><padding-left:9px>c</><align-self:flex-start>d</></>",
            "0 0 400 80, 5 0 10 20, 5 20 10 20, 14 40 10 20, 0 60 10 20",
        ),
        (
            "<flex;flex-direction:column;width:100px;height:40px;flex-wrap:wrap;align-items:baseline><margin-left:5px>a</><>b</><>c</></>",
            "0 0 100 40, 5 0 10 20, 5 20 10 20, 52.5 0 10 20",
        ),
    ]);
}

/// That of the first line, or else of its item that is nearest to the left or top edge (§8.5).
#[test]
fn the_baseline_of_a_container() {
    check(&[
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex><padding-top:9px>a</><>b</></></>",
            "0 0 400 50, 0 30 10 20, 10 21 20 29, 10 30 10 20, 20 21 10 29",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex><padding-top:9px>a</><align-self:baseline>b</></></>",
            "0 0 400 59, 0 30 10 20, 10 30 20 29, 10 39 10 20, 20 30 10 20",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;flex-direction:row-reverse><padding-top:9px>a</><>b</></></>",
            "0 0 400 59, 0 30 10 20, 10 30 20 29, 20 39 10 20, 10 30 10 29",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;flex-direction:column><padding-top:9px>a</><>b</></></>",
            "0 0 400 70, 0 30 10 20, 10 21 10 49, 10 30 10 20, 10 50 10 20",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;flex-direction:column-reverse><padding-top:9px>a</><>b</></></>",
            "0 0 400 79, 0 30 10 20, 10 30 10 49, 10 59 10 20, 10 30 10 20",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;flex-wrap:wrap;width:10px;align-items:baseline><padding-top:9px>a</><>b</></></>",
            "0 0 400 70, 0 30 10 20, 10 21 10 49, 10 30 10 20, 10 50 10 20",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;width:5px;height:12px></></>",
            "0 0 400 50, 0 30 10 20, 10 33 5 12",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex><width:5px;height:12px;margin:4px></></></>",
            "0 0 400 50, 0 30 10 20, 10 29 13 20, 14 33 5 12",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;height:60px;align-items:center><>a</></></>",
            "0 0 400 70, 0 30 10 20, 10 10 10 60, 10 30 10 20",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex><margin:4px 0 7px>a</></></>",
            "0 0 400 57, 0 30 10 20, 10 26 10 31, 10 30 10 20",
        ),
        // Who measures a container has the baseline of an item that is stretched to its height.
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;height:60px><padding-top:9px>a</></></>",
            "0 0 400 81, 0 30 10 20, 10 21 10 60, 10 30 10 51",
        ),
        // On a line, where it is only placed, it is the one of the item as high as it is then.
        (
            "<display:inline-block;width:5px;height:5px></><inline-flex;height:60px><padding-top:9px>a</></>",
            "0 19 5 5, 5 0 10 60, 5 9 10 51",
        ),
        (
            "<display:inline-block;width:5px;height:5px></><inline-flex;height:60px><flex;align-items:center><>a</></></>",
            "0 30 5 5, 5 0 10 60, 5 0 10 60, 5 20 10 20",
        ),
        // The baseline of an item with a height of its own is known before it is placed.
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;flex-direction:column><flex;height:50px;align-items:flex-end>a</></></>",
            "0 0 400 50, 0 30 10 20, 10 0 10 50, 10 0 10 50",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><flex;flex-direction:column><flex;min-height:50px;align-items:center>a</></></>",
            "0 0 400 65, 0 30 10 20, 10 15 10 50, 10 15 10 50",
        ),
        (
            "<flex;align-items:baseline><padding-top:30px>x</><display:inline-block><flex;height:50px;align-items:center><>a</></></></>",
            "0 0 400 65, 0 30 10 20, 10 15 10 50, 10 15 10 50, 10 30 10 20",
        ),
    ]);
}

/// A percentage in an item of a column without a height is of a base size that is known (§9.8).
#[test]
fn heights_that_are_known_inside() {
    check(&[
        (
            "<flex;flex-direction:column><><height:50%>a</></></>",
            "0 0 400 20, 0 0 400 20, 0 0 400 20",
        ),
        (
            "<flex;flex-direction:column><flex><height:50%>a</></></>",
            "0 0 400 20, 0 0 400 20, 0 0 10 20",
        ),
        (
            "<flex;flex-direction:column><height:50px><height:50%>a</></></>",
            "0 0 400 50, 0 0 400 50, 0 0 400 25",
        ),
        (
            "<flex;flex-direction:column;max-height:30px><height:50px><height:50%>a</></></>",
            "0 0 400 30, 0 0 400 30, 0 0 400 15",
        ),
        (
            "<flex;flex-direction:column;max-height:30px><min-height:0><height:50%>a</><>b</></></>",
            "0 0 400 30, 0 0 400 30, 0 0 400 20, 0 20 400 20",
        ),
        (
            "<flex;flex-direction:column><flex-basis:10px><height:50%>a</></></>",
            "0 0 400 20, 0 0 400 20, 0 0 400 10",
        ),
        (
            "<flex;flex-direction:column;height:80px><><height:50%>a</></></>",
            "0 0 400 80, 0 0 400 20, 0 0 400 10",
        ),
        (
            "<flex;flex-direction:column;min-height:80px><flex-grow:1><height:50%>a</></></>",
            "0 0 400 80, 0 0 400 80, 0 0 400 20",
        ),
        (
            "<flex;flex-direction:column;min-height:80px><flex;flex-grow:1;align-items:center><height:5px;width:5px></></></>",
            "0 0 400 80, 0 0 400 80, 0 37.5 5 5",
        ),
        (
            "<flex;flex-direction:column><flex;height:50px;flex-basis:10%;align-items:flex-end;width:20px><>a</></></>",
            "0 0 400 20, 0 0 20 20, 0 0 10 20",
        ),
        // An item that shrinks to the height of its content is as high as another one.
        (
            "<flex;flex-direction:column;max-height:50px><height:40px;flex-shrink:0>a</><flex;height:120px><>b</></></>",
            "0 0 400 50, 0 0 400 40, 0 40 400 20, 0 40 10 20",
        ),
        // The minimum of the container is known before its items are.
        (
            "<height:100px><flex;min-height:100%;align-items:center><>a</></></>",
            "0 0 400 100, 0 0 400 100, 0 40 10 20",
        ),
        // A row that wraps in one that does not.
        (
            "<flex;flex-direction:column;align-items:flex-start;width:50px><flex;flex-wrap:wrap><>aaa</><>bbb</></><>c</></>",
            "0 0 50 60, 0 0 50 40, 0 0 30 20, 0 20 30 20, 0 40 10 20",
        ),
    ]);
}

/// They are where they would be as the only item (§4.1).
#[test]
fn children_out_of_the_flow() {
    check(&[
        (
            "<flex;position:relative;width:100px;height:50px;><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 0 0 30 50, 4 1 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;justify-content:flex-end><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 70 0 30 50, 78 1 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;justify-content:center;align-items:center><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 35 25 30 0, 41 19 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;justify-content:space-between><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 0 0 30 50, 4 1 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;justify-content:space-around;align-items:flex-end><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 35 50 30 0, 41 37 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;justify-content:space-evenly;align-items:baseline><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 35 0 30 0, 41 1 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;flex-direction:row-reverse><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 70 0 30 50, 78 1 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;flex-direction:row-reverse;justify-content:flex-end><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 0 0 30 50, 4 1 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;flex-direction:column;justify-content:center;align-items:flex-end><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 70 25 30 0, 78 19 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;flex-direction:column-reverse;align-items:center><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 35 50 30 0, 41 37 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;flex-direction:column-reverse;justify-content:space-between><width:30px></><abs;width:20px;height:10px;margin:1px 2px 3px 4px></></>",
            "0 0 100 50, 0 50 30 0, 4 37 20 10",
        ),
        (
            "<flex;position:relative;width:100px;height:50px;align-items:center><abs;align-self:flex-end>a</><abs;align-self:stretch>a</><abs;align-self:baseline>a</><abs;bottom:1px>aa</><width:9px;height:9px></></>",
            "0 0 100 50, 0 30 10 20, 0 0 10 20, 0 0 10 20, 0 29 20 20, 0 20.5 9 9",
        ),
        (
            "<flex;position:relative;width:50px;height:50px;padding:5px;justify-content:center><abs>aa bb cc</></>",
            "5 5 50 50, 0 5 60 40",
        ),
    ]);
}

/// They keep their ratio.
#[test]
fn images() {
    check(&[
        ("<flex;height:50px><i ></>", "0 0 400 50, 0 0 100 50"),
        (
            "<flex;height:50px;align-items:flex-start><i ></>",
            "0 0 400 50, 0 0 40 20",
        ),
        (
            "<flex;height:50px><i width:20px></><i height:30px></></>",
            "0 0 400 50, 0 0 20 50, 0 50 60 30",
        ),
        (
            "<flex><i ><height:60px;width:10px></></>",
            "0 0 400 60, 0 0 40 60, 40 0 10 60",
        ),
        (
            "<flex;width:50px><i ><i height:40px></>",
            "0 0 50 40, 0 0 40 40, 40 0 80 40",
        ),
        (
            "<flex;width:50px><i flex-grow:1></>",
            "0 0 50 25, 0 0 50 25",
        ),
        (
            "<flex;width:100px;height:9px><i min-width:60px;flex-grow:.5></>",
            "0 0 100 9, 0 0 60 9",
        ),
        (
            "<flex;width:30px;align-items:flex-start><i min-width:0></>",
            "0 0 30 15, 0 0 30 15",
        ),
        (
            "<flex;flex-direction:column;width:100px><i ></>",
            "0 0 100 50, 0 0 100 50",
        ),
        (
            "<flex;flex-direction:column;width:100px;align-items:flex-start><i ><i height:30px><i width:30px></>",
            "0 0 100 65, 0 0 40 20, 0 20 60 30, 0 50 30 15",
        ),
        (
            "<flex;flex-direction:column;width:100px;height:30px;align-items:center><i ><i min-height:0></>",
            "0 0 100 30, 30 0 40 20, 40 20 20 10",
        ),
        (
            "<flex;flex-direction:column;width:100px;height:60px;align-items:flex-start><i flex-grow:1><i height:10px;flex-grow:1></>",
            "0 0 100 60, 0 0 70 35, 0 35 50 25",
        ),
        (
            "<flex;flex-wrap:wrap;width:100px><i ><i ><i ></>",
            "0 0 100 40, 0 0 40 20, 40 0 40 20, 0 20 40 20",
        ),
        (
            "<flex;align-items:baseline><i ><>a</></>",
            "0 0 400 25, 0 0 40 20, 40 5 10 20",
        ),
        (
            "<flex;height:50px><i padding:5px;margin:2px></>",
            "0 0 400 50, 7 7 72 36",
        ),
    ]);
}

#[test]
fn what_is_an_item() {
    check(&[
        (
            "<flex;width:200px>aa <>bb</> cc <span>dd</span><float:left>ee</><display:inline-block>ff</> </>",
            "0 0 200 20, 20 0 20 20, 60 0 20 20, 80 0 20 20, 100 0 20 20",
        ),
        (
            "<flex;width:200px><>a</>b<br>c<>d</><br></>",
            "0 0 200 40, 0 0 10 40, 20 0 10 40",
        ),
        (
            "<>a <inline-flex;height:30px;align-items:center><>b</></> c</>",
            "0 0 400 30, 20 0 10 30, 20 5 10 20",
        ),
        (
            "<>a <inline-flex;flex-direction:column><>bb</><>c</></></>",
            "0 0 400 40, 20 0 20 40, 20 0 20 20, 20 20 20 20",
        ),
        (
            "<inline-flex><padding:0 10%;height:9px></><margin-left:20px>c</></>",
            "0 6 30 20, 3 6 0 9, 26 6 10 20",
        ),
        (
            "<flex;width:100px><width:50px;margin:10% 0><float:left;height:30px;width:9px></></></>",
            "0 0 100 50, 0 10 50 30, 0 10 9 30",
        ),
        (
            "<flex;margin:7px 0><margin:9px 0>a</></>",
            "0 7 400 38, 0 16 10 20",
        ),
    ]);
}

/// Boxes as deep as the HTML parser lets them be, with one item and with three. What takes twice the
/// time for each of them does not end.
#[test]
fn deep_containers_take_linear_time() {
    let column = "flex-direction:column";
    let wraps = "flex-direction:column;flex-wrap:wrap";
    let middle = "align-items:center;justify-content:center";
    let column_middle = "flex-direction:column;align-items:center";
    let shares = "flex-direction:column;flex:1 1 0%;max-height:90%";
    let kinds: [&[&str]; 9] = [
        &[""],
        &[column],
        &[wraps],
        &["flex-wrap:wrap"],
        &["display:inline-flex"],
        &[column_middle, middle],
        &[shares],
        &["height:100%", "align-items:baseline"],
        &[
            wraps,
            middle,
            "display:inline-flex",
            column,
            "display:block",
            "float:left",
        ],
    ];
    for kind in kinds {
        for beside in ["", "<div>a</div><div>b c</div>"] {
            let mut html = String::new();
            for style in kind.iter().cycle().take(508) {
                html += &format!("<div style='{style}'>{beside}");
            }
            let tree = lay_out(&(html + "x"), "body{margin:0} div{display:flex}");
            assert!(tree.page_height() >= 19.0, "{kind:?}");
        }
    }
}

/// Factors and sizes whose sums are not numbers end, too.
#[test]
fn huge_factors_end() {
    for style in [
        "flex:3e38 1 3e38px",
        "flex:0 3e38 3e38px",
        "flex:3e38 3e38 0;max-width:9px",
        "flex:1 1 0;min-width:3e38px;margin:0 3e38px",
    ] {
        for of in ["", "flex-direction:column;height:9px", "flex-wrap:wrap"] {
            let items = format!("<div style='{style}'>a</div>").repeat(5);
            lay_out(&format!("<div style='display:flex;{of}'>{items}</div>"), "");
        }
    }
}

/// The width of a box around an image that is as high as it, whoever decides that height.
#[test]
fn images_as_high_as_what_holds_them() {
    check(&[
        // Its insets do.
        (
            "<position:relative;height:100px><abs;top:2px;bottom:5px><i height:100%></></>",
            "0 0 400 100, 0 2 186 93, 0 2 186 93",
        ),
        // The line it is stretched to does.
        (
            "<flex;height:69px><flex;min-height:50px>a<i height:100%></></>",
            "0 0 400 69, 0 0 148 69, 10 0 138 69",
        ),
        // A limit does, which was left out while the content of the row was measured.
        (
            "<height:100px><flex;flex-direction:column;border:2px solid;height:60%><inline-flex;height:80px;max-height:55px><float:left><i height:100%></></></></>",
            "0 0 400 100, 2 2 396 60, 2 2 396 55, 2 2 110 55, 2 2 110 55",
        ),
    ]);
}

/// The first of each item's places and sizes on the axis across the page, in 1/64 px as in Chrome.
#[test]
fn shares_are_whole_64ths() {
    let items = |n: usize, style: &str| format!("<p style='{style}'></p>").repeat(n);
    let seven = "width:7px;flex:none";
    for (style, inside, want) in [
        // They add up to the width.
        ("", items(3, "flex:1"), "0 2133, 2133 2134, 4267 2133"),
        (
            "",
            ["70", "31", "50"]
                .map(|w| items(1, &format!("width:{w}px")))
                .concat(),
            "0 2967, 2967 1314, 4281 2119",
        ),
        // Factors under 1 take a part, which is cut.
        ("", items(1, "flex:.3333 0 0px"), "0 2133"),
        (
            "space-between",
            items(4, seven),
            "0 448, 1984 448, 3968 448, 5952 448",
        ),
        (
            "space-around",
            items(3, seven),
            "842 448, 2975 448, 5109 448",
        ),
        (
            "space-evenly",
            items(5, seven),
            "693 448, 1834 448, 2976 448, 4117 448, 5258 448",
        ),
        ("center", items(1, "width:7.02px"), "2975 449"),
        // One that is very long takes nothing from the size of the next.
        (
            "",
            items(1, "width:9000001px;flex:none") + &items(1, "width:7.02px;flex:none"),
            "0 576000060, 576000060 449",
        ),
        (
            "",
            items(3, "width:7px;margin-left:auto"),
            "1685 448, 3819 448, 5952 448",
        ),
    ] {
        let css =
            format!("body,p{{margin:0}} div{{display:flex;width:100px;justify-content:{style}}}");
        let page = build(&format!("<div>{inside}</div>"), &css);
        let boxes = page.tree.preorder().into_iter().map(|b| page.tree.get(b));
        let own = boxes.filter(|b| page.doc.tag_name(b.style.node()) == Some("p"));
        let got = own.map(|b| b.dimensions.content);
        let got: Vec<String> = got
            .map(|r| format!("{} {}", r.x * 64.0, r.width * 64.0))
            .collect();
        assert_eq!(got.join(", "), want, "{style} {inside}");
    }
}

#[test]
fn lines_and_middles_are_whole_64ths() {
    // Tops and heights in 1/64 px.
    for (css, p, n, want) in [
        (
            "flex-wrap:wrap;height:100px",
            "width:100px",
            3,
            "0 2133, 2133 2134, 4267 2133",
        ),
        (
            "align-items:center;height:21.02px",
            "width:5px;height:4px",
            1,
            "544 256",
        ),
        (
            "height:10px",
            "margin:auto;width:5px;height:3.99px",
            1,
            "192 255",
        ),
        (
            "flex-direction:column;justify-content:center;height:10px",
            "height:3.99px",
            1,
            "192 255",
        ),
    ] {
        let css = format!("body,p{{margin:0}} div{{display:flex;width:100px;{css}}} p{{{p}}}");
        let page = build(&format!("<div>{}</div>", "<p></p>".repeat(n)), &css);
        let boxes = page.tree.preorder().into_iter().map(|b| page.tree.get(b));
        let own = boxes.filter(|b| page.doc.tag_name(b.style.node()) == Some("p"));
        let got = own.map(|b| b.dimensions.content);
        let got: Vec<String> = got
            .map(|r| format!("{} {}", r.y * 64.0, r.height * 64.0))
            .collect();
        assert_eq!(got.join(", "), want, "{css}");
    }
}

/// The width that a flex container in another one has of its content is not negative (Chrome).
#[test]
fn negative_margins_make_no_negative_width() {
    for (css, x) in [("", 0.0), ("flex-direction:column", 0.0), ("flex-wrap:wrap", 0.0), ("padding:0 3px", 6.0)] {
        for width in [0, 300] {
            let css = format!(
                "body,p{{margin:0}} #o{{float:left;display:flex}} #f{{display:flex;{css}}} #w{{width:{width}px}} \
                 b{{flex:none;width:7px}} p{{width:5px;margin-left:-20px}}"
            );
            let page = build("<div id=w><div id=o><div id=f><p></p></div><b id=n></b></div></div>", &css);
            assert_eq!((page.content("n").x, page.content("o").width), (x, x + 7.0), "{css}");
        }
    }
}
