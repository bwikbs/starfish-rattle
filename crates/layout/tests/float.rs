// Ported from starfish-rs crates/layout/src/lib.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! `clear`, boxes beside floats, and the margins that meet there.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, BoxTree, DefaultMeasurer, ImageSizes, NodeId, Rect, Viewport, layout,
};
use starfish_style::style_tree;

/// Lay out a page `width` px wide, and give the border boxes of its elements `tag` in document
/// order. All images are 40 x 20.
fn boxes(html: &str, css: &str, tag: &str, width: f32) -> Vec<Rect> {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(css)]);
    let mut images = ImageSizes::new();
    for node in (0..doc.len()).map(NodeId::from_index) {
        if doc.tag_name(node) == Some("img") {
            images.set(node, 40.0, 20.0);
        }
    }
    let viewport = Viewport::from_width(width);
    let tree: BoxTree = layout(&doc, &styled, viewport, &images, &DefaultMeasurer);
    let all = tree.preorder().into_iter().map(|b| tree.get(b));
    all.filter(|b| matches!(b.kind, BoxKind::BlockContainer | BoxKind::Image))
        .filter(|b| doc.tag_name(b.style.node()) == Some(tag))
        .map(|b| b.dimensions.border_box())
        .collect()
}

type Area = (i32, i32, i32, i32);

/// Pages 400 px wide of `<style>..</>` boxes, and the border boxes of those with an area. All
/// numbers are those of Chrome.
fn check(pages: &[(&str, &[Area])]) {
    for (page, want) in pages {
        let html = page
            .replace("</>", "</div>")
            .replace('<', "<div style='")
            .replace('>', "'>");
        let html = html.replace("<div style='/div'>", "</div>");
        let got: Vec<Area> = boxes(&html, "body{margin:0}", "div", 400.0)
            .into_iter()
            .filter(|r| r.width > 0.0 && r.height > 0.0)
            .map(|r| (r.x as i32, r.y as i32, r.width as i32, r.height as i32))
            .collect();
        assert_eq!(&got, want, "{page}");
    }
}

/// The `<p>`s of a page 300 px wide, for the six tests of starfish-rs.
fn in_d(html: &str, css: &str) -> Vec<Rect> {
    boxes(html, &format!("body,p{{margin:0}} {css}"), "p", 300.0)
}

#[test]
fn two_left_floats_second_drops_down() {
    let css = "p{float:left;width:200px;height:30px}";
    let b = in_d("<div><p>x</p><p>y</p></div>", css);
    assert_eq!(b[0].y, 0.0);
    assert!(b[1].y >= b[0].y + b[0].height);
}

#[test]
fn two_wide_left_floats_second_drops_below() {
    let css = "p{float:left;width:400px;height:30px}";
    let b = in_d("<div><p>x</p><p>y</p></div>", css);
    assert_eq!((b[0].x, b[0].y), (0.0, 0.0));
    assert_eq!((b[1].x, b[1].y), (0.0, 30.0));
}

#[test]
fn single_float_wider_than_cb_places_at_left() {
    let css = "p{float:left;width:400px;height:30px}";
    let b = in_d("<div><p>x</p></div>", css);
    assert_eq!((b[0].x, b[0].y), (0.0, 0.0));
}

#[test]
fn clear_both_drops_below_float() {
    let css = "#f{float:left;width:80px;height:50px} #c{clear:both;height:10px}";
    let b = in_d("<div><p id=f>x</p><p id=c>y</p></div>", css);
    assert!(b[1].y >= b[0].y + b[0].height);
}

#[test]
fn non_cleared_sibling_overlaps_float_band() {
    let css = "#f{float:left;width:80px;height:50px} #n{height:10px}";
    let b = in_d("<div><p id=f>x</p><p id=n>y</p></div>", css);
    assert_eq!(b[1].y, 0.0);
}

#[test]
fn float_does_not_advance_parent_height_no_regression_inflow() {
    let b = in_d("<p>x</p><p>y</p>", "p{height:20px}");
    assert_eq!((b[0].y, b[1].y), (0.0, 20.0));
}

