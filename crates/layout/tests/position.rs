// Ported from starfish-rs crates/layout/src/lib.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! `position: absolute` and `fixed`.

use starfish_css::parse_stylesheet;
use starfish_dom::Document;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, BoxTree, DefaultMeasurer, ImageSizes, NodeId, Rect, Viewport, layout,
};
use starfish_style::style_tree;

/// Lay out a page `width` px wide in which all images are 40 x 20.
fn page(html: &str, css: &str, width: f32) -> (Document, BoxTree) {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(css)]);
    let mut images = ImageSizes::new();
    for node in (0..doc.len()).map(NodeId::from_index) {
        images.set(node, 40.0, 20.0);
    }
    let viewport = Viewport::from_width(width);
    let tree = layout(&doc, &styled, viewport, &images, &DefaultMeasurer);
    (doc, tree)
}

type Area = (i32, i32, i32, i32);

/// Pages 400 px wide, without fonts, and the border boxes of the elements with an area. All numbers
/// are those of Chrome. `<..>` is a `<div>`, `<s ..>` a `<s>` and `<i ..>` an image, with that style;
/// `</>` ends a `<div>`. `@` is a relative box 200 x 100, and `abs` an absolute one.
fn check(pages: &[(&str, &[Area])]) {
    for (source, want) in pages {
        let html = source
            .replace("</s>", "~")
            .replace("</>", "/")
            .replace("<s ", "^")
            .replace("<i ", "|")
            .replace('<', "<div style='")
            .replace('^', "<s style='")
            .replace('|', "<img src=x style='")
            .replace('>', "'>")
            .replace('/', "</div>")
            .replace('~', "</s>")
            .replace('@', "position:relative;width:200px;height:100px")
            .replace("abs", "position:absolute");
        let (_, tree) = page(
            &html,
            "html,body{margin:0;font-size:0;line-height:0}",
            400.0,
        );
        let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
        let own = |k: BoxKind| {
            matches!(
                k,
                BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image
            )
        };
        let got: Vec<Area> = boxes
            .filter(|b| own(b.kind))
            .map(|b| b.dimensions.border_box())
            .skip(2)
            .filter(|r| r.width > 0.0 && r.height > 0.0)
            .map(|r| (r.x as i32, r.y as i32, r.width as i32, r.height as i32))
            .collect();
        assert_eq!(&got, want, "{source}");
    }
}

/// The margin box of the element `id`, its padding box and its content box.
fn areas(html: &str, css: &str, id: &str) -> [Rect; 3] {
    let (doc, tree) = page(html, css, 300.0);
    let has_id = |n: &NodeId| doc.get_attribute(*n, "id") == Some(id);
    let node = (0..doc.len()).map(NodeId::from_index).find(has_id);
    let d = tree.get(tree.box_for(node.unwrap()).unwrap()).dimensions;
    [d.margin_box(), d.padding_box(), d.content]
}

#[test]
fn absolute_within_relative_parent() {
    let html = "<div id=p><div id=s>s</div><div id=c>c</div></div>";
    let css = "body{margin:0} #p{position:relative;padding:5px;margin:0} #s{height:8px;margin:0} \
        #c{position:absolute;top:10px;left:15px;width:30px;height:20px;margin:0}";
    let [_, pad, content] = areas(html, css, "p");
    let [c, _, c_content] = areas(html, css, "c");
    assert_eq!((c.x, c.y), (pad.x + 15.0, pad.y + 10.0));
    assert_eq!(c_content.width, 30.0);
    // `c` takes no room in the flow.
    assert_eq!(areas(html, css, "s")[2].y, content.y);
    assert_eq!(content.height, 8.0);
}

#[test]
fn absolute_no_positioned_ancestor_uses_viewport() {
    let css = "body{margin:0} #c{position:absolute;top:0;left:0;width:20px;height:20px;margin:0}";
    let [c, ..] = areas("<div id=c>c</div>", css, "c");
    assert_eq!((c.x, c.y), (0.0, 0.0));
}

#[test]
fn fixed_positioned_against_viewport() {
    let css = "body{margin:0} #p{position:relative;margin:20px;padding:10px} \
        #f{position:fixed;top:5px;right:5px;width:20px;height:20px;margin:0}";
    let [f, ..] = areas("<div id=p><div id=f>f</div></div>", css, "f");
    assert_eq!((f.x + f.width, f.y), (295.0, 5.0));
}

