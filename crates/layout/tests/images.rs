// Ported from starfish-rs crates/layout/src/lib.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The boxes of `<img>`.

use starfish_css::parse_stylesheet;
use starfish_dom::Document;
use starfish_layout::{
    BoxKind, BoxTree, DefaultMeasurer, ImageSizes, LayoutBox, NodeId, Rect, Viewport, layout,
};
use starfish_style::style_tree;

/// `html` with each `<img src=img>` 40 x 20 px. The others are broken.
fn page(html: &str, css: &str) -> (Document, BoxTree) {
    let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
    let css = format!("body,p{{margin:0}} {css}");
    let styled = style_tree(&doc, &[parse_stylesheet(&css)]);
    let mut images = ImageSizes::new();
    for node in (0..doc.len()).map(NodeId::from_index) {
        if doc.get_attribute(node, "src") == Some("img") {
            images.set(node, 40.0, 20.0);
        }
    }
    let viewport = Viewport::from_width(800.0);
    let tree = layout(&doc, &styled, viewport, &images, &DefaultMeasurer);
    (doc, tree)
}

fn find(tree: &BoxTree, f: impl Fn(&LayoutBox) -> bool) -> Vec<&LayoutBox> {
    let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
    boxes.filter(|b| f(b)).collect()
}

/// The content area of the only image.
fn image(html: &str, css: &str) -> Rect {
    let (_, tree) = page(html, css);
    let images = find(&tree, |b| b.kind == BoxKind::Image);
    assert_eq!(images.len(), 1, "{html}");
    images[0].dimensions.content
}

fn size(html: &str, css: &str) -> (f32, f32) {
    let r = image(html, css);
    (r.width, r.height)
}

#[test]
fn img_intrinsic_size_no_attrs() {
    assert_eq!(size("<p><img src=img></p>", ""), (40.0, 20.0));
    let (_, tree) = page("<p><img src=img></p>", "");
    let lines = find(&tree, |b| b.kind == BoxKind::LineBox);
    assert!(lines[0].dimensions.content.height >= 20.0);
}

#[test]
fn img_both_attrs_used_verbatim() {
    let html = "<p><img src=img width=100 height=50></p>";
    assert_eq!(size(html, ""), (100.0, 50.0));
}

#[test]
fn img_one_attr_scales_preserving_aspect() {
    assert_eq!(size("<p><img src=img width=80></p>", ""), (80.0, 40.0));
}

#[test]
fn img_height_attr_scales_width() {
    assert_eq!(size("<p><img src=img height=10></p>", ""), (20.0, 10.0));
}

#[test]
fn img_broken_no_attrs_is_zero_box() {
    assert_eq!(size("<p><img src=missing></p>", ""), (0.0, 0.0));
    // There is no ratio to find a height with.
    assert_eq!(size("<p><img src=missing width=30></p>", ""), (30.0, 0.0));
}

#[test]
fn img_css_width_overrides_attr() {
    let html = "<p><img src=img width=10></p>";
    assert_eq!(size(html, "img{width:64px}"), (64.0, 32.0));
}

#[test]
fn img_inline_flows_in_line_with_text() {
    let html = "<p>hi <img src=img width=20 height=20> there</p>";
    let (_, tree) = page(html, "p{font-size:10px}");
    let line = find(&tree, |b| b.kind == BoxKind::LineBox)[0];
    let on_it = line.children.iter().map(|b| tree.get(*b));
    let x: Vec<(BoxKind, f32)> = on_it.map(|b| (b.kind, b.dimensions.content.x)).collect();
    // 5 px per char.
    use BoxKind::{Image, TextRun};
    assert_eq!(x, [(TextRun, 0.0), (Image, 15.0), (TextRun, 40.0)]);
}

#[test]
fn an_image_stands_on_the_baseline() {
    // With its bottom margin edge. 13 px are above the baseline (12.8, and half of the leading
    // rounded down) and the rest of 20 below.
    let html = "<p>a<img src=img></p>";
    let css =
        "p{font-size:16px;line-height:20px} img{margin:1px 0 5px;padding:2px;border:3px solid red}";
    let (_, tree) = page(html, css);
    let line = find(&tree, |b| b.kind == BoxKind::LineBox)[0];
    assert_eq!(line.baseline, 1.0 + 30.0 + 5.0);
    assert_eq!(
        image(html, css),
        Rect {
            x: 13.0,
            y: 6.0,
            width: 40.0,
            height: 20.0
        }
    );
}

#[test]
fn img_display_block_on_own_line() {
    let r = image(
        "<div><p>a</p><img src=img><p>b</p></div>",
        "img{display:block}",
    );
    assert_eq!((r.x, r.width, r.height), (0.0, 40.0, 20.0));
}

#[test]
fn img_without_src_produces_no_box() {
    let (_, tree) = page("<p><img></p>", "");
    assert!(find(&tree, |b| b.kind == BoxKind::Image).is_empty());
}

#[test]
fn an_image_decides_the_width_of_a_float() {
    let float = |html: &str, css: &str| {
        let (_, tree) = page(html, &format!("u{{float:left}} {css}"));
        find(&tree, |b| b.level == starfish_layout::Level::Float)[0]
            .dimensions
            .content
            .width
    };
    assert_eq!(float("<u><img src=img></u>", ""), 40.0);
    assert_eq!(
        float("<u><img src=img><img src=img width=10></u>", ""),
        50.0
    );
    // A percentage of that width does not count for it.
    assert_eq!(float("<u><img src=img></u>", "img{width:100%}"), 40.0);
}
