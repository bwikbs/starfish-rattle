// Ported from starfish-rs crates/layout/src/intrinsic.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Boxes as wide as their content. All numbers are those of Chrome.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{BoxKind, BoxTree, DefaultMeasurer, ImageSizes, NodeId, Viewport, layout};
use starfish_style::style_tree;

/// The border box width of a float with this content, in a box `width` px wide. `<..>` is a `<div>`
/// and `<i ..>` a 40 x 20 image, with that style; `</>` ends a `<div>`.
fn float_width(page: &str, width: i32) -> i32 {
    let html = page
        .replace("</>", "/")
        .replace("<i ", "|")
        .replace('<', "<div style='")
        .replace('|', "<img src=x style='")
        .replace('>', "'>")
        .replace('/', "</div>");
    let doc = parse(&format!("<main><section>{html}</section></main>"));
    let css =
        format!("body{{margin:0}} section{{float:left}} main{{display:block;width:{width}px}}");
    let styled = style_tree(&doc, &[parse_stylesheet(&css)]);
    let mut images = ImageSizes::new();
    for node in (0..doc.len()).map(NodeId::from_index) {
        images.set(node, 40.0, 20.0);
    }
    let viewport = Viewport::from_width(400.0);
    let tree: BoxTree = layout(&doc, &styled, viewport, &images, &DefaultMeasurer);
    let is_float = |kind: BoxKind, node: NodeId| {
        kind == BoxKind::BlockContainer && doc.tag_name(node) == Some("section")
    };
    let mut boxes = tree.preorder().into_iter().map(|b| tree.get(b));
    let found = boxes.find(|b| is_float(b.kind, b.style.node()));
    found.unwrap().dimensions.border_box().width as i32
}

/// Pages with their width where there is no room, and where there is a lot.
fn check(pages: &[(&str, i32, i32)]) {
    for (page, min, max) in pages {
        let got = (float_width(page, 0), float_width(page, 400));
        assert_eq!(got, (*min, *max), "{page}");
    }
}

/// The nine kinds of the page `floatsum`.
#[test]
fn floats_beside_each_other() {
    check(&[
        (
            "<float:left;width:30px></><float:left;width:40px></>",
            40,
            70,
        ),
        (
            "<float:left;width:30px></><float:left;clear:left;width:50px></>",
            50,
            50,
        ),
        (
            "<float:left;width:30px></><float:right;width:50px></>",
            50,
            80,
        ),
        (
            "<float:left;width:20px></><display:inline-block;width:40px></>",
            40,
            60,
        ),
        ("<float:left;width:30px></><width:40px></>", 40, 40),
        (
            "<float:left;width:30px></><display:flex;width:20px></>",
            30,
            50,
        ),
        (
            "<float:left;width:30px></><display:flex;margin-left:10px;width:16px></>",
            30,
            46,
        ),
        (
            "<float:left;width:30px></><float:right;clear:left;width:20px></><float:left;width:30px></>",
            30,
            50,
        ),
        (
            "<float:left;width:30px></><width:10px></><float:left;width:40px></>",
            40,
            40,
        ),
    ]);
}

#[test]
fn rows_of_floats() {
    check(&[
        (
            "<float:left;width:30px></><float:right;width:20px></><float:right;clear:right;width:40px></>",
            40,
            70,
        ),
        (
            "<float:left;width:30px></><float:right;width:20px></><float:right;clear:both;width:40px></>",
            40,
            50,
        ),
        (
            "<float:left;width:30px></><float:right;width:20px></><display:flex;clear:left;width:40px></>",
            40,
            60,
        ),
        (
            "<float:left;width:20px></><display:flex;margin:0 30px;width:50px></>",
            110,
            110,
        ),
        (
            "<float:left;width:20px></><display:flex;margin:0 -6px;width:50px></>",
            38,
            58,
        ),
        ("<display:flex;margin:0 -6px;width:50px></>", 38, 38),
        (
            "<float:left;width:20px;margin-left:-30px></><float:left;width:50px></>",
            50,
            50,
        ),
        (
            "<float:left;width:20px></><position:absolute;width:90px></><float:left;width:30px></>",
            30,
            50,
        ),
        (
            "<float:left;width:30px></><display:inline-block;width:20px></><width:35px></><float:left;width:20px></><display:inline-block;width:25px></>",
            35,
            50,
        ),
    ]);
}

#[test]
fn what_a_box_adds() {
    check(&[
        (
            "<width:50%;margin:0 10%;padding:0 10%><width:40px></></>",
            40,
            40,
        ),
        (
            "<margin:0 auto;padding:0 3px;border:2px solid><width:40px></></>",
            50,
            50,
        ),
        ("<width:40px><width:90px></></>", 40, 40),
        ("<width:40px;min-width:60px></>", 60, 60),
        ("<max-width:30px><width:40px></></>", 30, 30),
        ("<min-width:50%;max-width:10%><width:40px></></>", 40, 40),
        (
            "<width:40px;padding:0 5px;box-sizing:border-box></>",
            40,
            40,
        ),
        ("<margin-left:-15px;width:40px></>", 25, 25),
        ("<margin-left:-50px;width:40px></>", 0, 0),
        ("", 0, 0),
        (
            "<><float:left;width:30px></><float:left;width:40px></></><float:left;width:20px></>",
            40,
            70,
        ),
    ]);
}

#[test]
fn images_give_way_to_percentages() {
    check(&[
        ("<i display:block>", 40, 40),
        ("<i display:block;width:50%>", 0, 40),
        ("<i display:block;max-width:100%>", 0, 40),
        ("<i display:block;width:70px;margin:0 5px>", 80, 80),
        ("<i display:block;height:10px>", 20, 20),
        ("<i float:left><i float:left;max-width:100%>", 40, 80),
        ("<i display:block;max-width:30px>", 30, 30),
        ("<i display:block;min-width:50%>", 40, 40),
    ]);
}

#[test]
fn flex_items() {
    check(&[
        (
            "<display:flex><width:30px></><width:40px></><width:20px></></>",
            90,
            90,
        ),
        (
            "<display:flex;gap:9px 5px><width:30px></><width:40px></><position:absolute;width:99px></><width:20px></></>",
            100,
            100,
        ),
        (
            "<display:flex;gap:10%><width:30px></><width:40px></></>",
            70,
            70,
        ),
        (
            "<display:flex;flex-wrap:wrap;gap:5px><width:30px></><width:40px></><width:20px></></>",
            40,
            100,
        ),
        (
            "<display:flex;flex-direction:column;gap:5px><width:30px></><width:40px></><width:20px></></>",
            40,
            40,
        ),
        (
            "<display:flex;flex-direction:row-reverse><margin:0 -5px;width:30px></><width:40px></></>",
            60,
            60,
        ),
        (
            "<display:flex><float:left;width:30px></><><float:left;width:40px></><float:left;width:20px></></></>",
            70,
            90,
        ),
    ]);
}