#[test]
fn clearance_and_margins() {
    check(&[
        (
            "<float:left;width:50px;height:30px></><clear:left;margin-top:10px;height:20px></>",
            &[(0, 0, 50, 30), (0, 30, 400, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><clear:left;margin-top:60px;height:20px></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (0, 65, 400, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><clear:left;margin-top:10px;height:20px></><height:4px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 35, 400, 20),
                (0, 55, 400, 4),
            ],
        ),
        (
            "<height:5px></><float:right;width:50px;height:30px></><clear:left;height:20px></><clear:both;height:20px></>",
            &[
                (0, 0, 400, 5),
                (350, 5, 50, 30),
                (0, 5, 400, 20),
                (0, 35, 400, 20),
            ],
        ),
        (
            "<float:left;width:50px;height:30px></><clear:left;margin-top:60px;height:20px></>",
            &[(0, 0, 50, 30), (0, 30, 400, 20)],
        ),
        (
            "<float:left;width:50px;height:30px></><margin-top:7px><clear:left;margin-top:60px;height:20px></></>",
            &[(0, 7, 50, 30), (0, 7, 400, 50), (0, 37, 400, 20)],
        ),
        (
            "<margin:7px 0 12px><float:left;width:50px;height:30px></></><clear:left;margin-top:60px;height:20px></>",
            &[(0, 12, 50, 30), (0, 42, 400, 20)],
        ),
        (
            "<float:left;width:50px;height:30px></><clear:right;margin-top:60px;height:20px></>",
            &[(0, 60, 50, 30), (0, 60, 400, 20)],
        ),
        (
            "<float:right;width:50px;height:30px></><margin-top:7px><clear:right;margin-top:60px;height:20px></></>",
            &[(350, 7, 50, 30), (0, 7, 400, 50), (0, 37, 400, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><margin-top:7px><clear:left;margin-top:60px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 65, 400, 20),
                (0, 65, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><margin-top:7px><clear:left;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 12, 400, 43),
                (0, 35, 400, 20),
            ],
        ),
        (
            "<height:5px></><margin-top:7px;padding-top:1px><float:left;width:50px;height:30px></><clear:left;margin-top:60px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 12, 400, 81),
                (0, 13, 50, 30),
                (0, 73, 400, 20),
            ],
        ),
        (
            "<height:5px></><margin:7px 0><float:left;width:50px;height:30px></></><clear:left;margin-top:60px;height:20px></>",
            &[(0, 0, 400, 5), (0, 12, 50, 30), (0, 65, 400, 20)],
        ),
        (
            "<><height:5px></><><float:left;width:50px;height:30px></></><clear:left;margin-top:60px;height:20px></></>",
            &[
                (0, 0, 400, 85),
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 65, 400, 20),
            ],
        ),
        (
            "<height:40px;border:1px solid><float:left;width:50px;height:30px></><clear:left;margin-top:60px;height:20px></></>",
            &[(0, 0, 400, 42), (1, 1, 50, 30), (1, 61, 398, 20)],
        ),
        (
            "<margin-top:9px><margin-top:20px></><><float:left;width:50px;height:30px></></><clear:left;margin-top:60px;height:20px></></>",
            &[(0, 20, 400, 50), (0, 20, 50, 30), (0, 50, 400, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><margin-top:40px><margin-top:20px><clear:left;height:20px></></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 45, 400, 20),
                (0, 45, 400, 20),
                (0, 45, 400, 20),
            ],
        ),
        (
            "<float:left;width:50px;height:30px></><padding-top:1px><clear:left;margin-top:60px;height:20px></></>",
            &[(0, 0, 50, 30), (0, 0, 400, 81), (0, 61, 400, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><margin-top:40px><clear:left;margin-top:-10px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 35, 400, 20),
                (0, 35, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><float:left;width:50px;height:10px></><clear:left;height:20px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (50, 5, 50, 10),
                (0, 35, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><clear:left><clear:left;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 35, 400, 20),
                (0, 35, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><clear:left;margin-top:3px><clear:both;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 35, 400, 20),
                (0, 35, 400, 20),
            ],
        ),
        (
            "<float:left;width:50px;height:30px></><clear:left><clear:left;margin-top:10px;height:20px></></>",
            &[(0, 0, 50, 30), (0, 30, 400, 20), (0, 30, 400, 20)],
        ),
        (
            "<float:left;width:400px;height:30px></><clear:left><display:flex;margin-top:60px;min-width:180px;height:7px></></>",
            &[(0, 0, 400, 30), (0, 30, 400, 7), (0, 30, 400, 7)],
        ),
        (
            "<float:left;width:50px;height:30px></><float:right;width:50px;height:50px></><clear:left><clear:right;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 50, 30),
                (350, 0, 50, 50),
                (0, 30, 400, 40),
                (0, 50, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><float:right;width:50px;height:50px></><clear:left><clear:right;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (350, 5, 50, 50),
                (0, 35, 400, 40),
                (0, 55, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><float:right;width:50px;height:50px></><clear:left;margin-top:3px><clear:right;margin-top:60px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (350, 5, 50, 50),
                (0, 65, 400, 20),
                (0, 65, 400, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><float:right;width:50px;height:35px></><clear:left><clear:right;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (350, 5, 50, 35),
                (0, 35, 400, 25),
                (0, 40, 400, 20),
            ],
        ),
        (
            "<float:left;width:50px;height:30px></><float:right;width:50px;height:35px></><clear:left><clear:right;margin-top:10px;height:20px></></>",
            &[
                (0, 0, 50, 30),
                (350, 0, 50, 35),
                (0, 30, 400, 25),
                (0, 35, 400, 20),
            ],
        ),
    ]);
}

/// Those of an empty box with clearance stay in the box around it, and go on to the next one.
#[test]
fn margins_after_clearance() {
    check(&[
        (
            "<><float:left;width:50px;height:30px></><clear:left></></><height:4px></>",
            &[(0, 0, 400, 30), (0, 0, 50, 30), (0, 30, 400, 4)],
        ),
        (
            "<><float:left;width:50px;height:30px></><clear:left;margin:10px 0 20px></></><height:4px></>",
            &[(0, 0, 400, 40), (0, 0, 50, 30), (0, 40, 400, 4)],
        ),
        (
            "<height:5px></><><float:left;width:50px;height:30px></><height:4px></><clear:left;margin:10px 0 20px></><margin-top:30px></></><height:4px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 400, 50),
                (0, 5, 50, 30),
                (0, 5, 400, 4),
                (0, 55, 400, 4),
            ],
        ),
        (
            "<height:5px></><><float:left;width:50px;height:30px></><height:4px></><clear:left;margin:10px 0 20px></><margin-bottom:9px;height:1px></></><height:4px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 400, 41),
                (0, 5, 50, 30),
                (0, 5, 400, 4),
                (0, 45, 400, 1),
                (0, 55, 400, 4),
            ],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><height:4px></><clear:left;margin:10px 0 -7px></><height:4px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 50, 30),
                (0, 5, 400, 4),
                (0, 28, 400, 4),
            ],
        ),
        (
            "<height:5px;margin-bottom:9px></><float:left;width:50px;height:30px></><clear:left;margin:3px 0 4px></><height:4px></>",
            &[(0, 0, 400, 5), (0, 14, 50, 30), (0, 45, 400, 4)],
        ),
    ]);
}

