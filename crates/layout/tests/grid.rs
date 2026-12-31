// Ported from starfish-rs crates/layout/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Grids: the pages of the tests of starfish-rs, by their names, and those of docs/PLAN-M6.md 1.5 to 1.7. All numbers
//! are those of Chrome 159.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{BoxKind, BoxTree, FontQuery, ImageSizes, LineMetrics, NodeId, TextMeasurer, Viewport, layout};
use starfish_style::style_tree;

/// 10 px for each character, in lines of 20.
struct Tens;

impl TextMeasurer for Tens {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    fn line_metrics(&self, _: &FontQuery) -> LineMetrics {
        LineMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0, x_height: 0.0 }
    }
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

const CSS: &str = "body{margin:0;position:relative;font-size:0;line-height:0} body>div{display:grid;width:300px} \
    b{display:inline-block;height:10px;vertical-align:top}";

/// `{css|..}` is a `<div>`, and `[70]` a 70 x 10 block in a line. `~` is where a line can end, a backtick is a quote,
/// and «a» is the name of a line.
fn expand(page: &str) -> String {
    [("{", "<div style='"), ("|", "'>"), ("}", "</div>"), ("[", "<b style='width:"), ("]", "px'></b>"), ("~", "<wbr>"), ("`", "&quot;"), ("«", "["), ("»", "]")]
        .iter()
        .fold(page.to_string(), |page, (from, to)| page.replace(from, to))
}

/// Pages with a name, and the content boxes `x y width height` of their elements but the body and `<b>`.
fn check(pages: &[(&str, &str, &str)]) {
    for (name, page, want) in pages {
        let tree = lay_out(&expand(page), CSS);
        let mut got = Vec::new();
        for id in tree.preorder() {
            let b = tree.get(id);
            let is_b = b.kind == BoxKind::InlineBlock && !page.contains("inline-grid");
            if !is_b && matches!(b.kind, BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image) {
                let r = b.dimensions.content;
                let [x, y, w, h] = [r.x, r.y, r.width, r.height].map(|v| (v * 100.0 + 0.5).floor() / 100.0 + 0.0);
                got.push(format!("{x} {y} {w} {h}"));
            }
        }
        // Without the root and the body.
        assert_eq!(got[2..].join(", "), *want, "{name}: {page}");
    }
}

#[test]
fn sizes_of_tracks() {
    check(&[
        ("grid_fixed_2x2, grid_stretch_default_no_regression", "{width:200px;grid-template-columns:100px 100px;grid-template-rows:50px 50px|{|}{|}{|}{|}}", "0 0 200 100, 0 0 100 50, 100 0 100 50, 0 50 100 50, 100 50 100 50"),
        ("grid_fr_thirds", "{grid-template-columns:1fr 1fr 1fr|{|}{|}{|}}", "0 0 300 0, 0 0 100 0, 100 0 100 0, 200 0 100 0"),
        ("grid_fr_thirds_with_column_gap", "{grid-template-columns:1fr 1fr 1fr;column-gap:30px|{|}{|}{|}}", "0 0 300 0, 0 0 80 0, 110 0 80 0, 220 0 80 0"),
        ("grid_repeat_equals_fr", "{grid-template-columns:repeat(3,1fr)|{|}{|}{|}}", "0 0 300 0, 0 0 100 0, 100 0 100 0, 200 0 100 0"),
        ("grid_px_then_fr_fills", "{grid-template-columns:100px 1fr|{|}{|}}", "0 0 300 0, 0 0 100 0, 100 0 200 0"),
        ("grid_percent_track", "{grid-template-columns:50% 50%|{|}{|}}", "0 0 300 0, 0 0 150 0, 150 0 150 0"),
        ("grid_gap_adds_spacing", "{width:220px;grid-template-columns:100px 100px;grid-template-rows:50px 50px;gap:10px 20px|{|}{|}{|}{|}}", "0 0 220 110, 0 0 100 50, 120 0 100 50, 0 60 100 50, 120 60 100 50"),
        ("grid_minmax_fr_unbound", "{grid-template-columns:minmax(100px,1fr) 1fr|{|}{|}}", "0 0 300 0, 0 0 150 0, 150 0 150 0"),
        ("grid_minmax_min_floor_binds", "{grid-template-columns:minmax(200px,1fr) 1fr|{|}{|}}", "0 0 300 0, 0 0 200 0, 200 0 100 0"),
        ("grid_minmax_fixed_max_clamps", "{grid-template-columns:minmax(50px,80px) auto|{|[30]}{|[10]}}", "0 0 300 10, 0 0 80 10, 80 0 220 10"),
        ("grid_max_content_column_sized_to_item", "{grid-template-columns:max-content 1fr|{width:120px|}{|}}", "0 0 300 0, 0 0 120 0, 120 0 180 0"),
        ("grid_auto_column_max_content", "{grid-template-columns:auto 1fr|{|[60]}{|}}", "0 0 300 10, 0 0 60 10, 60 0 240 10"),
        ("auto auto", "{grid-template-columns:auto auto|{|[30]~[70]}{|[20]~[20]}}", "0 0 300 10, 0 0 180 10, 180 0 120 10"),
        ("auto auto in 100", "{grid-template-columns:auto auto;width:100px|{|[30]~[70]}{|[20]~[20]}}", "0 0 100 20, 0 0 75 20, 75 0 25 20"),
        ("auto auto in 50", "{grid-template-columns:auto auto;width:50px|{|[30]~[70]}{|[20]~[20]}}", "0 0 50 20, 0 0 70 20, 70 0 20 20"),
        ("content", "{grid-template-columns:min-content max-content auto|{|[30]~[70]}{|[30]~[70]}{|[30]~[70]}}", "0 0 300 20, 0 0 70 20, 70 0 100 20, 170 0 130 20"),
        ("0fr", "{grid-template-columns:0fr 1fr|{|[30]~[70]}{|[20]~[20]}}", "0 0 300 20, 0 0 70 20, 70 0 230 20"),
        ("1fr has a least size", "{grid-template-columns:1fr 1fr|{|[200]}{|}}", "0 0 300 10, 0 0 200 10, 200 0 100 10"),
        ("minmax(0,1fr) has none", "{grid-template-columns:minmax(0,1fr) 1fr|{|[200]}{|}}", "0 0 300 10, 0 0 150 10, 150 0 150 10"),
        ("a maximum below the minimum, as wide as it wants", "{float:left;width:auto;grid-template-columns:minmax(100px,50px) auto|{grid-column:2|[20]}}", "0 0 120 10, 100 0 20 10"),
        ("a maximum below the minimum", "{grid-template-columns:minmax(100px,50px) 1fr|{|}{|}}", "0 0 300 0, 0 0 100 0, 100 0 200 0"),
        ("minmax(auto,50px)", "{grid-template-columns:minmax(auto,50px) auto|{|[30]~[70]}{|[20]~[20]}}", "0 0 300 20, 0 0 50 20, 50 0 250 20"),
        ("minmax(auto,50px) with a width", "{grid-template-columns:minmax(auto,50px) auto|{width:90px|}{|[20]~[20]}}", "0 0 300 10, 0 0 90 10, 90 0 210 10"),
        ("minmax(min-content,50px)", "{grid-template-columns:minmax(min-content,50px) auto|{|[30]~[70]}{|[20]~[20]}}", "0 0 300 20, 0 0 70 20, 70 0 230 20"),
        ("less than 1fr in all", "{grid-template-columns:.2fr .3fr|{|}{|}}", "0 0 300 0, 0 0 60 0, 60 0 90 0"),
        ("percentages and a gap", "{grid-template-columns:10% 90%;gap:10px|{|}{|}}", "0 0 300 0, 0 0 30 0, 40 0 270 0"),
        ("up to the limits", "{grid-template-columns:repeat(4,minmax(50px,100px))|{|}{|}{|}{|}}", "0 0 300 0, 0 0 75 0, 75 0 75 0, 150 0 75 0, 225 0 75 0"),
        ("a negative calc()", "{grid-template-columns:calc(10% - 50px) auto|{|}{|}}", "0 0 300 0, 0 0 0 0, 0 0 300 0"),
        ("a third of 100", "{width:100px;grid-template-columns:repeat(3,auto)|{|}{|}{|}}", "0 0 100 0, 0 0 33.33 0, 33.33 0 33.33 0, 66.66 0 33.34 0"),
        ("percentages of the width", "{width:101.3px;grid-template-columns:33.3% 33.3%|{|}{|}}", "0 0 101.3 0, 0 0 33.72 0, 33.72 0 33.72 0"),
    ]);
}

