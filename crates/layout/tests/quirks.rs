//! Quirks mode, with the numbers of Chrome 159 in a window of 400 x 300.

use starfish_dom::{Document, NodeId};
use starfish_html::parse;
use starfish_layout::{
    BoxTree, FontQuery, ImageSizes, LineMetrics, Rect, TextMeasurer, Viewport, layout,
};
use starfish_style::style_tree;

/// 10 px per char, with the height of DejaVu Sans.
struct Fixed;
impl TextMeasurer for Fixed {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        text.chars().count() as f32 * 10.0
    }
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: (font.size * 0.928).round(),
            descent: (font.size * 0.236).round(),
            line_gap: 0.0,
            x_height: 0.0,
        }
    }
}

/// The border box of the element `a`, and the height of the page. An `<img src=img>` has 12 x 9 px, the others
/// are broken.
fn a(html: &str) -> (Rect, f32) {
    let doc: Document = parse(html);
    let styled = style_tree(&doc, &[]);
    let mut nodes = (0..doc.len()).map(NodeId::from_index);
    let mut images = ImageSizes::new();
    for node in nodes.clone() {
        if doc.get_attribute(node, "src") == Some("img") {
            images.set(node, 12.0, 9.0);
        }
    }
    let tree: BoxTree = layout(&doc, &styled, Viewport::from_width(400.0), &images, &Fixed);
    let a = nodes.find(|n| doc.get_attribute(*n, "id") == Some("a"));
    let a = tree.box_for(a.unwrap()).unwrap();
    (tree.get(a).dimensions.border_box(), tree.page_height())
}

const LIMITED: &str = "<!DOCTYPE html PUBLIC '-//W3C//DTD XHTML 1.0 Transitional//EN' 'x'>";