#[test]
fn a_formatting_context_beside_floats() {
    check(&[
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;height:20px></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (50, 5, 350, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;height:20px;margin:0 70px></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (70, 5, 260, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;height:20px;margin:0 20px></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (50, 5, 330, 20)],
        ),
        (
            "<height:5px></><float:right;width:50px;height:30px></><display:flex;height:20px;margin:0 20px></>",
            &[(0, 0, 400, 5), (350, 5, 50, 30), (20, 5, 330, 20)],
        ),
        (
            "<height:5px></><float:right;width:50px;height:30px></><display:flex;height:20px;margin:0 -20px></>",
            &[(0, 0, 400, 5), (350, 5, 50, 30), (0, 5, 350, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;width:90px;height:20px;margin:0 auto></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (180, 5, 90, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;width:90px;height:20px;margin-left:auto></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (310, 5, 90, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;max-width:90px;height:20px;margin:0 auto></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (180, 5, 90, 20)],
        ),
        (
            "<height:5px></><float:left;width:50px;height:30px></><display:flex;max-width:380px;height:20px></>",
            &[(0, 0, 400, 5), (0, 5, 50, 30), (50, 5, 350, 20)],
        ),
        (
            "<height:5px></><float:left;width:200px;height:30px></><display:flex;height:20px;padding-left:10%></>",
            &[(0, 0, 400, 5), (0, 5, 200, 30), (200, 5, 200, 20)],
        ),
        (
            "<height:5px></><float:left;width:200px;height:30px></><display:flex;width:50%;height:20px;border:1px solid></>",
            &[(0, 0, 400, 5), (0, 5, 200, 30), (0, 35, 202, 22)],
        ),
        (
            "<height:5px></><float:left;width:200px;height:30px></><display:flex;width:50%;height:20px;border:1px solid;box-sizing:border-box></>",
            &[(0, 0, 400, 5), (0, 5, 200, 30), (200, 5, 200, 20)],
        ),
        (
            "<width:200px><float:left;width:50px;height:30px></><display:flex;min-width:180px;height:20px></></>",
            &[(0, 0, 200, 50), (0, 0, 50, 30), (0, 30, 200, 20)],
        ),
        (
            "<height:5px></><float:left;width:200px;height:30px></><display:flex;min-width:201px;margin-top:9px;height:20px></><height:3px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 200, 30),
                (0, 35, 400, 20),
                (0, 55, 400, 3),
            ],
        ),
        (
            "<height:5px></><float:left;width:200px;height:30px></><display:flex;min-width:201px;margin-top:40px;height:20px></><height:3px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 200, 30),
                (0, 45, 400, 20),
                (0, 65, 400, 3),
            ],
        ),
        (
            "<height:5px></><float:left;width:300px;height:10px></><float:left;width:200px;height:10px></><display:flex;width:150px;height:20px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 300, 10),
                (0, 15, 200, 10),
                (200, 15, 150, 20),
            ],
        ),
        (
            "<height:5px></><float:left;width:300px;height:10px></><float:left;width:200px;height:10px></><display:flex;width:90px;height:10px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 300, 10),
                (0, 15, 200, 10),
                (300, 5, 90, 10),
            ],
        ),
        (
            "<height:5px></><float:left;width:200px;height:10px></><float:left;width:300px;height:10px></><display:flex;width:150px;height:10px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 200, 10),
                (0, 15, 300, 10),
                (200, 5, 150, 10),
            ],
        ),
        (
            "<height:5px></><float:left;width:200px;height:10px></><float:left;width:300px;height:10px></><display:flex;width:150px;height:11px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 200, 10),
                (0, 15, 300, 10),
                (0, 25, 150, 11),
            ],
        ),
        (
            "<height:5px></><float:left;width:200px;height:10px></><float:left;width:300px;height:10px></><display:flex;width:150px;min-height:11px></>",
            &[
                (0, 0, 400, 5),
                (0, 5, 200, 10),
                (0, 15, 300, 10),
                (0, 25, 150, 11),
            ],
        ),
    ]);
}