#[test]
fn items_over_more_than_one_track() {
    check(&[
        ("auto auto", "{float:left;width:auto;grid-template-columns:auto auto|{grid-column:span 2|[100]~[60]}{|}{|}}", "0 0 160 10, 0 0 160 10, 0 10 80 0, 80 10 80 0"),
        ("50px auto", "{float:left;width:auto;grid-template-columns:50px auto|{grid-column:span 2|[100]}{|}{|}}", "0 0 100 10, 0 0 100 10, 0 10 50 0, 50 10 50 0"),
        ("min-content max-content", "{float:left;width:auto;grid-template-columns:min-content max-content|{grid-column:span 2|[100]~[60]}{|}{|}}", "0 0 160 10, 0 0 160 10, 0 10 50 0, 50 10 110 0"),
        ("auto 1fr", "{grid-template-columns:auto 1fr|{grid-column:span 2|[400]}{|}{|}}", "0 0 300 10, 0 0 300 10, 0 10 0 0, 0 10 300 0"),
        ("1fr 2fr", "{grid-template-columns:1fr 2fr|{grid-column:span 2|[400]}{|}{|}}", "0 0 300 10, 0 0 300 10, 0 10 100 0, 100 10 200 0"),
        ("minmax(10px,30px) auto", "{float:left;width:auto;grid-template-columns:minmax(10px,30px) auto|{grid-column:span 2|[100]~[60]}{|}{|}}", "0 0 160 10, 0 0 160 10, 0 10 30 0, 30 10 130 0"),
        ("minmax(10px,max-content) auto", "{float:left;width:auto;grid-template-columns:minmax(10px,max-content) auto|{grid-column:span 2|[100]~[60]}{|}{|}}", "0 0 160 10, 0 0 160 10, 0 10 40 0, 40 10 120 0"),
        ("minmax(10px,max-content) max-content", "{float:left;width:auto;grid-template-columns:minmax(10px,max-content) max-content|{grid-column:span 2|[100]~[60]}{|}{|}}", "0 0 160 10, 0 0 160 10, 0 10 10 0, 10 10 150 0"),
        ("over two of 40 and 10", "{float:left;width:auto;grid-template-columns:auto auto|{|[40]}{|[10]}{grid-column:span 2|[100]}}", "0 0 100 20, 0 0 65 10, 65 0 35 10, 0 10 100 10"),
        ("up to 50 and 10", "{float:left;width:auto;grid-template-columns:minmax(auto,50px) minmax(auto,10px)|{grid-column:span 2|[40]}{|}{|}}", "0 0 60 10, 0 0 60 10, 0 10 50 0, 50 10 10 0"),
        ("up to 50 and 10, and one unit more", "{float:left;width:auto;grid-template-columns:minmax(auto,50px) minmax(auto,10px)|{grid-column:span 2;width:60.02px|}{|}{|}}", "0 0 60.02 0, 0 0 60.02 0, 0 0 50.02 0, 50.02 0 10 0"),
        ("up to 20 and 20 and a gap", "{column-gap:10px;width:20px;grid-template-columns:minmax(auto,20px) minmax(auto,20px)|{grid-column:span 2|[80]}{|}{|}}", "0 0 20 10, 0 0 50 10, 0 10 20 0, 30 10 20 0"),
        ("min-content before max-content", "{float:left;width:auto;grid-template-columns:minmax(max-content,min-content) max-content|{grid-column:span 2|[100]~[60]}{|}{|}}", "0 0 160 10, 0 0 160 10, 0 10 50 0, 50 10 110 0"),
        ("the track without an item of its own", "{float:left;width:auto;grid-template-columns:auto auto|{|[40]}{grid-area:2/1/3/3|[100]~[60]}{grid-row:3|}}", "0 0 160 20, 0 0 40 10, 0 10 160 10, 0 20 40 0"),
        ("auto 0fr", "{float:left;width:auto;grid-template-columns:auto 0fr|{grid-column:span 2;padding:0 50px|}{grid-column:2|}}", "0 0 100 0, 50 0 0 0, 0 0 100 0"),
        ("0fr 0fr", "{float:left;width:auto;grid-template-columns:0fr 0fr|{grid-column:span 2;padding:0 50px|}{|}{|}}", "0 0 100 0, 50 0 0 0, 0 0 50 0, 50 0 50 0"),
        ("the edges first, and what is cut", "{width:0;grid-template-columns:repeat(3,min-content)|{grid-column:span 3;padding-left:.02px|[.0625]}{|}{|}{|}}", "0 0 0 10, 0.02 0 0.06 10, 0 10 0.02 0, 0.02 10 0.02 0, 0.03 10 0.05 0"),
        ("past the limits of content, by track", "{width:0;grid-template-columns:auto auto minmax(auto,5px)|{|[10]~[40]}{|[10]~[4]}{|}{grid-column:span 3;width:69.05px|}}", "0 0 0 10, 0 0 50.02 10, 50.02 0 14.03 10, 64.05 0 5 10, 0 10 69.05 0"),
        ("a gap is part of it", "{float:left;width:auto;gap:10px;grid-template-columns:auto 20px auto|{grid-column:span 3|[100]}{|}{|}{|}}", "0 0 100 20, 0 0 100 10, 0 20 30 0, 40 20 20 0, 70 20 30 0"),
        ("one over the other", "{float:left;width:auto;grid-template-columns:auto auto auto|{grid-column:1/3|[100]}{grid-column:2/4|[140]}{|}{|}{|}}", "0 0 190 20, 0 0 120 10, 50 10 140 10, 0 20 50 0, 50 20 70 0, 120 20 70 0"),
    ]);
}

