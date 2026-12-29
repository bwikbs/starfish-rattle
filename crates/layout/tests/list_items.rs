//! List items with blocks but without a line, with the numbers of Chrome 159 in a window of 400 x 300.

use starfish_dom::NodeId;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport, layout,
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

/// The border boxes of the elements `a` and `b` (left, top, width and height), and the page.
const PAGES: &str = r##"
# The marker makes room for itself at the top.
48 16 344 19 | 48 51 344 19 | <ul><li id=a><div></div></li><li id=b>
48 16 344 19 | 48 51 344 19 | <ul><li id=a><div></div><div></div></li><li id=b>
48 16 344 19 | 48 51 344 19 | <ul><li id=a><div><p></p></div></li><li id=b>
48 16 344 19 | 48 35 344 19 | <ul><li id=a><div style=height:5px></div></li><li id=b>
48 16 344 19 | 48 16 344 5 | <ul><li id=a><div id=b style=height:5px></div></li>
48 16 344 30 | 48 46 344 19 | <ul><li id=a><div style=height:30px></div></li><li id=b>
48 16 344 19 | 48 35 344 19 | <ul><li id=a style=padding:3px;border:solid><div></div></li><li id=b>
48 16 344 60 | 48 76 344 19 | <ul><li id=a style=padding:30px><div></div></li><li id=b>
48 16 344 19 | 48 35 344 19 | <ul><li id=a style=height:5px><div></div></li><li id=b>
48 16 344 19 | 48 35 344 19 | <ul><li id=a style=max-height:5px><div style=height:50px></div></li><li id=b>
48 16 344 35 | 48 67 344 19 | <ul><li id=a style=font-size:30px><div></div></li><li id=b>
48 16 344 19 | 48 35 344 19 | <ul><li id=a><div style=display:flex></div></li><li id=b>
# The margins stay as in an item without height.
48 43 344 19 | 48 78 344 19 | <div>x</div><ul><li id=a><div></div></li><li id=b>
53 40 334 19 | 48 64 344 19 | <ul><li>x<li id=a style=margin:5px><div></div></li><li id=b>
48 44 344 19 | 48 72 344 19 | <ul><li>x<li id=a><div style=margin:9px></div></li><li id=b>
48 35 344 19 | 8 70 384 19 | <ul><li>x<li id=a><div></div></li></ul><p id=b>x
# No room without a marker, or if the block is in an inline box.
48 16 344 0 | 48 16 344 0 | <ul style=list-style:none><li id=a><div></div></li><li id=b>
48 16 344 0 | 48 32 344 19 | <ul><li id=a><a><div></div></a></li><li id=b>
48 16 344 19 | 48 51 344 19 | <ul><li id=a><a><div></div></a><div></div></li><li id=b>
48 16 344 19 | 48 51 344 19 | <ul><li id=a><div><a><div></div></a></div></li><li id=b>
# It is on the first line if there is one.
48 16 344 19 | 48 16 344 19 | <ul><li id=a><div></div><div id=b>x</div></li>
48 16 344 19 | 48 35 344 19 | <ul><li id=a></li><li id=b>
48 16 344 19 | 88 16 304 19 | <ul><li id=a><ul><li id=b><div></div></li></ul></li></ul>
48 16 344 19 | 88 16 304 19 | <ul><li id=a><div></div><ul><li id=b><div></div></li></ul></li></ul>
48 8 344 19 | 48 35 344 19 | quirks:<ul><li id=a><div></div></li><li id=b>
48 8 344 38 | 88 27 304 19 | quirks:<ul><li id=a><ul><li id=b><div></div></li></ul></li></ul>
# In quirks mode it has a line of its own outside of a list, before a block.
8 8 384 19 | 8 43 384 19 | quirks:<li id=a><div></div></li><p id=b>x
8 8 384 24 | 8 27 384 5 | quirks:<li id=a><div id=b style=height:5px></div></li>
8 8 384 38 | 8 27 384 19 | quirks:<div><li id=a><b></b><div id=b>x</div></li></div>
8 8 384 38 | 8 27 384 19 | quirks:<li id=a>x<div id=b>x</div></li>
48 8 344 19 | 48 8 344 19 | quirks:<menu><div><li id=a><div id=b>x</div></li></div></menu>
48 8 344 19 | 48 8 344 19 | quirks:<dir><li id=a><div id=b>x</div></li></dir>
48 8 344 19 | 48 8 344 19 | quirks:<ol><li id=a><div id=b>x</div></li></ol>
8 8 384 19 | 8 8 384 19 | <li id=a><div id=b>x</div></li>
# An image has no marker beside it if it is a block.
48 16 344 6 | 48 16 9 6 | <ul><li id=a style=display:block><iframe id=b style=display:block;border:0 width=9 height=6></iframe></li></ul>
"##;

#[test]
fn boxes_are_those_of_chrome() {
    for case in PAGES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let parts: Vec<&str> = case.splitn(3, " | ").collect();
        let doc = match parts[2].strip_prefix("quirks:") {
            Some(page) => parse(page),
            None => parse(&format!("<!DOCTYPE html>{}", parts[2])),
        };
        let styled = style_tree(&doc, &[]);
        let viewport = Viewport::from_width(400.0);
        let tree = layout(&doc, &styled, viewport, &ImageSizes::new(), &Fixed);
        for (id, want) in [("a", parts[0]), ("b", parts[1])] {
            let mut nodes = (0..doc.len()).map(NodeId::from_index);
            let node = nodes.find(|n| doc.get_attribute(*n, "id") == Some(id));
            let r = node.and_then(|n| tree.box_for(n));
            let r = r.map(|b| tree.get(b).dimensions.border_box());
            let Some(r) = r else {
                assert_eq!(want, "-", "{id}: {case}");
                continue;
            };
            let want: Vec<f32> = want.split(' ').map(|v| v.parse().unwrap()).collect();
            let got = [r.x, r.y, r.width, r.height];
            let near = got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 0.02);
            assert!(near, "{id}: {got:?} in {case}");
        }
    }
}

/// Not where its content is.
#[test]
fn the_marker_is_at_the_top_edge() {
    let doc = parse("<!DOCTYPE html><ul><li style=padding:30px><div></div></ul>");
    let styled = style_tree(&doc, &[]);
    let viewport = Viewport::from_width(400.0);
    let tree = layout(&doc, &styled, viewport, &ImageSizes::new(), &Fixed);
    let mut boxes = tree.preorder().into_iter().map(|b| tree.get(b));
    let marker = boxes.find(|b| b.kind == BoxKind::Marker).unwrap();
    assert_eq!(marker.dimensions.content.y, 16.0);
}