#[test]
fn insets_on_all_sides() {
    check(&[
        (
            "<@><abs;left:10px;right:20px;top:5px;bottom:7px></></>",
            &[(0, 0, 200, 100), (10, 5, 170, 88)],
        ),
        (
            "<@><abs;width:30px;height:20px;right:0;bottom:0;margin:4px></></>",
            &[(0, 0, 200, 100), (166, 76, 30, 20)],
        ),
        (
            "<@><abs;width:30px;height:20px;left:10%;right:0;top:10%;bottom:0></></>",
            &[(0, 0, 200, 100), (20, 10, 30, 20)],
        ),
        (
            "<@;padding:10px;border:3px solid;margin:20px><abs;left:0;top:0;right:0;bottom:0></></>",
            &[(20, 20, 226, 126), (23, 23, 220, 120)],
        ),
        (
            "<@><abs;left:10px;right:20px;top:5px;bottom:7px;margin:1px 2px 3px 4px;padding:5%;border:2px solid></></>",
            &[(0, 0, 200, 100), (14, 6, 164, 84)],
        ),
        (
            "<@><abs;left:150px;right:80px;top:70px;bottom:60px;padding:2px></></>",
            &[(0, 0, 200, 100), (150, 70, 4, 4)],
        ),
    ]);
}

#[test]
fn limits_of_what_stretches() {
    check(&[
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;max-width:50px;max-height:30%></></>",
            &[(0, 0, 200, 100), (0, 0, 50, 30)],
        ),
        (
            "<@><abs;left:150px;right:0;top:90px;bottom:0;min-width:40%;min-height:25px></></>",
            &[(0, 0, 200, 100), (150, 90, 80, 25)],
        ),
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;padding:5px;box-sizing:border-box;max-width:50px;max-height:30px></></>",
            &[(0, 0, 200, 100), (0, 0, 50, 30)],
        ),
        (
            "<@><abs;width:90%;max-width:100px;height:90%;max-height:20px></></>",
            &[(0, 0, 200, 100), (0, 0, 100, 20)],
        ),
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;max-width:50px;max-height:30px;margin:auto></></>",
            &[(0, 0, 200, 100), (75, 35, 50, 30)],
        ),
    ]);
}

#[test]
fn auto_margins_share_the_rest() {
    check(&[
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;margin:auto;width:50px;height:40px></></>",
            &[(0, 0, 200, 100), (75, 30, 50, 40)],
        ),
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;margin:auto 0 0 auto;width:50px;height:40px></></>",
            &[(0, 0, 200, 100), (150, 60, 50, 40)],
        ),
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;margin:0 auto auto 0;width:50px;height:40px></></>",
            &[(0, 0, 200, 100), (0, 0, 50, 40)],
        ),
        (
            "<@><abs;left:0;right:0;top:0;bottom:0;margin:auto 10px;width:50px;height:40px></></>",
            &[(0, 0, 200, 100), (10, 30, 50, 40)],
        ),
        (
            "<@><abs;left:10px;top:10px;margin:auto;width:50px;height:40px></></>",
            &[(0, 0, 200, 100), (10, 10, 50, 40)],
        ),
        (
            "<@><abs;left:20px;right:0;top:20px;bottom:0;margin:auto;width:250px;height:120px></></>",
            &[(0, 0, 200, 100), (20, 0, 250, 120)],
        ),
        (
            "<@><abs;left:20px;right:0;top:20px;bottom:0;margin:auto 0 0 auto;width:250px;height:120px></></>",
            &[(0, 0, 200, 100), (-50, -20, 250, 120)],
        ),
        (
            "<@><abs;left:150px;right:150px;top:80px;bottom:80px;margin:auto;width:10px;height:10px></></>",
            &[(0, 0, 200, 100), (150, 75, 10, 10)],
        ),
        (
            "<@><abs;left:0;right:0;margin:0 auto;padding:0 5px></></>",
            &[(0, 0, 200, 100)],
        ),
    ]);
}