/// What an item is at least, in `1fr 1fr`.
#[test]
fn least_sizes_of_items() {
    check(&[
        ("overflow", "{grid-template-columns:1fr 1fr|{overflow:hidden|[200]}{|}}", "0 0 300 10, 0 0 150 10, 150 0 150 10"),
        ("min-width: 0", "{grid-template-columns:1fr 1fr|{min-width:0|[200]}{|}}", "0 0 300 10, 0 0 150 10, 150 0 150 10"),
        ("min-width: 170px", "{grid-template-columns:1fr 1fr|{min-width:170px|[20]}{|}}", "0 0 300 10, 0 0 170 10, 170 0 130 10"),
        ("width", "{grid-template-columns:1fr 1fr|{width:200px|[20]}{|}}", "0 0 300 10, 0 0 200 10, 200 0 100 10"),
        ("width and overflow", "{grid-template-columns:1fr 1fr|{width:200px;overflow:hidden|[20]}{|}}", "0 0 300 10, 0 0 200 10, 200 0 100 10"),
        ("max-width", "{grid-template-columns:1fr 1fr|{max-width:160px|[200]}{|}}", "0 0 300 10, 0 0 160 10, 160 0 140 10"),
        ("width: 50%", "{grid-template-columns:1fr 1fr|{width:50%|[200]}{|}}", "0 0 300 10, 0 0 100 10, 200 0 100 10"),
        ("edges", "{grid-template-columns:1fr 1fr|{margin:0 5px;padding:0 7px;border:solid;border-width:0 3px|[200]}{|}}", "0 0 300 10, 15 0 200 10, 230 0 70 10"),
        ("width: 200% in minmax(auto,10px)", "{grid-template-columns:minmax(auto,10px) auto|{width:200%|[30]}{|}}", "0 0 300 10, 0 0 20 10, 10 0 290 10"),
        ("min-width and edges in minmax(auto,10px)", "{grid-template-columns:minmax(auto,10px) auto|{min-width:20px;padding:0 5px|}{|}}", "0 0 300 0, 5 0 20 0, 30 0 270 0"),
        ("min-height and edges in minmax(auto,10px)", "{grid-auto-rows:minmax(auto,10px)|{min-height:20px;padding:10% 0|}{|}}", "0 0 300 90, 0 30 300 20, 0 80 300 10"),
        ("an image that is cut", "{width:60px;grid-template-columns:1fr 1fr|<img src=a style='overflow:hidden'>{|}}", "0 0 60 20, 0 0 40 20, 30 0 30 20"),
        ("a track past its maximum", "{width:60px;grid-template-columns:minmax(auto,10px) minmax(auto,20px)|{min-width:50px|}{grid-column:1/3;grid-row:2|[100]}}", "0 0 60 10, 0 0 50 0, 0 0 60 10"),
        ("tracks past their maximum", "{width:0px;grid-template-columns:repeat(2,minmax(auto,10px)) minmax(auto,40px)|{grid-column:1/3;min-width:50px|}{grid-column:1/4;grid-row:2|[100]}}", "0 0 0 10, 0 0 50 0, 0 0 60 10"),
        ("a maximum below the minimum", "{width:0px;grid-template-columns:minmax(auto,20px) minmax(100px,50px)|{grid-column:1/3|[300]}}", "0 0 0 10, 0 0 120 10"),
        ("more edges than minmax(auto,10px)", "{grid-template-columns:minmax(auto,10px) auto|{padding:0 20px|[30]}{|}}", "0 0 300 10, 20 0 0 10, 40 0 260 10"),
        ("edges in percent", "{float:left;width:auto;grid-template-columns:auto auto|{margin:0 10%|[50]}{padding:0 10%|[50]}}", "0 0 100 10, 5 0 40 10, 55 0 40 10"),
        ("a negative margin", "{float:left;width:auto;grid-template-columns:auto auto|{margin-left:-30px|[100]}{|[20]}}", "0 0 90 10, -30 0 100 10, 70 0 20 10"),
        ("an image", "{width:60px;grid-template-columns:1fr 1fr|<img src=a>{|}}", "0 0 60 20, 0 0 40 20, 40 0 20 20"),
        ("an image with a max-width", "{width:60px;grid-template-columns:1fr 1fr|<img src=a style='max-width:100%'>{|}}", "0 0 60 15, 0 0 30 15, 30 0 30 15"),
        ("a grid", "{grid-template-columns:1fr 1fr|{display:grid;grid-template-columns:200px|}{|}}", "0 0 300 0, 0 0 200 0, 200 0 100 0"),
        ("a flex container", "{width:100px;grid-template-columns:1fr 20px|{display:flex|{|[60]}{|[60]}}{|}}", "0 0 100 10, 0 0 120 10, 0 0 60 10, 60 0 60 10, 120 0 20 10"),
        ("overflow in a row", "{height:40px;grid-template-rows:1fr|{overflow:hidden|{height:50px|}}}", "0 0 300 40, 0 0 300 40, 0 0 300 50"),
        ("content in a row", "{height:40px;grid-template-rows:1fr|{|{height:50px|}}}", "0 0 300 40, 0 0 300 50, 0 0 300 50"),
    ]);
}