/// At the top edge of the box around it, a margin would move the floats, too.
#[test]
fn one_that_does_not_fit_leaves_its_margin() {
    check(&[
        // Where the float is counts, not only how wide it is.
        (
            "<float:left;width:40px;height:40px></><width:28px><display:flex;width:12px;height:42px;margin:2px 0 0 5px></></>",
            &[(0, 0, 40, 40), (0, 0, 28, 82), (5, 40, 12, 42)],
        ),
        (
            "<float:right;width:40px;height:40px></><width:380px><display:flex;width:365px;height:42px;margin-top:2px></></>",
            &[(360, 0, 40, 40), (0, 0, 380, 82), (0, 40, 365, 42)],
        ),
        (
            "<float:right;width:40px;height:40px></><width:300px><display:flex;width:290px;height:42px;margin-top:2px></></>",
            &[(360, 2, 40, 40), (0, 2, 300, 42), (0, 2, 290, 42)],
        ),
        (
            "<float:left;width:40px;height:40px></><margin-left:50px><display:flex;width:340px;height:42px;margin-top:2px></></>",
            &[(0, 2, 40, 40), (50, 2, 350, 42), (50, 2, 340, 42)],
        ),
        (
            "<float:left;width:40px;height:40px></><float:left;width:90px;height:40px></><display:flex;width:290px;height:42px;margin-top:2px></>",
            &[(0, 0, 40, 40), (40, 0, 90, 40), (0, 40, 290, 42)],
        ),
        (
            "<float:left;width:350px;height:30px></><display:flex;width:90px;margin-top:60px;height:20px></>",
            &[(0, 0, 350, 30), (0, 30, 90, 20)],
        ),
        (
            "<float:left;width:350px;height:30px></><margin-top:20px></><display:flex;width:90px;margin-top:60px;height:20px></>",
            &[(0, 20, 350, 30), (0, 50, 90, 20)],
        ),
        (
            "<float:left;width:350px;height:30px></><margin-top:20px><display:flex;width:90px;margin-top:60px;height:20px></></>",
            &[(0, 20, 350, 30), (0, 20, 400, 50), (0, 50, 90, 20)],
        ),
        (
            "<float:left;width:300px;height:30px></><margin-top:20px><display:flex;width:90px;margin-top:60px;height:20px></></>",
            &[(0, 60, 300, 30), (0, 60, 400, 20), (300, 60, 90, 20)],
        ),
        (
            "<float:left;width:310px;height:30px></><display:flex;width:90px;margin:60px 0 0 200px;height:20px></>",
            &[(0, 60, 310, 30), (310, 60, 90, 20)],
        ),
        (
            "<float:left;width:310px;height:30px></><display:flex;padding-left:91px;margin-top:60px;height:20px></>",
            &[(0, 0, 310, 30), (0, 30, 400, 20)],
        ),
        (
            "<><float:left;width:310px;height:30px></><margin-top:20px><display:flex;width:91px;margin-top:60px;height:20px></></></>",
            &[
                (0, 20, 400, 50),
                (0, 20, 310, 30),
                (0, 20, 400, 50),
                (0, 50, 91, 20),
            ],
        ),
        (
            "<><width:100px><float:left;width:310px;height:30px></></><display:flex;width:91px;margin-top:60px;height:20px></></>",
            &[(0, 0, 400, 50), (0, 0, 310, 30), (0, 30, 91, 20)],
        ),
        (
            "<><width:200px><float:left;width:90%;height:30px></><display:flex;width:91px;margin-top:60px;height:20px></></></>",
            &[
                (0, 0, 400, 50),
                (0, 0, 200, 50),
                (0, 0, 180, 30),
                (0, 30, 91, 20),
            ],
        ),
        (
            "<height:3px></><float:left;width:350px;height:30px></><display:flex;width:90px;margin-top:60px;height:20px></>",
            &[(0, 0, 400, 3), (0, 3, 350, 30), (0, 63, 90, 20)],
        ),
        (
            "<height:3px></><float:left;width:350px;height:30px></><><display:flex;width:90px;margin-top:60px;height:20px></></>",
            &[
                (0, 0, 400, 3),
                (0, 3, 350, 30),
                (0, 63, 400, 20),
                (0, 63, 90, 20),
            ],
        ),
        (
            "<><float:left;width:50px;height:30px></><float:right;width:340px;height:60px></><clear:left></><display:flex;width:90px;margin-top:100px;height:20px></></>",
            &[
                (0, 0, 400, 150),
                (0, 0, 50, 30),
                (60, 0, 340, 60),
                (0, 130, 90, 20),
            ],
        ),
        (
            "<float:right;width:250px;height:30px></><width:150px><display:flex;width:390px;margin-top:10px;height:20px></></>",
            &[(150, 10, 250, 30), (0, 10, 150, 20), (0, 10, 390, 20)],
        ),
        (
            "<float:left;width:350px;height:30px></><><display:flex;width:90px;margin-top:60px;height:20px></></>",
            &[(0, 0, 350, 30), (0, 0, 400, 50), (0, 30, 90, 20)],
        ),
        (
            "<><float:left;width:350px;height:30px></><width:100px;margin-top:5px></><display:flex;width:90px;margin-top:60px;height:20px></></>",
            &[(0, 5, 400, 50), (0, 5, 350, 30), (0, 35, 90, 20)],
        ),
    ]);
}