/// The top and the height of `a` without a doctype, with one of limited quirks, and with
/// `<!DOCTYPE html>`, and the page.
const PAGES: &str = r##"
# The margins of the browser's sheet at the top of <body> and a cell.
8 19 | 16 19 | 16 19 | <p id=a>x
11 38 | 32.438 38 | 32.438 38 | <body style=padding:3px><h1 id=a>x
8 19 | 16 19 | 16 19 | <div><ul><li id=a>x
10 21 | 18.719 21 | 18.719 21 | <p></p><div style=margin-top:10px></div><h3 id=a>x
16 19 | 16 19 | 16 19 | <p id=a style=margin-top:1em>x
16 19 | 16 19 | 16 19 | <figure id=a>x
25 19 | 25 19 | 25 19 | <div style=padding:1px><p id=a>x
8 19 | 16 19 | 16 19 | <div style=clear:both></div><p id=a>x
34 19 | 50 19 | 50 19 | <table><tr><td>x<tr><td><p id=a>x</table>
24 19 | 24 19 | 24 19 | <table><caption><p id=a>x</caption><tr><td>x</table>
43 19 | 43 19 | 43 19 | <div>x</div><p id=a>x
8 19 | 20 19 | 20 19 | <h2 style=margin-bottom:20px></h2><p id=a>x
20 19 | 20 19 | 20 19 | <div style=margin-bottom:20px></div><p id=a>x
8 19 | 8 19 | 8 19 | <form></form><div id=a>x</div>
62 19 | 62 19 | 62 19 | <p style=margin-top:0>x</p>y<br><div id=a>z</div>
171 19 | 20 19 | 20 19 | <div><div style=margin-top:9px;height:50%></div><div id=a style=margin-top:20px>x</div></div>
# And at the bottom of a cell.
10 21 | 10 53 | 10 53 | <table><tr><td id=a><p>x</table>
10 42.266 | 10 63.531 | 10 63.531 | <table><tr><td id=a><h4>x</h4></table>
10 37 | 10 53 | 10 53 | <table><tr><td id=a><p style=margin-bottom:1em>x</table>
10 39 | 10 39 | 10 39 | <table><tr><td id=a><p style=margin-block:9px>x</table>
10 30 | 10 46 | 10 46 | <table><tr><td id=a><p style=margin-block-start:9px>x</table>
10 25 | 10 53 | 10 53 | <table><tr><td id=a><p>x</p><div style=margin-top:4px></div></table>
10 17 | 10 49 | 10 49 | <table><tr><td id=a><p>x</p><div style=margin-top:-4px></div></table>
8 51 | 8 51 | 8 51 | <div id=a style=overflow:hidden><p>x</div>
10 21 | 10 60.813 | 10 60.813 | <table><tr><td id=a><h2></h2>x<h2></h2></table>
10 26 | 10 40.906 | 10 40.906 | <table><tr><td id=a>x<h2></h2><div style=margin-bottom:5px></div></table>
# <html> and <body> fill the window.
0 300 | 0 8 | 0 8 | <html id=a><body>
8 284 | 8 19 | 8 19 | <body id=a>x
30 270 | 30 19 | 30 19 | <body id=a style=margin:0><p style='margin:30px 0 0'>x
8 276 | 16 19 | 16 19 | <body id=a><p>x
8 284 | 8 31 | 8 31 | <body id=a style='padding:5px;border:1px solid'>x
8 100 | 8 19 | 8 19 | <body id=a style=max-height:100px>x
8 290 | 8 290 | 8 290 | <body id=a style=min-height:290px>x
8 20 | 8 20 | 8 20 | <body id=a style=height:20px>x
8 19 | 8 19 | 8 19 | <body id=a style=float:left>x
8 284 | 8 19 | 8 19 | <body id=a style=display:flex>x
8 284 | 8 19 | 8 19 | <body style=display:flex><div id=a>x</div>
8 284 | 8 19 | 8 19 | <body id=a style=display:flex;flex-direction:column>x
27 19 | 27 19 | 27 19 | <body style=display:flex;flex-direction:column><div>x</div><div id=a style=flex:1>y</div>
8 19 | 8 19 | 8 19 | <body style=display:flex;flex-direction:column;justify-content:center><div id=a>x</div>
27 19 | 27 19 | 27 19 | <body style=display:flex;flex-direction:column-reverse><div id=a>x</div><div>y</div>
8 200 | 8 200 | 8 200 | <body style=display:flex;flex-direction:column;min-height:200px><div id=a style=flex:1>x</div>
8 150 | 8 150 | 8 150 | <body style=display:flex;flex-direction:column><div id=a style=position:absolute;height:50%>x</div>
140.5 19 | 8 19 | 8 19 | <body style=display:flex;align-items:center><div id=a>x</div>
8 600 | 8 600 | 8 600 | <body id=a><div style=height:600px>x
8 184 | 8 19 | 8 19 | <html style=height:200px><body id=a>x
# Percentages of a height go through boxes without one.
8 142 | 8 19 | 8 19 | <div id=a style=height:50%>x
8 200 | 8 19 | 8 19 | <body style=min-height:400px><div id=a style=height:50%>x
8 50 | 8 19 | 8 19 | <body style=max-height:100px><div id=a style=height:50%>x
49 150 | 49 19 | 49 19 | <body style=margin:0><p style='margin:30px 0 0'>x</p><div id=a style=height:50%>x
8 142 | 8 0 | 23 0 | <div><div style=min-height:9px><p style=margin:0><span><img id=a src=x style='height:50%;width:9px'>
8 142 | 8 19 | 8 19 | <div style=float:left><div id=a style=height:50%>x
8 40 | 8 19 | 8 19 | <div style=height:80px><div><div id=a style=height:50%>x
8 142 | 8 19 | 8 19 | <div style=display:inline-block><div id=a style=min-height:50%>x
8 19 | 8 19 | 8 19 | <div style=position:absolute><div id=a style=height:50%>x
8 9.5 | 8 9.5 | 8 9.5 | <div style=display:flex><div><div id=a style=height:50%>x
11 19 | 11 19 | 11 19 | <table><tr><td><div id=a style=height:50%>x</table>
30.5 39 | 31 40 | 31 40 | <table><tr><td height=80><div id=a style=height:50%>x</table>
40.5 19 | 41.5 19 | 41.5 19 | <table><tr><td height=80><div><div id=a style=height:50%>x</table>
30.5 39 | 41.5 19 | 41.5 19 | <table><tr><td height=80><div style=float:left><div id=a style=height:50%>x</table>
8 142 | 8 25 | 8 25 | <center><table id=a height=50%><tr><td>x</table></center>
36.391 19 | 8 19 | 8 19 | <div id=a style=position:relative;top:10%>x
8 19 | 8 19 | 8 19 | <div><div id=a style=position:relative;top:10%>x
8 19 | 8 19 | 8 19 | <div><span id=a style=position:relative;top:10%>x
27 6 | 27 6 | 36 6 | <div><div>q</div><img id=a src=x width=5 height=6 style=position:relative;top:10%></div>
55.391 6 | 27 6 | 36 6 | <body><div>q</div><img id=a src=x width=5 height=6 style=position:relative;top:10%>
35 6 | 35 6 | 44 6 | <div style=height:80px><div>q</div><img id=a src=x width=5 height=6 style=position:relative;top:10%></div>
30 40 | 39 40 | 37 40 | <table cellpadding=9><tr><td height=80><img id=a src=data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw== width=9 height=50%></table>
8 19 | 8 19 | 8 19 | <div style=display:flex><div id=a style=height:50%>x</div></div>
8 19 | 8 19 | 8 19 | <div style=display:inline-flex><div id=a style=min-height:50%>x</div></div>
# The height of a cell has its padding in it.
10 80 | 10 82 | 10 82 | <table><tr><td id=a height=80>x</table>
10 80 | 10 104 | 10 104 | <table><tr><td id=a style='height:80px;padding:9px;border:3px solid'>x</table>
10 37 | 10 37 | 10 37 | <table><tr><td id=a style='height:9px;padding:9px'>x</table>
19 62 | 19 80 | 19 80 | <table cellpadding=9><tr><td height=80><div id=a style=height:100%>x</table>
10 80 | 10 80 | 10 80 | <table><tr><td id=a style=height:80px;padding:9px;box-sizing:border-box>x</table>
# Lines: a box counts with a text in it, or an edge on the left or right.
8 6 | 8 6 | 8 19 | <div id=a><img src=x width=5 height=6>
10 8 | 10 8 | 10 21 | <table><tr><td id=a><img src=x width=5 height=6></table>
8 20 | 8 20 | 8 50 | <div id=a style=line-height:50px><span style=line-height:20px>x</span>
8 50 | 8 50 | 8 50 | <div id=a style=line-height:50px><span style=line-height:20px>x</span> <span style=line-height:20px>x</span>
8 20 | 8 20 | 8 50 | <div id=a style=line-height:50px> <span style=line-height:20px>x </span> <br>
8 50 | 8 50 | 8 50 | <div id=a style=line-height:50px><span style=line-height:20px>x</span>&nbsp;
8 20 | 8 20 | 8 50 | <div id=a style=line-height:50px;white-space:pre><span style=line-height:20px>x</span>
8 6 | 8 6 | 8 50 | <div id=a><span style=line-height:50px><img src=x width=5 height=6></span>
8 50 | 8 50 | 8 50 | <div id=a><span style=line-height:50px;padding-left:1px><img src=x width=5 height=6></span>
8 6 | 8 6 | 8 50 | <div id=a><span style=line-height:50px;margin-left:1px><img src=x width=5 height=6></span>
8 6 | 8 6 | 8 50 | <div id=a><span style='line-height:50px;border:1px solid;border-width:1px 0'><img src=x width=5 height=6></span>
8 56 | 8 56 | 8 100 | <div id=a><span style=line-height:50px;padding-left:1px><img src=x width=5 height=6><br><img src=x width=5 height=6></span>
8 56 | 8 56 | 8 100 | <div id=a><span style=line-height:50px;padding-right:1px><img src=x width=5 height=6><br><img src=x width=5 height=6></span>
8 0 | 8 0 | 8 50 | <div id=a><span style=line-height:50px;margin-left:1px></span>
8 30 | 8 30 | 8 30 | <div id=a><img src=x width=5 height=30 style=vertical-align:top>
8 30 | 8 30 | 8 30 | <div id=a><img src=x width=5 height=30 style=vertical-align:bottom><img src=x width=5 height=20 style=vertical-align:top>
8 13 | 8 13 | 8 19.438 | <div id=a><small><sup>x</sup></small>
8 19 | 8 19 | 8 19 | <div id=a><br>
8 15 | 8 15 | 8 19 | <div id=a><small><br></small>
8 15 | 8 15 | 8 19 | <div id=a><small>x</small><br>
8 15 | 8 15 | 8 19 | <div id=a><img src=x width=5 height=6><small><br></small>
8 6 | 8 6 | 8 19 | <div id=a><small><img src=x width=5 height=6><br></small>
8 25 | 8 25 | 8 38 | <div id=a><img src=x width=5 height=6><br><br>
8 12 | 13 12 | 13 30 | <pre id=a><img src=x width=5 height=6>&#10;<img src=x width=5 height=6></pre>
8 40 | 8 40 | 8 100 | <div id=a style=line-height:50px;width:30px><small style=line-height:20px>xxx</small> <small style=line-height:20px>yyy</small></div>
8 110 | 8 110 | 8 110 | <div style=float:left;width:50px;height:30px></div><div style=float:left;clear:left;width:300px;height:30px></div><div id=a><span style=line-height:50px;padding-left:1px><img src=x width=100 height=6></span></div>
8 50 | 8 50 | 8 50 | <div id=a style=line-height:50px><wbr><span style=line-height:20px>x</span></div>
8 50 | 8 50 | 8 50 | <div id=a style=line-height:50px><wbr><img src=x width=5 height=6></div>
8 20 | 8 20 | 8 50 | <div id=a style=line-height:50px><span style=line-height:20px>x</span><wbr></div>
8 70 | 8 70 | 8 100 | <div id=a style=line-height:50px><span style=line-height:20px>x</span><br><wbr><span style=line-height:20px>x</span></div>
8 40 | 8 40 | 8 100 | <div id=a style=line-height:50px;width:30px><span style=line-height:20px>xxx</span><wbr><span style=line-height:20px>yyy</span></div>
# Those of a list item keep that of the item.
8 38 | 16 38 | 16 38 | <ul><li id=a><img src=x width=5 height=6><br><img src=x width=5 height=6>
8 15 | 16 15 | 16 19 | <ul><li id=a><div><img src=x width=5 height=6></div>
8 34 | 16 34 | 16 38 | <ul><li id=a><small>x<br>y</small>
8 38 | 16 38 | 16 38 | <ul><li id=a><small>x</small><br><small>y</small>
8 100 | 16 100 | 16 100 | <ul style=line-height:50px><li id=a><small style=line-height:20px>x<br>y</small>
8 49 | 16 49 | 16 57 | <ul style=list-style-type:none><li id=a><small>x</small><div>y</div><small>z</small>
8 38 | 16 19 | 16 19 | <ul><li id=a><ul><li>x</ul></ul>
8 19 | 16 19 | 16 19 | <ul><li id=a><div><ul><li>x</ul></div></ul>
8 19 | 16 19 | 16 19 | <ul style=list-style-type:none><li id=a><ul><li>x</ul></ul>
8 19 | 16 19 | 16 19 | <ul><li id=a><ul></ul></ul>
# A picture that is not there has its text.
8 19 | 8 19 | 8 19 | <div id=a><img src=x alt=foo></div>
8 20 | 8 20 | 8 50 | <div id=a style=line-height:50px><small style=line-height:20px><img src=x alt=foo></small></div>
8 0 | 8 0 | 8 19 | <div id=a><img src=x alt=''></div>
"##;