#[test]
fn rows() {
    check(&[
        ("grid_implicit_row_auto_height", "{width:100px;grid-template-columns:100px|{|[10]}{height:25px|}{|[10]}}", "0 0 100 45, 0 0 100 10, 0 10 100 25, 0 35 100 10"),
        ("grid_container_auto_height", "{width:100px;grid-template-rows:30px 30px;row-gap:10px|{|}{|}}", "0 0 100 70, 0 0 100 30, 0 40 100 30"),
        ("implicit_tracks", "{width:200px;grid-auto-rows:10px 25px|{|}{|}{|}}", "0 0 200 45, 0 0 200 10, 0 10 200 25, 0 35 200 10"),
        ("after the template", "{grid-template-rows:5px 6px;grid-auto-rows:20px 30px|{|}{|}{|}{|}{|}}", "0 0 300 81, 0 0 300 5, 0 5 300 6, 0 11 300 20, 0 31 300 30, 0 61 300 20"),
        ("before the first line", "{grid-template-rows:5px;grid-auto-rows:1px 2px 3px|{grid-row:-5|}{|}}", "0 0 300 11, 0 0 300 1, 0 1 300 2"),
        ("two before the first line", "{grid-template-rows:5px;grid-auto-rows:1px 2px 3px|{grid-row:-4|}{|}}", "0 0 300 10, 0 0 300 2, 0 2 300 3"),
        ("before and after the first column", "{grid-template-columns:5px;grid-auto-columns:1px 2px 3px|{grid-column:-5|}{grid-column:4|}{grid-column:3|}{grid-column:1|}}", "0 0 300 0, 0 0 1 0, 14 0 3 0, 12 0 2 0, 6 0 5 0"),
        ("1fr 2fr", "{grid-template-rows:1fr 2fr|{height:10px|}{height:30px|}}", "0 0 300 45, 0 0 300 10, 0 15 300 30"),
        ("a maximum below the minimum", "{grid-template-rows:minmax(50px,20px)|}", "0 0 300 50"),
        ("min-height", "{grid-template-rows:auto 1fr auto;min-height:100px|{|[1]}{|[1]}{|{height:30px|}}}", "0 0 300 100, 0 0 300 10, 0 10 300 60, 0 70 300 30, 0 70 300 30"),
        ("max-height and fr", "{grid-template-rows:1fr 1fr;max-height:40px|{|[1]}{|{height:50px|}}}", "0 0 300 40, 0 0 300 10, 0 10 300 50, 0 10 300 50"),
        ("max-height and minmax()", "{grid-template-rows:repeat(2,minmax(auto,34px)) 10%;max-height:40px|{|}{|}{|}}", "0 0 300 40, 0 0 300 18, 0 18 300 18, 0 36 300 4"),
        ("max-height and a least size in percent", "{grid-template-rows:minmax(10%,34px) minmax(auto,34px);max-height:40px|{|}{|}}", "0 0 300 40, 0 0 300 22, 0 22 300 18"),
        ("max-height and a largest size in percent", "{grid-template-rows:minmax(auto,60%) minmax(auto,34px);max-height:40px|{|{height:30px|}}{|}}", "0 0 300 40, 0 0 300 24, 0 0 300 30, 0 24 300 16"),
        ("max-height and a gap in percent", "{grid-template-rows:repeat(2,minmax(auto,34px));gap:10%;max-height:40px|{|}{|}}", "0 0 300 40, 0 0 300 18, 0 22 300 18"),
        ("max-height without a percentage", "{grid-template-rows:repeat(2,minmax(auto,34px));max-height:40px|{|}{|}}", "0 0 300 40, 0 0 300 34, 0 34 300 34"),
        ("height", "{grid-template-rows:auto 1fr;height:100px|{|[1]}{|}}", "0 0 300 100, 0 0 300 10, 0 10 300 90"),
        ("too low", "{height:30px;grid-template-rows:auto auto|{|[1]}{|{height:50px|}}}", "0 0 300 30, 0 0 300 10, 0 10 300 50, 0 10 300 50"),
        ("percentages of what they come to", "{grid-template-rows:50% 50%|{|[1]}{|{height:30px|}}}", "0 0 300 40, 0 0 300 20, 0 20 300 20, 0 20 300 30"),
        ("a gap in percent", "{row-gap:10%|{|[1]}{|{height:30px|}}}", "0 0 300 40, 0 0 300 10, 0 14 300 30, 0 14 300 30"),
        ("a span over an fr", "{grid-template-columns:1fr 1fr;grid-template-rows:min-content 1fr|{|[1]}{grid-row:span 2|{height:100px|}}{|{height:20px|}}}", "0 0 300 100, 0 0 150 10, 150 0 150 100, 150 0 150 100, 0 10 150 90, 0 10 150 20"),
        ("a span over two", "{grid-template-columns:1fr 1fr;grid-template-rows:min-content min-content|{|[1]}{grid-row:span 2|{height:100px|}}{|{height:20px|}}}", "0 0 300 100, 0 0 150 45, 150 0 150 100, 150 0 150 100, 0 45 150 55, 0 45 150 20"),
        ("less than 1fr", "{grid-template-rows:.2fr 1fr|{|}{|{height:15px|}}}", "0 0 300 18, 0 0 300 2.98, 0 2.98 300 15, 0 2.98 300 15"),
        ("fr that are cut", "{height:223.55px;grid-template-rows:.2fr .2fr 1fr|{|}{|}{height:96.1px|}}", "0 0 300 223.55, 0 0 300 31.92, 0 31.92 300 31.94, 0 63.86 300 96.09"),
        ("less than 1fr in all", "{grid-auto-rows:.2fr|{|{height:25px|}}{|}}", "0 0 300 30, 0 0 300 25, 0 0 300 25, 0 25 300 1"),
    ]);
}

/// The height of its area is that of an item, and what is in it goes by that.
#[test]
fn heights_of_items() {
    check(&[
        ("grid_item_with_its_own_height_is_not_stretched", "{grid-template-rows:200px|{height:40px|}}", "0 0 300 200, 0 0 300 40"),
        ("grid_stretch_respects_max_size", "{grid-template-columns:200px;grid-template-rows:200px|{max-width:120px;max-height:50px|{height:100%|}}}", "0 0 300 200, 0 0 120 50, 0 0 120 50"),
        ("auto_tracks_hold_the_items_boxes", "{width:100px|{margin:10px 0;padding:20px;border:3px solid;height:10px|}}", "0 0 100 76, 23 33 54 10"),
        ("border_box_container_height_holds_the_padding", "{grid-template-rows:1fr;box-sizing:border-box;height:200px;padding-top:150px|{|}}", "0 150 300 50, 0 150 300 50"),
        ("half of an auto row", "{|{height:50%|[1]}{|{height:20px|}}}", "0 0 300 30, 0 0 300 5, 0 10 300 20, 0 10 300 20"),
        ("half of the one it fills", "{height:80px|{|{height:50%|}}}", "0 0 300 80, 0 0 300 80, 0 0 300 40"),
        ("half of one that is not known", "{|{|{height:50%|[1]}}}", "0 0 300 10, 0 0 300 10, 0 0 300 5"),
        ("min-height", "{|{min-height:50px|[1]}}", "0 0 300 50, 0 0 300 50"),
        ("margins do not meet", "{|{margin:5px 7px|{margin:20px 0;height:10px|}}{margin:5px 0|}}", "0 0 300 70, 7 5 286 50, 7 25 286 10, 0 65 300 0"),
        ("edges in percent of the column", "{grid-template-columns:50px 1fr|{margin-top:10%;padding:10%|[1]}{|}}", "0 0 300 25, 5 10 40 10, 50 0 250 25"),
        ("relative in percent of the area", "{grid-template-columns:50px 1fr;grid-template-rows:40px|{|}{position:relative;left:10%;top:50%|}}", "0 0 300 40, 0 0 50 40, 75 20 250 40"),
    ]);
}

/// `float` and `inline-grid`.
#[test]
fn widths_of_the_container() {
    check(&[
        ("1fr 3fr", "{float:left;width:auto;grid-template-columns:1fr 3fr|{|[30]~[70]}{|[20]~[20]}}", "0 0 400 10, 0 0 100 10, 100 0 300 10"),
        ("minmax(0,1fr) 2fr", "{float:left;width:auto;grid-template-columns:minmax(0,1fr) 2fr|{|[30]~[70]}{|[20]~[20]}}", "0 0 300 10, 0 0 100 10, 100 0 200 10"),
        ("50% 50%", "{float:left;width:auto;grid-template-columns:50% 50%|{|[30]~[70]}{|[20]~[20]}}", "0 0 140 20, 0 0 70 20, 70 0 70 20"),
        ("a gap in percent", "{float:left;width:auto;gap:10%;grid-template-columns:auto auto|{|[30]~[70]}{|[20]~[20]}}", "0 0 140 20, 0 0 88 20, 102 0 38 20"),
        ("1fr 1fr in 60", "{display:block;width:60px|{display:grid;float:left;grid-template-columns:1fr 1fr|{|[30]~[70]}{|[20]~[20]}}}", "0 0 60 0, 0 0 90 20, 0 0 70 20, 70 0 20 20"),
        ("inline-grid", "{display:inline-grid;vertical-align:top;width:auto;grid-template-columns:auto auto|{|{width:30px;height:10px|}}{|}}", "0 0 30 10, 0 0 30 10, 0 0 30 10, 30 0 0 10"),
    ]);
}