#[test]
fn floats_in_a_formatting_context() {
    check(&[
        (
            "<><float:left;width:50px;height:30px></></><height:3px></>",
            &[(0, 0, 50, 30), (0, 0, 400, 3)],
        ),
        (
            "<display:flex><width:90px><float:left;width:50px;height:30px;margin-bottom:5px></></></><height:3px></>",
            &[
                (0, 0, 400, 35),
                (0, 0, 90, 35),
                (0, 0, 50, 30),
                (0, 35, 400, 3),
            ],
        ),
        (
            "<float:left;width:90px><float:left;width:50px;height:30px></><height:7px></></><height:3px></>",
            &[
                (0, 0, 90, 30),
                (0, 0, 50, 30),
                (0, 0, 90, 7),
                (0, 0, 400, 3),
            ],
        ),
        (
            "<float:left;width:90px;height:9px><float:left;width:50px;height:30px></></>",
            &[(0, 0, 90, 9), (0, 0, 50, 30)],
        ),
        (
            "<float:left;width:90px;max-height:9px><float:left;width:50px;height:30px></></>",
            &[(0, 0, 90, 9), (0, 0, 50, 30)],
        ),
        (
            "<float:left;width:90px><height:4px></><><float:left;width:50px;height:30px></></></>",
            &[(0, 0, 90, 34), (0, 0, 90, 4), (0, 4, 50, 30)],
        ),
    ]);
}