#[test]
fn static_positions() {
    check(&[
        (
            "<height:15px></><abs;width:20px;height:10px;margin:2px></><height:5px></>",
            &[(0, 0, 400, 15), (2, 17, 20, 10), (0, 15, 400, 5)],
        ),
        (
            "<height:30px;padding:3px><display:inline-block;width:40px;height:20px></><abs;width:20px;height:10px></></>",
            &[(0, 0, 400, 36), (3, 3, 40, 20), (3, 23, 20, 10)],
        ),
        (
            "<height:30px;padding:3px><display:inline-block;width:40px;height:20px></><s abs;width:20px;height:10px></s></>",
            &[(0, 0, 400, 36), (3, 3, 40, 20), (43, 3, 20, 10)],
        ),
        (
            "<@;padding:7px><height:15px></><abs;left:50px;width:20px;height:10px></><abs;top:50px;width:20px;height:10px></><abs;right:0;bottom:0;width:20px;height:10px></></>",
            &[
                (0, 0, 214, 114),
                (7, 7, 200, 15),
                (50, 22, 20, 10),
                (7, 50, 20, 10),
                (194, 104, 20, 10),
            ],
        ),
        (
            "<margin-left:350px><abs><float:left;width:30px;height:10px></><float:left;width:40px;height:10px></></></>",
            &[(350, 0, 50, 20), (350, 0, 30, 10), (350, 10, 40, 10)],
        ),
    ]);
}

#[test]
fn heights_that_are_known_inside() {
    check(&[
        (
            "<@;padding:10px><abs;width:20px;height:50%><width:5px;height:50%></></></>",
            &[(0, 0, 220, 120), (10, 10, 20, 60), (10, 10, 5, 30)],
        ),
        (
            "<@><abs;width:20px;top:10px;bottom:10px><width:5px;height:50%></></></>",
            &[(0, 0, 200, 100), (0, 10, 20, 80), (0, 10, 5, 40)],
        ),
        (
            "<@><abs;width:20px;bottom:10px><width:5px;height:50%></><width:6px;height:12px></></></>",
            &[(0, 0, 200, 100), (0, 78, 20, 12), (0, 78, 6, 12)],
        ),
        (
            "<@><abs;width:20px;min-height:20%><width:5px;height:5px></></></>",
            &[(0, 0, 200, 100), (0, 0, 20, 20), (0, 0, 5, 5)],
        ),
    ]);
}

#[test]
fn widths_of_the_content() {
    check(&[
        (
            "<@><abs><width:30px;height:5px></></></>",
            &[(0, 0, 200, 100), (0, 0, 30, 5), (0, 0, 30, 5)],
        ),
        (
            "<@><abs;right:0><float:left;width:30px;height:5px></><float:left;width:40px;height:5px></></></>",
            &[
                (0, 0, 200, 100),
                (130, 0, 70, 5),
                (130, 0, 30, 5),
                (160, 0, 40, 5),
            ],
        ),
        (
            "<@><abs;left:140px><float:left;width:30px;height:5px></><float:left;width:40px;height:5px></></></>",
            &[
                (0, 0, 200, 100),
                (140, 0, 60, 10),
                (140, 0, 30, 5),
                (140, 5, 40, 5),
            ],
        ),
        (
            "<@><abs;right:140px><float:left;width:30px;height:5px></><float:left;width:40px;height:5px></></></>",
            &[
                (0, 0, 200, 100),
                (0, 0, 60, 10),
                (0, 0, 30, 5),
                (0, 5, 40, 5),
            ],
        ),
        (
            "<@><abs;left:190px;right:0><width:30px;height:5px></></></>",
            &[(0, 0, 200, 100), (190, 0, 10, 5), (190, 0, 30, 5)],
        ),
    ]);
}

#[test]
fn a_box_in_another() {
    check(&[
        (
            "<abs;left:10px;top:20px;width:100px;height:50px;padding:5px><abs;right:0;bottom:0;width:50%;height:50%><abs;left:100%;top:100%;width:5px;height:5px></></></>",
            &[(10, 20, 110, 60), (65, 50, 55, 30), (120, 80, 5, 5)],
        ),
        (
            "<@;margin:9px><width:80px;height:30px><abs;right:0;bottom:0;width:10px;height:10px></></></>",
            &[(9, 9, 200, 100), (9, 9, 80, 30), (199, 99, 10, 10)],
        ),
        (
            "<@><abs;left:30px;top:30px;width:40px><width:7px;height:7px></><abs;width:9px;height:9px></></></>",
            &[
                (0, 0, 200, 100),
                (30, 30, 40, 7),
                (30, 30, 7, 7),
                (30, 37, 9, 9),
            ],
        ),
        (
            "<@;margin:20px><position:fixed;left:30px;bottom:10px;width:40px;height:20px><abs;right:0;top:0;width:9px;height:9px></></></>",
            &[(20, 20, 200, 100), (30, 270, 40, 20), (61, 270, 9, 9)],
        ),
    ]);
}