#[test]
fn places() {
    let tracks = "grid-template-columns:repeat(3,10px);grid-template-rows:10px 10px;grid-auto-rows:10px;grid-auto-columns:10px";
    let pages = [
        ("grid_auto_placement_wraps_implicit_row", "{|}{|}{|}{|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10, 0 10 10 10"),
        ("grid_auto_skips_explicitly_placed_cell", "{|}{grid-column:2;grid-row:1|}{|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10"),
        ("grid_fixed_row_no_room_adds_a_column", "{grid-row:1;grid-column:1/4|}{grid-row:1|}", "0 0 300 20, 0 0 30 10, 30 0 10 10"),
        ("grid_explicit_column_span", "{grid-column:1/3|}", "0 0 300 20, 0 0 20 10"),
        ("grid_row_placement_explicit", "{grid-row:2|}", "0 0 300 20, 0 10 10 10"),
        ("grid_row_span_two", "{grid-row:span 2|}{|}", "0 0 300 20, 0 0 10 20, 10 0 10 10"),
        ("a row before those without one", "{|}{grid-row:1|}{grid-row:1|}{|}", "0 0 300 20, 20 0 10 10, 0 0 10 10, 10 0 10 10, 0 10 10 10"),
        ("never back", "{grid-column:3|}{grid-column:1|}{grid-column:2|}{|}", "0 0 300 20, 20 0 10 10, 0 10 10 10, 10 10 10 10, 20 10 10 10"),
        ("a span at the end of a row", "{|}{|}{grid-column:span 2|}{|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 0 10 20 10, 20 10 10 10"),
        ("span 5", "{grid-column:span 5|}{|}", "0 0 300 20, 0 0 50 10, 0 10 10 10"),
        ("line 5", "{grid-column:5|}{|}", "0 0 300 20, 40 0 10 10, 0 10 10 10"),
        ("line -1", "{grid-column:-1|}{|}", "0 0 300 20, 30 0 10 10, 0 10 10 10"),
        ("line -5", "{grid-column:-5|}{|}{|}{|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10, 30 0 10 10"),
        ("lines -6 and -5", "{grid-column:-6/-5|}{|}{|}{|}{|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10, 30 0 10 10, 40 0 10 10"),
        ("row -4", "{grid-row:-4|}{|}{|}{|}{|}", "0 0 300 30, 0 0 10 10, 10 0 10 10, 20 0 10 10, 0 10 10 10, 10 10 10 10"),
        ("1/-1", "{grid-column:1/-1|}{|}", "0 0 300 20, 0 0 30 10, 0 10 10 10"),
        ("3/1", "{grid-column:3/1|}{|}", "0 0 300 20, 0 0 20 10, 20 0 10 10"),
        ("2/2", "{grid-column:2/2|}{|}", "0 0 300 20, 10 0 10 10, 20 0 10 10"),
        ("2/span 2", "{grid-column:2/span 2|}{|}", "0 0 300 20, 10 0 20 10, 0 10 10 10"),
        ("span 2/3", "{grid-column:span 2/3|}{|}", "0 0 300 20, 0 0 20 10, 20 0 10 10"),
        ("span 2/1", "{grid-column:span 2/1|}{|}", "0 0 300 20, 0 0 20 10, 20 0 10 10"),
        ("span 2/span 3", "{grid-column:span 2/span 3|}{|}", "0 0 300 20, 0 0 20 10, 20 0 10 10"),
        ("auto/3", "{grid-column:auto/3|}{|}", "0 0 300 20, 10 0 10 10, 20 0 10 10"),
        ("0 and 1.5", "{|}{grid-column:0|}{grid-column:1.5|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10"),
        ("two lines", "{grid-area:2/2|}{|}", "0 0 300 20, 10 10 10 10, 0 0 10 10"),
        ("three lines", "{grid-area:1/2/3|}{|}", "0 0 300 20, 10 0 10 20, 0 0 10 10"),
        ("four lines", "{grid-area:1/1/3/4|}{|}", "0 0 300 30, 0 0 30 20, 0 20 10 10"),
        ("over each other", "{grid-area:1/1|}{grid-area:1/1|}{|}", "0 0 300 20, 0 0 10 10, 0 0 10 10, 10 0 10 10"),
        ("a hole that is too small", "{grid-area:1/2|}{grid-row:1;grid-column:span 2|}{grid-row:1|}", "0 0 300 20, 10 0 10 10, 20 0 20 10, 40 0 10 10"),
        ("order", "{order:2|}{order:1|}{|}{order:-1|}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10, 0 10 10 10"),
    ];
    let pages: Vec<_> = pages.iter().map(|(name, items, want)| (*name, format!("{{{tracks}|{items}}}"), *want)).collect();
    check(&pages.iter().map(|(name, page, want)| (*name, &page[..], *want)).collect::<Vec<_>>());
}