/// The width that a percentage margin is of, and the heights that part margins.
#[test]
fn sizes_that_margins_pass() {
    check(&[
        (
            "<height:3px></><><margin:10px 0 20px;min-height:5px></></><height:3px></>",
            &[
                (0, 0, 400, 3),
                (0, 13, 400, 5),
                (0, 13, 400, 5),
                (0, 38, 400, 3),
            ],
        ),
        (
            "<height:5px></><max-width:100px><margin-top:50%;height:10px></></>",
            &[(0, 0, 400, 5), (0, 55, 100, 10), (0, 55, 100, 10)],
        ),
        (
            "<min-width:600px><margin-top:10%;height:10px></></>",
            &[(0, 60, 600, 10), (0, 60, 600, 10)],
        ),
        (
            "<width:200px;padding-left:100px;box-sizing:border-box><margin-top:10%;height:10px></></>",
            &[(0, 10, 200, 10), (100, 10, 100, 10)],
        ),
        (
            "<margin:10px 0;min-height:5px></><height:3px></>",
            &[(0, 10, 400, 5), (0, 25, 400, 3)],
        ),
        (
            "<margin:10px 0 20px;min-height:0></><height:3px></>",
            &[(0, 20, 400, 3)],
        ),
        (
            "<margin:10px 0 20px;height:50%></><height:3px></>",
            &[(0, 20, 400, 3)],
        ),
        (
            "<height:40px;border:1px solid><margin:10px 0 20px;height:50%></><height:3px></></>",
            &[(0, 0, 400, 42), (1, 11, 398, 20), (1, 51, 398, 3)],
        ),
        (
            "<height:40px;border:1px solid><margin:10px 0 20px;min-height:50%></><height:3px></></>",
            &[(0, 0, 400, 42), (1, 11, 398, 20), (1, 51, 398, 3)],
        ),
        (
            "<height:40px;border:1px solid><><margin:10px 0 20px;height:50%></></><height:3px></></>",
            &[(0, 0, 400, 42), (1, 21, 398, 3)],
        ),
        (
            "<height:40px;border:1px solid><height:50%><margin:10px 0 20px;height:50%></></><height:3px></></>",
            &[
                (0, 0, 400, 42),
                (1, 11, 398, 20),
                (1, 11, 398, 10),
                (1, 31, 398, 3),
            ],
        ),
        (
            "<margin:10px 0 20px;height:5px;max-height:0></><height:3px></>",
            &[(0, 20, 400, 3)],
        ),
    ]);
}

/// It goes below those beside the box, and only those.
#[test]
fn a_float_too_wide_for_its_box() {
    check(&[
        (
            "<float:left;width:40px;height:33px></><width:150px;margin-left:40px><float:left;width:190px;height:20px></></>",
            &[(0, 0, 40, 33), (40, 0, 190, 20)],
        ),
        (
            "<float:left;width:40px;height:33px></><width:150px;margin-left:39px><float:left;width:190px;height:20px></></>",
            &[(0, 0, 40, 33), (39, 33, 190, 20)],
        ),
        (
            "<float:right;width:40px;height:33px></><width:150px><float:left;width:190px;height:20px></><float:left;width:190px;height:20px></></>",
            &[(360, 0, 40, 33), (0, 0, 190, 20), (0, 20, 190, 20)],
        ),
        (
            "<float:right;width:40px;height:33px></><width:150px><float:right;width:190px;height:20px></></>",
            &[(360, 0, 40, 33), (-40, 0, 190, 20)],
        ),
        (
            "<float:left;width:90px;height:5px></><width:150px;margin-left:auto><float:right;width:250px;height:5px></></>",
            &[(0, 0, 90, 5), (150, 0, 250, 5)],
        ),
        (
            "<float:left;width:40px;height:10px></><float:right;width:40px;height:50px></><width:150px><float:left;width:190px;height:20px></></>",
            &[(0, 0, 40, 10), (360, 0, 40, 50), (0, 10, 190, 20)],
        ),
    ]);
}