#[test]
fn boxes_are_where_chrome_has_them() {
    let mut wrong = Vec::new();
    let pages = PAGES.lines().filter(|l| !l.starts_with('#'));
    for page in pages.filter(|l| !l.is_empty()) {
        let parts: Vec<&str> = page.splitn(4, " | ").collect();
        for (i, doctype) in ["", LIMITED, "<!DOCTYPE html>"].into_iter().enumerate() {
            let want: Vec<f32> = parts[i].split(' ').map(|v| v.parse().unwrap()).collect();
            let r = a(&format!("{doctype}{}", parts[3])).0;
            if (r.y - want[0]).abs() > 0.1 || (r.height - want[1]).abs() > 0.1 {
                wrong.push(format!("{doctype}{}: {} {}", parts[3], r.y, r.height));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The page is at least as high as the window.
#[test]
fn a_short_page_fills_the_window() {
    let of = |html: &str| a(html).1;
    assert_eq!(of("<p id=a>x"), 300.0);
    assert_eq!(of("<!DOCTYPE html><p id=a>x"), 51.0);
    assert_eq!(of("<div id=a style=height:400px>x</div><p>x"), 459.0);
}

/// The width of a box that is as wide as its content, with an image that is half as high as what is around it.
#[test]
fn the_width_of_an_image_comes_from_the_height_around_it() {
    let img = "<img src=img height=50%>";
    for (html, want) in [
        (format!("<div id=a style=float:left>{img}</div>"), 189.33),
        (
            format!("<div id=a style=float:left><div>{img}</div></div>"),
            189.33,
        ),
        (
            format!("<div id=a style=display:inline-block><div>{img}</div></div>"),
            189.33,
        ),
        (
            format!(
                "<div style=height:80px><div id=a style=float:left><div style=float:left>{img}"
            ),
            53.33,
        ),
        (
            format!("<div id=a style=position:absolute><div>{img}</div></div>"),
            12.0,
        ),
        (
            format!("<div id=a style=float:left;display:flex><div>{img}</div></div>"),
            12.0,
        ),
        (
            format!("<div id=a style=float:left;display:flex>{img}</div>"),
            12.0,
        ),
        (
            format!("<!DOCTYPE html><div style=height:80px><div id=a style=float:left><div>{img}"),
            12.0,
        ),
    ] {
        let width = a(&html).0.width;
        assert!((width - want).abs() < 0.1, "{html}: {width}");
    }
}

/// The least width of a cell has images in one line, unless white space is between them.
#[test]
fn images_in_a_cell_stay_together() {
    let two = "<img src=img><img src=img>";
    for (cell, want) in [
        (format!("<td id=a>{two}"), 26.0),
        (
            format!("<td id=a><b><img src=img></b><a><img src=img></a>"),
            26.0,
        ),
        (format!("<td id=a>x<img src=img>yy zz"), 44.0),
        (
            format!("<td id=a><img src=img><q style=display:inline-block;width:9px></q>"),
            23.0,
        ),
        (
            format!("<td id=a><q style=display:inline-block;width:9px></q><img src=img>"),
            14.0,
        ),
        (format!("<td id=a><img src=img> <img src=img>"), 14.0),
        (format!("<td id=a><img src=img><br><img src=img>"), 14.0),
        (format!("<td id=a width=1>{two}"), 14.0),
        (format!("<td id=a style=max-width:15px>{two}"), 17.0),
        (format!("<td id=a><div>{two}</div>"), 14.0),
        (
            format!("<td id=a><img src=x width=9 height=9><img src=x width=9 height=9>"),
            11.0,
        ),
    ] {
        let page = format!("<table width=1><tr>{cell}</table>");
        assert_eq!(a(&page).0.width, want, "{cell}");
        if cell.contains("img>yy") || want == 26.0 {
            assert!(
                a(&format!("<!DOCTYPE html>{page}")).0.width < want,
                "{cell}"
            );
        }
    }
}

/// In Chrome it is its box, or an icon of 16 px, or its text.
#[test]
fn a_broken_image_takes_room() {
    for (doctype, img, want) in [
        ("", "<img src=x alt=foo width=9 height=5>", 5.0),
        ("", "<img src=x>", 16.0),
        (LIMITED, "<img src=x>", 16.0),
        (LIMITED, "<img src=x width=90>", 16.0),
        (LIMITED, "<img src=x width=90 alt=foo>", 19.0),
        (LIMITED, "<img src=x width=90 height=40>", 40.0),
    ] {
        let page = format!("{doctype}<div id=a>{img}</div>");
        assert_eq!(a(&page).0.height, want, "{page}");
    }
}

/// `width` of a cell with `nowrap` is its least one.
#[test]
fn a_cell_with_nowrap_is_as_wide_as_it_says() {
    let of = |doctype: &str, cell: &str| {
        let page = format!("{doctype}<table width=20><tr><td id=a {cell}>x<td>y</table>");
        a(&page).0.width
    };
    assert_eq!(of("", "nowrap width=90"), 92.0);
    assert_eq!(of("", "nowrap style='width:90px;white-space:normal'"), 92.0);
    // Its text can still break.
    let text = "<table width=20><tr><td id=a nowrap style=white-space:normal>x x x<td>y</table>";
    assert_eq!(a(text).0.width, 12.0);
    for (doctype, cell) in [
        ("", "width=90"),
        ("", "width=90 style=white-space:nowrap"),
        ("", "nowrap width=90%"),
        ("<!DOCTYPE html>", "nowrap width=90"),
        (LIMITED, "nowrap width=90"),
    ] {
        assert_eq!(of(doctype, cell), 12.0, "{doctype}{cell}");
    }
}