/// `grid_named_area_*` of starfish-rs, and docs/PLAN-M6.md 1.6 with names. The style of the grid is before the first `|`.
#[test]
fn names_of_lines_and_areas() {
    let pages = [
        ("grid_named_area_placement", "width:200px;grid-template-columns:100px 100px;grid-template-rows:30px 30px;grid-template-areas:`a b` `a c`|{grid-area:a|}{grid-area:b|}{grid-area:c|}}", "0 0 200 60, 0 0 100 60, 100 0 100 30, 100 30 100 30"),
        ("grid_named_area_multi_column", "width:200px;grid-template-columns:100px 100px;grid-template-rows:30px 30px;grid-template-areas:`hd hd` `main side`|{grid-area:hd|}{grid-area:main|}{grid-area:side|}}", "0 0 200 60, 0 0 200 30, 0 30 100 30, 100 30 100 30"),
        ("grid_named_area_missing_takes_the_first_implicit_lines", "width:200px;grid-template-columns:100px 100px;grid-template-rows:30px;grid-template-areas:`x y`|{grid-area:nope|}}", "0 0 200 50, 210 40 10 10"),
        ("grid_area_height_is_the_items_containing_block_height", "grid-template:`a` 200px|{grid-area:a|{height:50%|}}{grid-area:a;padding:10px|{height:50%|}}{grid-area:a;height:25%|}}", "0 0 300 200, 0 0 10 200, 0 0 10 100, 10 10 0 180, 10 10 0 90, 0 0 10 50"),
        ("areas", "grid-template:`a a b` 10px `c . b` 10px/10px 10px 10px|{grid-area:b|}{grid-area:c|}{grid-area:a|}{|}}", "0 0 300 20, 20 0 10 20, 0 10 10 10, 0 0 20 10, 10 10 10 10"),
        ("no such area", "grid-template:`a a b` 10px `c . b` 10px/10px 10px 10px|{grid-area:zz|}{|}}", "0 0 300 40, 40 30 10 10, 0 0 10 10"),
        ("the case of an area", "grid-template:`a a b` 10px `c . b` 10px/10px 10px 10px|{grid-area:A|}{|}}", "0 0 300 40, 40 30 10 10, 0 0 10 10"),
        ("the edges of areas", "grid-template:`a a b` 10px `c . b` 10px/10px 10px 10px|{grid-column:a-start/b-end;grid-row:c|}{grid-column:a-end|}{grid-column:b-start/span 2|}}", "0 0 300 30, 0 10 30 10, 20 0 10 10, 20 20 20 10"),
        ("the columns of an area, then its rows", "grid-template:`a a b` 10px `c . b` 10px/10px 10px 10px|{grid-column:a|}{grid-row:b|}{|}}", "0 0 300 30, 0 20 20 10, 0 0 10 20, 20 20 10 10"),
        ("a number is not for areas", "grid-template:`a a b` 10px `c . b` 10px/10px 10px 10px|{grid-row:1;grid-column:a 1|}{grid-row:2;grid-column:a 2|}{grid-row:3;grid-column:a-start 1|}{grid-row:4;grid-column:a-start/span b-end|}{grid-row:5;grid-column:span a-start/b-end|}}", "0 0 300 50, 40 0 10 10, 50 10 10 10, 0 20 10 10, 0 30 30 10, 0 40 30 10"),
        ("an area is wider than the columns", "grid-template-columns:20px;grid-template-areas:`a b c d`|{grid-area:d|}{grid-area:a|}{grid-column:-1|}{grid-column:-4|}}", "0 0 300 20, 40 0 10 10, 0 0 20 10, 50 0 10 10, 20 10 10 10"),
        ("rows of areas have the automatic sizes", "grid-auto-rows:20px 30px 40px;grid-template-rows:5px;grid-template-areas:`a` `b` `c`|{grid-area:a|}{grid-area:b|}{grid-area:c|}{|}{|}}", "0 0 300 115, 0 0 10 5, 0 5 10 20, 0 25 10 30, 0 55 10 40, 0 95 10 20"),
        ("a row before those of areas", "grid-auto-rows:20px 30px 40px;grid-template-areas:`a` `b`|{grid-area:a|}{grid-area:b|}{grid-row:-4|}}", "0 0 300 90, 0 40 10 20, 0 60 10 30, 0 0 10 40"),
        ("rows keep their limits", "grid-auto-rows:minmax(auto,93px)|{grid-row:6/span 4|{height:47px|}}{|{height:5px|}}}", "0 0 300 837, 0 465 10 372, 0 465 10 47, 0 0 10 93, 0 0 10 5"),
        ("rows of areas and those after them are apart", "grid-auto-rows:auto;grid-template-areas:`.`|{grid-row:1/span 5|{height:32px|}}{grid-row:3/span 5|{height:21px|}}}", "0 0 300 40.41, 0 0 10 32, 0 0 10 32, 10 12.78 10 27.63, 10 12.78 10 21"),
        ("areas give columns to the others", "grid-template-areas:`a a b`|{|}{|}{|}{|}}", "0 0 300 20, 0 0 10 10, 10 0 10 10, 20 0 10 10, 0 10 10 10"),
        ("areas of no use", "grid-template-areas:`a b`;grid-template-areas:`a b` `b a`;grid-template-areas:`a b` `c`|{grid-area:b|}{|}}", "0 0 300 10, 10 0 10 10, 0 0 10 10"),
        ("a line and the edge of an area", "grid-template-columns:10px «a-start» 10px 10px «a-start» 10px;grid-template-areas:`. a a .`|{grid-row:1;grid-column:a-start 2|}{grid-row:2;grid-column:a|}{grid-row:3;grid-column:a-start 3|}{grid-row:4;grid-column:a-start -1|}{grid-row:5;grid-column:a-start -2|}{grid-row:6;grid-column:a-start -3|}}", "0 0 300 60, 40 0 10 10, 20 10 20 10, 60 20 10 10, 40 30 10 10, 20 40 10 10, 0 50 10 10"),
        ("the edge of an area before a line", "grid-template-columns:10px 10px 10px «a-start» 10px;grid-template-areas:`. a a .`|{grid-row:1;grid-column:a-start 1|}{grid-row:2;grid-column:a-start 2|}{grid-row:3;grid-column:a-start 3|}{grid-row:4;grid-column:a-start -1|}{grid-row:5;grid-column:a-start -2|}{grid-row:6;grid-column:a-start -3|}}", "0 0 300 60, 20 0 10 10, 40 10 10 10, 60 20 10 10, 40 30 10 10, 20 40 10 10, 0 50 10 10"),
        ("the last line, and before the first", "grid-template-columns:10px 10px «y»|{grid-row:1;grid-column:y -1|}{grid-row:2;grid-column:span y/-6|}{grid-row:3;grid-column:span y 2/-4|}}", "0 0 300 30, 60 0 10 10, 0 10 10 10, 10 20 20 10"),
        ("lines before and in an area", "grid-template-columns:«a-start» 10px 10px «a-end» 10px 10px;grid-template-areas:`. a a .`|{grid-row:1;grid-column:a|}{grid-row:2;grid-column:a-start 2|}{grid-row:3;grid-column:a-end 2|}{grid-row:4;grid-column:a-start -2|}{grid-row:5;grid-column:span 2 a-start/5|}{grid-row:6;grid-column:1/span 2 a-end|}}", "0 0 300 60, 0 0 20 10, 10 10 10 10, 30 20 10 10, 0 30 10 10, 0 40 40 10, 0 50 30 10"),
        ("a line that is called as an area", "grid-template-columns:«a» 10px 10px 10px 10px;grid-template-areas:`. a a .`|{grid-row:1;grid-column:a|}{grid-row:2;grid-column:a 1|}}", "0 0 300 20, 10 0 20 10, 0 10 10 10"),
        ("foo-start and foo-end", "grid-template-columns:10px «foo-start» 10px 10px «foo-end»|{grid-row:1;grid-column:foo|}{grid-row:2;grid-column:foo/auto|}{grid-row:3;grid-column:auto/foo|}}", "0 0 300 30, 10 0 20 10, 10 10 10 10, 20 20 10 10"),
        ("only foo-end", "grid-template-columns:10px «foo-end» 10px 10px|{grid-row:1;grid-column:foo|}{grid-row:2;grid-column:auto/foo|}{grid-row:3;grid-column:foo/auto|}}", "0 0 300 30, 10 0 30 10, 0 10 10 10, 40 20 10 10"),
        ("lines by name", "grid-template-columns:«x» 10px «y» 10px «x» 10px «y»|{grid-row:1;grid-column:y|}{grid-row:2;grid-column:x 2|}{grid-row:3;grid-column:x/y|}{grid-row:4;grid-column:x/y 2|}{grid-row:5;grid-column:y/x|}{grid-row:6;grid-column:x 2/x 2|}}", "0 0 300 60, 10 0 10 10, 20 10 10 10, 0 20 10 10, 0 30 30 10, 0 40 10 10, 20 50 10 10"),
        ("lines by name and number", "grid-template-columns:«x» 10px «y» 10px «x» 10px «y»|{grid-row:1;grid-column:x -1|}{grid-row:2;grid-column:x 3|}{grid-row:3;grid-column:x 4|}{grid-row:4;grid-column:x -2|}{grid-row:5;grid-column:x -3|}{grid-row:6;grid-column:x -4|}}", "0 0 300 60, 40 0 10 10, 60 10 10 10, 70 20 10 10, 20 30 10 10, 10 40 10 10, 0 50 10 10"),
        ("spans ahead to a name", "grid-template-columns:«x» 10px «y» 10px «x» 10px «y»|{grid-row:1;grid-column:x 2/span y|}{grid-row:2;grid-column:1/span x|}{grid-row:3;grid-column:1/span x 2|}{grid-row:4;grid-column:1/span x 3|}{grid-row:5;grid-column:7/span x|}{grid-row:6;grid-column:-7/span x|}}", "0 0 300 60, 50 0 10 10, 30 10 20 10, 30 20 40 10, 30 30 50 10, 90 40 10 10, 0 50 30 10"),
        ("spans back to a name", "grid-template-columns:«x» 10px «y» 10px «x» 10px «y»|{grid-row:1;grid-column:span x/4|}{grid-row:2;grid-column:span x 2/4|}{grid-row:3;grid-column:span x 3/4|}{grid-row:4;grid-column:span y/x|}{grid-row:5;grid-column:span x/9|}{grid-row:6;grid-column:span 2 x/-1|}{grid-row:7;grid-column:span y/-6|}}", "0 0 300 70, 50 0 10 10, 30 10 30 10, 20 20 40 10, 20 30 10 10, 50 40 60 10, 30 50 30 10, 0 60 10 10"),
        ("two spans with names", "grid-template-columns:«x» 10px «y» 10px «x» 10px «y»|{grid-row:1;grid-column:span x/span 2|}{grid-row:2;grid-column:span 2/span x|}{grid-row:3;grid-column:span y/span x|}{grid-row:4;grid-column:auto/span x|}{grid-row:5;grid-column:span y/auto|}}", "0 0 300 50, 0 0 10 10, 0 10 20 10, 0 20 10 10, 0 30 10 10, 0 40 10 10"),
        ("lines without a name", "grid-template-columns:repeat(3,10px)|{grid-row:1;grid-column:zz|}{grid-row:2;grid-column:zz/span 2|}{grid-row:3;grid-column:span zz|}{grid-row:4;grid-column:2/span zz|}{grid-row:5;grid-column:zz 3|}{grid-row:6;grid-column:zz -2|}{grid-row:7;grid-column:zz/zz 2|}{grid-row:8;grid-column:span zz 2/-1|}}", "0 0 300 80, 60 0 10 10, 60 10 20 10, 0 20 10 10, 30 30 30 10, 80 40 10 10, 0 50 10 10, 60 60 10 10, 0 70 50 10"),
        ("a line has a name once", "grid-template-columns:«a a» 10px repeat(2,«a» 10px «a»)|{grid-row:1;grid-column:a 2|}{grid-row:2;grid-column:a 3|}{grid-row:3;grid-column:a 4|}{grid-row:4;grid-column:a 5|}}", "0 0 300 40, 10 0 10 10, 20 10 10 10, 30 20 10 10, 40 30 10 10"),
        ("names in repeat()", "grid-template-columns:repeat(30,«k» 1px «l»)|{grid-row:1;grid-column:k 29|}{grid-row:2;grid-column:l 30|}{grid-row:3;grid-column:l 31|}{grid-row:4;grid-column:k -1|}{grid-row:5;grid-column:k -30|}{grid-row:6;grid-column:k -31|}{grid-row:7;grid-column:span l 3/k -1|}}", "0 0 300 70, 38 0 1 10, 40 10 10 10, 50 20 10 10, 39 30 1 10, 10 40 1 10, 0 50 10 10, 36 60 3 10"),
        ("names of rows", "grid-template-rows:«p» 10px «q» 10px;grid-template-columns:repeat(3,10px)|{grid-row:q|}{grid-row:p/span q|}{grid-column:p|}}", "0 0 300 20, 0 10 10 10, 0 0 10 10, 40 0 10 10"),
        ("names of colors, and case", "grid-template-columns:«red» 10px «\\31 a» 10px «Red» 10px «none» 10px|{grid-row:1;grid-column:red|}{grid-row:2;grid-column:Red|}{grid-row:3;grid-column:\\31 a|}{grid-row:4;grid-column:none|}{grid-row:5;grid-column:RED|}}", "0 0 300 50, 0 0 10 10, 20 10 10 10, 10 20 10 10, 30 30 10 10, 50 40 10 10"),
        ("names that are not valid", "grid-template-columns:repeat(3,10px)|{grid-column:2;grid-column:a b|}{grid-column:2;grid-column:span auto|}{grid-column:2;grid-column:a 0|}{grid-column:2;grid-column:2 span a|}}", "0 0 300 40, 10 0 10 10, 10 10 10 10, 10 20 10 10, 10 30 10 10"),
        ("grid", "grid:`a a` 10px `. b`/20px «m» 30px «n»|{grid-area:b|}{grid-column:m|}{grid-area:a|}{grid-area:n|}}", "0 0 300 10, 20 10 30 0, 20 10 30 0, 0 0 50 10, 50 10 250 0"),
        ("grid, auto-flow", "grid-template-areas:`q q q`;grid:auto-flow 5px 7px/10px 20px|{|}{|}{|}{grid-column:q|}}", "0 0 300 5, 0 0 10 5, 10 0 20 5, 30 0 135 5, 165 0 135 5"),
    ];
    let pages: Vec<_> = pages.iter().map(|(name, page, want)| (*name, format!("{{grid-auto-rows:10px;grid-auto-columns:10px;{page}"), *want)).collect();
    check(&pages.iter().map(|(name, page, want)| (*name, &page[..], *want)).collect::<Vec<_>>());
}