/// The natural size of an image counts, and `<br>` ends a line, so it parts margins.
#[test]
fn what_is_no_plain_block() {
    let css = "body{margin:0;font-size:10px;line-height:10px} img{display:block}
        .l{float:left;height:30px} div,p{margin:0} .t{margin-top:7px}";
    for (float, x, y) in [(360, 360.0, 0.0), (361, 0.0, 30.0)] {
        let page = format!("<p class=l style='width:{float}px'></p><img src=x>");
        let want = Rect {
            x,
            y,
            width: 40.0,
            height: 20.0,
        };
        assert_eq!(boxes(&page, css, "img", 400.0), [want], "{float}");
    }
    for (inside, y) in [("<br>", 0.0), ("<b> <br></b>", 0.0), ("<b> </b>", 7.0)] {
        let page = format!("<div>{inside}<p class=t></p>x</div>");
        assert_eq!(boxes(&page, css, "div", 400.0)[0].y, y, "{inside}");
    }
}

/// Parts of a whole may add up to a bit more.
#[test]
fn two_thirds_and_a_third_fit() {
    let css = "body,p{margin:0} .l{float:left;width:66.6667%;height:30px}
        .f{display:flex;width:33.3334%;height:9px;margin-top:5px}";
    let b = boxes(
        "<div><p class=l></p><div class=f></div></div>",
        css,
        "div",
        400.0,
    );
    assert_eq!((b[0].y, b[1].y), (5.0, 5.0));
}

/// Chrome leaves a box without a width of its own where it is, and nothing of it is seen. A float
/// without a height keeps none away.
#[test]
fn a_box_is_not_squeezed_to_nothing() {
    let css = "body,p{margin:0} .l{float:left;width:450px;height:30px} .z{float:left;width:390px}
        .f{display:flex;height:9px;margin-top:5px} .w{width:90px} .e{width:400px}";
    for (page, want) in [
        ("<p class=l></p><div class=f></div>", (35.0, 400.0)),
        ("<p class='l e'></p><div class=f></div>", (35.0, 400.0)),
        ("<p class=z></p><div class='f w'></div>", (5.0, 90.0)),
        (
            "<p class=z></p><div><div class='f w'></div><p>x</p></div>",
            (5.0, 400.0),
        ),
    ] {
        let b = boxes(page, css, "div", 400.0);
        assert_eq!((b[0].y, b[0].width), want, "{page}");
    }
}

/// The way down past a float ends, and a box below one has no clearance, however edges are rounded.
#[test]
fn edges_of_floats_are_rounded() {
    let css = "body,p{margin:0} section{display:block} .l{float:left;width:50px}
        .f{display:flex;width:380px} .c{clear:left;height:1px}";
    for i in 1..200 {
        let (pad, h) = (i as f32 * 0.1, 20.0 + i as f32 * 0.3);
        let page = |inside: &str| {
            let b = format!(
                "<p class=l style='height:{h}px'></p>                <section style='padding-top:{pad}px'>{inside}</section>"
            );
            boxes(&b, css, "div", 400.0)
        };
        let b = page("<div class=f></div>");
        assert!((b[0].y - h).abs() < 1.0 / 64.0, "{i}: {b:?}");
        let margin = 30.0 + i as f32 * 0.37;
        let b = page(&format!(
            "<div><div class=c style='margin-top:{margin}px'></div></div>"
        ));
        assert_eq!(b[0].y, b[1].y, "{i}");
    }
}

/// Each asks for the floats around it. The bound is far above what it takes.
#[test]
fn thousands_of_floats_and_boxes_beside_them() {
    let one = "<p class=l></p><div class=c></div><div class=f></div><p class=r></p>";
    let css = "body,p{margin:0} .l{float:left;width:50px;height:20px} .r{float:right;width:300px;height:20px}
        .c{clear:left;margin-top:5px;height:3px} .f{display:flex;width:90px;height:9px}";
    let start = std::time::Instant::now();
    let got = boxes(&one.repeat(2_000), css, "p", 400.0);
    assert_eq!(got.len(), 4_000);
    assert!(
        start.elapsed().as_secs_f32() < 10.0,
        "{:?}",
        start.elapsed()
    );
}