#[test]
fn what_is_a_containing_block() {
    check(&[
        (
            "<padding:10px><float:right;position:relative;width:60px;height:40px><abs;right:0;bottom:0;width:10px;height:10px></></></>",
            &[(0, 0, 400, 20), (330, 10, 60, 40), (380, 40, 10, 10)],
        ),
        (
            "<padding:10px><display:flex;position:relative;width:60px;height:40px><abs;right:0;bottom:0;width:10px;height:10px></></></>",
            &[(0, 0, 400, 60), (10, 10, 60, 40), (60, 40, 10, 10)],
        ),
        (
            "<display:flex><position:relative;top:5px;width:60px;height:40px><abs;right:0;bottom:0;width:10px;height:10px></></></>",
            &[(0, 0, 400, 40), (0, 5, 60, 40), (50, 35, 10, 10)],
        ),
        (
            "<display:inline-block;@;left:20px><abs;right:0;bottom:0;width:10px;height:10px></></>",
            &[(20, 0, 200, 100), (210, 90, 10, 10)],
        ),
        (
            "<position:relative;height:20px;margin:7px><display:inline-block;width:30px;height:9px></><height:5px></><abs;right:0;bottom:0;width:10px;height:10px></></>",
            &[
                (7, 7, 386, 20),
                (7, 7, 30, 9),
                (7, 16, 386, 5),
                (383, 17, 10, 10),
            ],
        ),
    ]);
}