#[test]
fn kinds_of_items_and_of_holders() {
    check(&[
        ("grid_nested", "{width:200px;grid-template-columns:200px|{display:grid;grid-template-columns:1fr 1fr|{|}{|}}}", "0 0 200 0, 0 0 200 0, 0 0 100 0, 100 0 100 0"),
        ("grid_inline_children_blockify_into_separate_cells", "{grid-template-columns:100px 100px|<a href=a style='height:9px'></a> <!-- --> <a href=b></a>}", "0 0 300 9, 0 0 100 9, 100 0 100 9"),
        ("grid_image_keeps_its_aspect_ratio", "{grid-template-columns:200px;grid-template-rows:200px|<img src=a><img src=a style='width:100px'>}", "0 0 300 250, 0 0 40 20, 0 200 100 50"),
        ("an image fits its column", "{grid-template-columns:30px|<img src=a style='max-width:100%'>}", "0 0 300 15, 0 0 30 15"),
        ("a float is no float", "{grid-template-columns:100px 100px|{float:right|[20]}{|[20]}}", "0 0 300 10, 0 0 100 10, 100 0 100 10"),
        ("beside a float", "{display:block|{float:left;width:50px;height:50px|}{display:grid|{|[20]}}}", "0 0 300 10, 0 0 50 50, 50 0 250 10, 50 0 250 10"),
        ("its own margins meet others", "{display:block|{height:10px;margin-bottom:20px|}{display:grid;margin-top:15px|{margin-top:9px|}}}", "0 0 300 39, 0 0 300 10, 0 30 300 9, 0 39 300 0"),
        ("in a flex row", "{display:flex|{display:grid;grid-template-columns:auto auto;gap:5px|{|[20]}{|[20]}}}", "0 0 300 10, 0 0 45 10, 0 0 20 10, 25 0 20 10"),
        ("in a flex row, flex: 1", "{display:flex|{flex:1;display:grid;grid-template-columns:1fr 1fr|{|[20]}{|[20]}}}", "0 0 300 10, 0 0 300 10, 0 0 150 10, 150 0 150 10"),
        ("in a flex column, flex: 1", "{display:flex;height:200px;flex-direction:column|{flex:1;display:grid;grid-template-rows:auto 1fr|{|[20]}{|[20]}}}", "0 0 300 200, 0 0 300 200, 0 0 300 10, 0 10 300 190"),
        ("absolute", "{position:relative;padding:5px;grid-template-columns:50px 50px|{position:absolute;width:10px;height:10px|}{|[20]}{position:absolute;right:0;top:0;width:10px;height:10px|}}", "5 5 300 10, 0 0 10 10, 5 5 50 10, 300 0 10 10"),
        ("absolute, held by another", "{padding:5px;grid-template-columns:50px 50px|{|[20]}{position:absolute;width:10px;height:10px|}}", "5 5 300 10, 5 5 50 10, 5 5 10 10"),
        ("fixed", "{position:relative;padding:5px|{position:fixed;width:10px;height:10px|}}", "5 5 300 0, 5 5 10 10"),
        ("fixed, held by a transform", "{transform:translate(0,0);padding:5px|{position:fixed;width:10px;height:10px|}}", "5 5 300 0, 0 0 10 10"),
        ("fixed, held by an item", "{padding:5px|<a style='transform:translate(0,0)'>{position:fixed;width:10px;height:10px|}</a>}", "5 5 300 0, 5 5 300 0, 5 5 10 10"),
        ("in a flex column, min-height", "{display:flex;min-height:200px;flex-direction:column|{flex:1;display:grid|{|[20]}}}", "0 0 300 200, 0 0 300 200, 0 0 300 200"),
        ("absolute after a line, inline-grid", "{display:block|<img src=a>{position:absolute;display:inline-grid;width:10px;height:10px|}}", "0 0 300 20, 0 0 40 20, 40 0 10 10"),
        ("nothing but a gap across", "{float:left;width:auto|{display:grid;gap:10px;padding:0 20px|}}", "0 0 40 0, 20 0 0 0"),
        ("nothing but a gap", "{gap:10px;padding-bottom:20px|}", "0 0 300 0"),
        ("held by an item and not around the grid", "{display:block|<i style='position:relative'>{display:grid;padding:5px|<a style='transform:translate(0,0)'>{position:absolute;top:0;left:0;width:10px;height:10px|}</a>}</i>}", "0 0 300 10, 5 5 290 0, 5 5 290 0, 5 5 10 10"),
        ("no items", "{grid-template-rows:20px 30px;gap:5px|}", "0 0 300 55"),
        ("nothing at all", "{|}", "0 0 300 0"),
    ]);
}

#[test]
fn grid_item_keeps_inter_word_space() {
    let css = "body{margin:0} div{line-height:20px}";
    let tree = lay_out("<div style='display:grid;grid-template-columns:200px'><div>Red apples</div>", css);
    let runs = tree.preorder().into_iter().filter(|b| tree.get(*b).kind == BoxKind::TextRun);
    let ends: Vec<_> = runs.map(|b| tree.get(b).dimensions.content).map(|r| (r.x, r.x + r.width)).collect();
    assert_eq!((ends[0].0, ends[ends.len() - 1].1), (0.0, 100.0));
}

/// What Chrome does for both.
#[test]
fn like_a_flex_container() {
    let tracks = "grid-template-columns:repeat(2,max-content);grid-template-rows:20px";
    for (what, page) in [
        ("text-indent", "<div style='display:KIND;text-indent:20px'><div>a</div>bb"),
        ("a table with a percentage", "<div style='display:KIND'><div><table cellspacing=0 cellpadding=0><td width=10%>a<td>a</table></div>b"),
        ("a button", "<div><button style='display:KIND;height:90px;align-items:flex-start'>a</button>"),
    ] {
        let texts = |kind: &str| {
            let tree = lay_out(&page.replace("KIND", kind), "body{margin:0}div{font-size:10px}");
            let runs = tree.preorder().into_iter().filter(|b| tree.get(*b).kind == BoxKind::TextRun);
            runs.map(|b| tree.get(b).dimensions.content).collect::<Vec<_>>()
        };
        assert_eq!(texts(&format!("grid;{tracks}")), texts("flex"), "{what}");
    }
}

/// In quirks mode the `<body>` is as high as the page.
#[test]
fn the_rows_of_a_quirky_body() {
    let doc = parse("<body><div></div><div></div>");
    let styled = style_tree(&doc, &[parse_stylesheet("body{margin:50px;display:grid}div{height:50%}")]);
    let tree = layout(&doc, &styled, Viewport::from_width(400.0), &ImageSizes::new(), &Tens);
    let boxes: Vec<_> = tree.preorder().into_iter().map(|b| tree.get(b).dimensions.content).collect();
    assert_eq!(boxes[1..].iter().map(|r| (r.y, r.height)).collect::<Vec<_>>(), [(50.0, 200.0), (50.0, 50.0), (150.0, 50.0)]);
}

/// Items that are measured again and again would double the work at each level.
#[test]
fn deep_containers_take_linear_time() {
    let kinds: [&[&str]; 9] = [
        &["display:grid"],
        &["display:grid;grid-template-columns:1fr"],
        &["display:grid;grid-template-columns:min-content auto;grid-auto-rows:1fr"],
        &["display:grid;grid-template-rows:50%;height:50%"],
        &["display:grid;min-height:50%;max-height:90%"],
        &["display:inline-grid;grid-template-columns:minmax(0,1fr)"],
        &["display:grid", "display:flex"],
        &["display:flex;flex-direction:column", "display:grid;flex:1"],
        &["display:grid", "float:left", "display:inline-flex;flex-wrap:wrap", "display:grid;grid-auto-rows:1fr", "display:block"],
    ];
    for kind in kinds {
        for beside in ["", "<div>a</div><div style='grid-row:span 2'>b c</div>"] {
            let mut html = String::new();
            for style in kind.iter().cycle().take(508) {
                html += &format!("<div style='{style}'>{beside}");
            }
            let tree = lay_out(&(html + "x"), "body{margin:0}");
            assert!(tree.page_height() >= 19.0, "{kind:?}");
        }
    }
}

/// Few bytes that ask for many tracks. One more digit of a line, or one more grid, is no more work.
#[test]
fn many_tracks_end() {
    for (grid, item, times) in [
        ("", "grid-row:99999999999", 20_000),
        ("grid-template-rows:1px", "grid-row:-1000000", 20_000),
        ("grid-template-columns:repeat(100000,1fr)", "grid-column:span 100000", 20_000),
        ("grid-template-columns:repeat(9999,1px 1fr auto)", "grid-area:9999/9999", 1000),
    ] {
        let one = format!("<div style='display:grid;{grid}'><div style='{item}'>x</div></div>");
        let tree = lay_out(&one.repeat(times), "");
        assert!(tree.page_height() >= 19.0, "{grid} {item}");
    }
    // Unlike in Chrome, which goes further.
    let cut = lay_out("<div style='display:inline-grid;grid-template-columns:repeat(9999,1px 1px 1px)'><p style='grid-column:-2'>", "body,p{margin:0}");
    let boxes: Vec<_> = cut.preorder().into_iter().map(|b| cut.get(b).dimensions.content).collect();
    assert!(boxes.iter().any(|r| r.x == 9999.0) && boxes.iter().any(|r| r.width == 10_000.0));
    let item = "<div style='grid-area:span 10000/span 10000'></div>";
    lay_out(&format!("<div style='display:grid;grid-template-columns:repeat(10000,1px)'>{}", item.repeat(20_000)), "");
    let item = "<div style='grid-column:a 9999/span a 5000'></div><div style='grid-column:span zz 9999/zz -9999'></div>";
    lay_out(&format!("<div style='display:grid;grid-template-columns:repeat(10000,[a] 1px)'>{}", item.repeat(10_000)), "");
}

#[test]
fn huge_sizes_end() {
    for tracks in ["1e39fr 1fr", "1e39px 1e38fr", "minmax(1e39px,-1px)", "minmax(calc(1px / 0),1e-30fr) 1e30%", "auto min-content"] {
        for item in ["", "width:1e39px;height:1e39px", "margin:-1e39px", "min-width:1e30px;min-height:1e39%"] {
            let html = format!(
                "<div style='display:grid;gap:1e38px;grid-template-columns:{tracks};grid-template-rows:{tracks}'>\
                 <div style='{item}'>x</div><div style='grid-area:span 2/span 2;{item}'>x</div>"
            );
            lay_out(&html, "");
        }
    }
}