/// The border boxes of the absolute `<u>`s, which fill their containing blocks, as Chrome has them. A `<w>` is
/// 40 x 20, and there is room for two on a line. The other inline boxes are 6 px high around its bottom.
#[test]
fn a_positioned_inline_element_is_a_containing_block() {
    let css = "html,body{margin:0;font-size:0;line-height:0} body{width:110px} p{margin:0}
        w{display:inline-block;width:40px;height:20px} .r{position:relative;padding:3px 0}
        .e{padding:3px 5px;border:2px solid;border-left-width:7px;margin:0 4px}
        u{position:absolute;top:0;right:0;bottom:0;left:0}";
    let cases: &[(&str, &[Area])] = &[
        // One line, and a box beside it.
        ("<w></w><s class=r><w></w><u></u></s><w></w>", &[(40, 17, 40, 6)]),
        // Its padding edge, whatever is around it.
        (r#"<w></w><s class="r e"><w></w><u></u></s>"#, &[(51, 17, 50, 6)]),
        (r#"<s class="r e"><s class=e><w></w><u></u></s></s>"#, &[(11, 17, 77, 6)]),
        // Several lines: from the first box to the last, wherever it is met. That can end further left.
        (r#"<s class="r e"><u></u><w></w><w></w><w></w></s>"#, &[(11, 17, 34, 26)]),
        ("<w></w><s class=r><w></w><w></w><u></u></s>", &[(40, 17, 0, 26)]),
        (r#"<w></w><s class=r><w></w><w></w><u style="right:auto;width:9px"></u></s>"#, &[(40, 17, 9, 26)]),
        (r#"<w></w><s class="r e"><w></w><w></w><u style="left:auto;width:9px"></u></s>"#, &[(42, 17, 9, 26)]),
        ("<p style=text-align:right><w></w><s class=r><w></w><w></w><u></u><w></w></s></p>", &[(70, 17, 40, 26)]),
        // Without anything in it, on a line and without one.
        ("<w></w><s class=r><u></u></s><w></w>", &[(40, 17, 0, 6)]),
        ("<p style=text-align:center><s class=r style=left:3px;top:5px><u></u></s></p>", &[(58, 5, 0, 0)]),
        (r#"<s class=r style="border-top:2px solid"><u></u></s>"#, &[(0, 2, 0, 0)]),
        (r#"<s class=r style="border-top:2px solid"><u style="top:auto;height:9px;width:9px"></u></s>"#, &[(0, -7, 9, 9)]),
        (r#"<s class="r e"><u></u></s>"#, &[(11, -3, 10, 6)]),
        // Where no line comes after it, it does not go on.
        ("<w></w><s class=r><w></w><br><u></u></s>", &[(40, 17, 40, 6)]),
        ("<w></w><s class=r><w></w><br><u></u></s><w></w>", &[(40, 17, 0, 26)]),
        // Split around a block, in which the box can be.
        ("<w></w><s class=r><w></w><div><w></w><u></u></div><w></w></s>", &[(40, 17, 0, 46)]),
        ("<s class=r><div><w></w><u></u></div></s>", &[(0, 0, 0, 0)]),
        ("<w></w><s class=r><div><w></w><u></u></div></s>", &[(40, 17, 0, 6)]),
        ("<s class=r><div><w></w></div><w></w><u></u></s>", &[(0, 0, 40, 43)]),
        ("<w></w><s class=r><s><div><w></w><u></u></div></s></s><w></w>", &[(40, 17, 0, 46)]),
        (r#"<w></w><s class="r e"><div><w></w><u></u></div></s><w></w>"#, &[(51, 17, 0, 46)]),
        // Its offsets, with those of the elements around it.
        ("<s class=r style=left:3px><s class=r style=top:5px;left:10%><w></w><u></u></s><u></u></s>", &[(14, 22, 40, 6), (3, 17, 40, 6)]),
        // The nearest one that is positioned.
        ("<s class=r><w></w><s class=r><w></w><u></u></s></s>", &[(40, 17, 40, 6)]),
        ("<s class=r><w></w><s><w></w><u></u></s></s>", &[(0, 17, 80, 6)]),
        ("<p class=r><s><w></w><u></u></s></p>", &[(0, 0, 110, 26)]),
        ("<s class=r><w></w><s><div class=r><w></w><u></u></div></s></s>", &[(0, 20, 110, 26)]),
        // In boxes that move after they are laid out.
        (r#"<w></w><s style="display:inline-block;padding:9px"><s class=r><w></w><u></u></s></s>"#, &[(49, 26, 40, 6)]),
        (r#"<div style="display:flex;height:50px;align-items:center"><div><s class=r><w></w><u></u></s></div></div>"#, &[(0, 32, 40, 6)]),
        (r#"<div style="display:table;height:50px"><div style="display:table-cell;vertical-align:middle"><s class=r><w></w><u></u></s></div></div>"#, &[(0, 32, 40, 6)]),
        ("<p class=r style=left:6px><s class=r><w></w><u></u></s></p>", &[(6, 20, 40, 6)]),
        (r#"<s class=r><w></w><u style="top:9px;left:9px"><s class=r><w></w><u></u></s></u></s>"#, &[(9, 26, 31, 0), (9, 43, 40, 6)]),
        // Not one that is a block all the same, and not for `fixed`.
        (r#"<p class=r><s class=r style="float:left"><w></w><u></u></s></p>"#, &[(0, 3, 40, 26)]),
        ("<p><s class=r><w></w><u style=position:fixed></u></s></p>", &[(0, 0, 400, 300)]),
        // Its static position stays where it is.
        (r#"<s class=r><w></w><u style="top:auto;right:auto;bottom:auto;left:auto;width:9px;height:9px"></u></s>"#, &[(40, 0, 9, 9)]),
        (r#"<s class=r><w></w><u style="left:auto;right:auto;width:50%"></u></s>"#, &[(40, 17, 20, 6)]),
    ];
    for (html, want) in cases {
        let (doc, tree) = page(html, css, 400.0);
        let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
        let got: Vec<Area> = boxes
            .filter(|b| b.kind == BoxKind::BlockContainer)
            .filter(|b| doc.tag_name(b.style.node()) == Some("u"))
            .map(|b| b.dimensions.border_box())
            .map(|r| (r.x as i32, r.y as i32, r.width as i32, r.height as i32))
            .collect();
        assert_eq!(&got, want, "{html}");
    }
}

/// Only an element that a box goes by has boxes for it.
#[test]
fn other_inline_elements_have_no_boxes() {
    let css = "s{position:relative} u{position:absolute}";
    for (inside, want) in [
        ("<u></u>", 1),
        ("<b><u></u></b>", 1),
        ("", 0),
        ("<u style='position:fixed'></u>", 0),
        ("<u style='display:none'></u>", 0),
        ("<b style='display:none'><u></u></b>", 0),
        ("<b style='position:absolute'><u></u></b>", 1),
    ] {
        let (_, tree) = page(&format!("a<s>b{inside}</s>"), css, 400.0);
        let boxes = tree.preorder().into_iter();
        let found = boxes.filter(|b| tree.get(*b).kind == BoxKind::InlineBox);
        assert_eq!(found.count(), want, "{inside}");
    }
}

/// `scrollHeight` in Chrome, in a lower window.
#[test]
fn the_page_is_as_high_as_what_goes_by_an_inline_element() {
    let css = "body{margin:0;font-size:0;line-height:0} .r{position:relative} .o{overflow:hidden;height:9px}
        w{display:inline-block;width:40px;height:20px} u{position:absolute;top:0;width:9px;height:400px}";
    for (html, want) in [
        ("<s class=r><w></w><u></u></s>", 420.0),
        // Over the left edge of the page it counts only with a positioned element around it.
        ("<s class=r><w></w><u style=left:-60px></u></s>", 420.0),
        ("<s><w></w><u style=left:-60px></u></s>", 20.0),
        // Cut by what cuts the element that it goes by.
        ("<div class=o><s class=r><w></w><u></u></s></div>", 9.0),
        ("<div class=o><s class=r><div><u></u></div></s></div>", 9.0),
        ("<s class=r><div class=o><u></u></div></s>", 400.0),
        ("<div class=o><s><w></w><u></u></s></div>", 400.0),
        ("<s class=r style=float:left><div class=o><u></u></div></s>", 400.0),
    ] {
        assert_eq!(page(html, css, 400.0).1.page_height(), want, "{html}");
    }
}

#[test]
fn images_do_not_stretch() {
    check(&[
        (
            "<@><i abs;left:10px;right:10px;top:5px;bottom:5px></>",
            &[(0, 0, 200, 100), (10, 5, 40, 20)],
        ),
        (
            "<@><i abs;left:0;right:0;top:0;bottom:0;margin:auto></>",
            &[(0, 0, 200, 100), (80, 40, 40, 20)],
        ),
        (
            "<@><i abs;right:0;height:50%></>",
            &[(0, 0, 200, 100), (100, 0, 100, 50)],
        ),
        (
            "<@><i abs;width:50%;bottom:0></>",
            &[(0, 0, 200, 100), (0, 50, 100, 50)],
        ),
        (
            "<@><i abs;left:0;max-width:10%></>",
            &[(0, 0, 200, 100), (0, 0, 20, 10)],
        ),
        (
            "<@><i abs;top:0;bottom:0;width:80px;margin:auto 0></>",
            &[(0, 0, 200, 100), (0, 30, 80, 40)],
        ),
        (
            "<@><i abs;height:50%;max-width:60px></>",
            &[(0, 0, 200, 100), (0, 0, 60, 50)],
        ),
    ]);
}

#[test]
fn the_page_is_as_high_as_what_is_placed_in_it() {
    let height = |inset: &str| {
        let html = format!("<div><p style='{inset}'></p></div>");
        let css = "body{margin:0} div{position:relative;height:10px} \
            p{position:absolute;margin:0;width:20px;height:30px}";
        page(&html, css, 300.0).1.page_height()
    };
    assert_eq!(height(""), 30.0);
    assert_eq!(height("top:100%"), 40.0);
    assert_eq!(height("bottom:0"), 10.0);
    // A fixed box is not on the page.
    assert_eq!(height("position:fixed;top:50px"), 10.0);
}

/// What is left of a box 6401 x 1281 of 1/64 px is odd, and the half before the last `<p>` is cut. Its
/// place and its width are those of Chrome.
#[test]
fn halves_are_cut() {
    let reversed = "display:flex;flex-direction:row-reverse;justify-content";
    let auto = "width:10px;margin:0 auto";
    for (div, p, want) in [
        (
            "text-align:center",
            vec!["display:inline-block;width:10px"],
            (2880, 0, 640),
        ),
        ("", vec![auto], (2880, 0, 640)),
        (
            "",
            vec![
                "float:left;width:20px;height:9px",
                "display:flex;width:11px;margin:0 auto",
            ],
            (3488, 0, 704),
        ),
        (
            "",
            vec!["position:absolute;left:0;right:0;top:0;bottom:0;margin:auto;width:10px"],
            (2880, 512, 640),
        ),
        (
            "display:flex;justify-content:center;align-items:center",
            vec!["position:absolute;width:10px"],
            (2880, 512, 640),
        ),
        // Not a half, but a part.
        ("display:flex", vec!["flex:.9 0 0px"], (0, 0, 5760)),
        (
            &format!("{reversed}:center"),
            vec!["width:10px"],
            (2880, 0, 640),
        ),
        (
            &format!("{reversed}:space-evenly"),
            vec!["width:10px"; 2],
            (1707, 0, 640),
        ),
    ] {
        let inside: String = p.iter().map(|p| format!("<p style='{p}'></p>")).collect();
        let css = "body{margin:0;font-size:0;line-height:0} p{margin:0;height:4px} \
            div{position:relative;width:100.02px;height:20.02px}";
        let (_, tree) = page(&format!("<div style='{div}'>{inside}</div>"), css, 400.0);
        let last = *tree.preorder().last().unwrap();
        let r = tree.get(last).dimensions.content;
        let got = [r.x, r.y, r.width].map(|v| v * 64.0);
        let want = [want.0, want.1, want.2].map(|v: i32| v as f32);
        assert_eq!(got, want, "{div} {inside}");
    }
}

#[test]
fn a_transform_moves_a_box_by_its_own_size() {
    check(&[
        // Percentages are of the border box, and the next box is where it was.
        (
            "<margin-left:150px;width:80px;height:20px;padding:5px;border:12px solid;transform:translate(calc(-100% - 8px),50%)></><height:9px></>",
            &[(28, 27, 114, 54), (0, 54, 400, 9)],
        ),
        // It takes what is in it along, which moves on by its own.
        (
            "<width:50px;height:40px;transform:translate(10px,5px)><width:20px;height:10px;transform:translate(-100%,100%)><abs;left:0;width:5px;height:6px></></></>",
            &[(10, 5, 50, 40), (-10, 15, 20, 10), (-10, 15, 5, 6)],
        ),
        // Also with a place that another property gave.
        (
            "<position:relative;left:20px;width:50px;height:40px;transform:translate(1px,2px)></><abs;top:50%;left:50%;width:100px;height:60px;transform:translate(-50%,-50%)></>",
            &[(21, 2, 50, 40), (150, 120, 100, 60)],
        ),
        ("<position:fixed;top:0;bottom:0;width:240px;transform:translateX(-100%)></>", &[(-240, 0, 240, 300)]),
        ("<float:right;width:50px;height:40px;transform:translate(-9px)></>", &[(341, 0, 50, 40)]),
    ]);
}

#[test]
fn what_a_transform_moves() {
    // Where `#a` is without and with it.
    let at = |html: &str, css: &str| {
        let css = format!("html,body{{margin:0}} table{{border-spacing:0}} td{{padding:0;height:9px}} {css}");
        let [a, b] = ["", "#a{transform:translate(50px,30px)}"].map(|more| areas(html, &format!("{css} {more}"), "a")[2]);
        (b.x - a.x, b.y - a.y)
    };
    for (html, css) in [
        ("<div id=a>", ""),
        ("<b id=a>x</b>", "b{display:inline-block}"),
        ("<b id=a>x</b>", "b{float:left}"),
        ("<p><b id=a>x</b></p>", "p{display:flex}"),
        ("<img id=a src=x>", ""),
        ("<table><tr><td id=a>x</table>", ""),
        ("<table><tr id=a><td>x</table>", ""),
        ("<table><tbody id=a><tr><td>x</table>", ""),
        ("<table><caption id=a>x</caption></table>", ""),
        ("<table id=a><tr><td>x</table>", ""),
        ("<ul><li id=a>x</ul>", ""),
        ("<body id=a>x", ""),
        ("<html id=a><body>x", ""),
    ] {
        assert_eq!(at(html, css), (50.0, 30.0), "{html} {css}");
    }
    // Not an inline element, whatever is in it, and not an `<svg>`, whose picture paint moves.
    for (html, css) in [
        ("<b id=a>x</b>", "b{background:red}"),
        ("<svg id=a></svg>", ""),
    ] {
        assert_eq!(at(html, css), (0.0, 0.0), "{html} {css}");
    }
    assert_eq!(areas("<b><i id=i>x</i></b>", "body{margin:0} b{transform:translate(50px)} i{display:block}", "i")[2].x, 0.0);
    // Nor a table that is made for the cells in one.
    let (_, tree) = page("<b><i>x</i></b>", "body{margin:0} b{transform:translate(50px)} i{display:table-cell}", 300.0);
    assert!(tree.preorder().into_iter().any(|id| tree.get(id).kind == BoxKind::InlineBlock));
    assert!(tree.preorder().into_iter().all(|id| tree.get(id).dimensions.content.x == 0.0));
}

#[test]
fn a_transform_makes_a_containing_block() {
    // An absolute and a fixed box at the lower right of a padding box, here (25, 25, 60, 40).
    let pages = |css: &str| format!("<width:50px;height:30px;margin:20px;border:5px solid;padding:5px;{css}><><abs;right:0;bottom:0;width:9px;height:8px></><position:fixed;right:0;bottom:0;width:7px;height:6px></></></>");
    let outer = (20, 20, 70, 50);
    for css in ["transform:translate(0)", "transform:scale(1)", "transform:rotate(9deg)"] {
        check(&[(&pages(css), &[outer, (76, 57, 9, 8), (78, 59, 7, 6)])]);
    }
    for css in ["transform:none", "transform:translate(5)"] {
        check(&[(&pages(css), &[outer, (391, 292, 9, 8), (393, 294, 7, 6)])]);
    }
    check(&[
        // With percentages of it, and after it has moved.
        (
            "<width:50px;height:30px;transform:translate(9px,8px)><position:fixed;left:50%;height:50%;width:50%></></>",
            &[(9, 8, 50, 30), (34, 8, 25, 15)],
        ),
        // A relative box in it holds only the absolute one.
        (
            "<width:50px;height:30px;transform:translate(0)><position:relative;height:9px><abs;bottom:0;width:4px;height:4px></><position:fixed;bottom:0;width:3px;height:3px></></></>",
            &[(0, 0, 50, 30), (0, 0, 50, 9), (0, 5, 4, 4), (0, 27, 3, 3)],
        ),
        // Not an inline element: the box around it does, also an inline one.
        (
            "<@><s transform:translate(0)><abs;right:0;width:9px;height:8px></></s></>",
            &[(0, 0, 200, 100), (191, 0, 9, 8)],
        ),
        (
            "<s position:relative><i ><s transform:translate(0)><abs;right:0;bottom:0;width:9px;height:8px></></s></s>",
            &[(0, 0, 40, 20), (31, 12, 9, 8)],
        ),
        // But one that floats or is in a flex container is a block, and it is nearer.
        (
            "<s position:relative><i ><s float:left;width:30px;height:9px;transform:translate(0)><abs;right:0;bottom:0;width:9px;height:8px></></s></s>",
            &[(30, 0, 40, 20), (0, 0, 30, 9), (21, 1, 9, 8)],
        ),
        (
            "<s position:relative><i ><s display:inline-flex><s width:30px;height:9px;transform:translate(0)><abs;right:0;bottom:0;width:9px;height:8px></></s></s><i ></s>",
            &[(0, 0, 40, 20), (40, 11, 30, 9), (40, 11, 30, 9), (61, 12, 9, 8), (70, 0, 40, 20)],
        ),
    ]);
}

#[test]
fn a_menu_is_hidden_by_a_variable() {
    let css = ":root{--w:calc(200px + 2rem);--gap:8px} nav{position:fixed;left:0;top:0;width:var(--w);height:9px}";
    for (value, x) in [("-1 * var(--w)", -232.0), ("-1 * (var(--w) + 8px)", -240.0), ("-100% - var(--gap)", -240.0)] {
        let css = format!("{css} nav{{transform:translateX(calc({value}))}}");
        let menu = areas("<section><div><div><nav id=n></nav></div></div></section>", &css, "n")[0];
        assert_eq!((menu.x, menu.width), (x, 232.0), "{value}");
    }
}

#[test]
fn a_transform_with_huge_numbers_ends() {
    // With whether the page gets higher by it.
    for (value, is_down) in [
        ("1e39px", true),
        ("calc(1px / 0)", true),
        ("1e39%", true),
        ("-1e39px", false),
        ("calc(0px / 0)", false),
        ("calc(1e39% - 1e39px)", false),
        ("calc(-1e39% + 1e39px)", true),
    ] {
        let css = format!("div{{height:20px;transform:translate({value},{value})}}");
        for inside in ["x", "<p style='position:fixed;left:50%'>x</p>"] {
            let (_, tree) = page(&format!("{}{inside}", "<div>".repeat(400)), &css, 300.0);
            let height = tree.page_height();
            assert!(height.is_finite() && (height > 1e9) == is_down, "{value} {height}");
        }
    }
}
