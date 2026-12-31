// Ported from starfish-rs crates/layout/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Grids: the pages of the tests of starfish-rs, by their names, and those of docs/PLAN-M6.md 1.5 to 1.7. All numbers
//! are those of Chrome 159.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{BoxKind, BoxTree, FontQuery, ImageSizes, LineMetrics, NodeId, TextMeasurer, Viewport, layout};
use starfish_style::style_tree;

/// 10 px for each character, in lines of 20. Nothing is above a baseline in a font of size 0.
struct Tens;

impl TextMeasurer for Tens {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        if font.size == 0.0 {
            return LineMetrics { ascent: 0.0, descent: 0.0, line_gap: 0.0, x_height: 0.0 };
        }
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

/// `justify-*` and `align-*` of the items, and their `auto` margins.
#[test]
fn alignment_of_items() {
    check(&[
        ("grid_justify_align_items_center", "{width:100px;grid-template-columns:100px;grid-template-rows:50px;justify-items:center;align-items:center|{width:40px;height:20px|}}", "0 0 100 50, 30 15 40 20"),
        ("grid_align_self_overrides_container", "{width:200px;grid-template-columns:100px 100px;grid-template-rows:50px;align-items:start|{height:20px;align-self:end|}{height:20px|}}", "0 0 200 50, 0 30 100 20, 100 0 100 20"),
        ("grid_justify_self_start_vs_stretch_default", "{width:200px;grid-template-columns:100px 100px;grid-template-rows:50px;|{width:30px;justify-self:start|}{|}}", "0 0 200 50, 0 0 30 50, 100 0 100 50"),
        ("grid_justify_self_end", "{width:100px;grid-template-columns:100px;grid-template-rows:50px|{width:40px;justify-self:end|}}", "0 0 100 50, 60 0 40 50"),
        ("grid_auto_width_non_stretch_both_axes", "{width:200px;grid-template-columns:100px 100px;grid-template-rows:50px;|{padding:5px;justify-self:start;align-self:start|[10]}{|}}", "0 0 200 50, 5 5 10 10, 100 0 100 50"),
        ("place-items", "{grid-template-columns:100px 100px;grid-template-rows:50px;place-items:end center|{|[30]}{place-self:start end|[30]}}", "0 0 300 50, 35 40 30 10, 170 0 30 10"),
        ("left and right", "{grid-template-columns:100px 100px;grid-template-rows:50px;justify-items:right|{|[30]}{justify-self:left|[30]}}", "0 0 300 50, 70 0 30 50, 100 0 30 50"),
        ("no wider than the column", "{grid-template-columns:100px 100px;grid-template-rows:50px;justify-items:start|{|[70]~[70]}{min-width:120px|[10]}}", "0 0 300 50, 0 0 100 50, 100 0 120 50"),
        ("too large, it goes over the start", "{grid-template-columns:100px 100px;grid-template-rows:50px;place-items:center|{width:120px;height:70px|}{width:120px;height:70px;place-self:end|}}", "0 0 300 50, -10 -10 120 70, 80 -20 120 70"),
        ("stretched up to a limit", "{grid-template-columns:100px 100px;grid-template-rows:50px;|{max-width:60px;max-height:20px|[10]}{min-height:60px;margin:5px|}}", "0 0 300 50, 0 0 60 20, 105 5 90 60"),
        ("1/64 px is cut", "{grid-template-columns:100px 100px;grid-template-rows:50px;place-items:center|{width:10.02px;height:10.02px|}{width:110.02px;height:60.02px|}}", "0 0 300 50, 44.98 19.98 10.02 10.02, 95 -5 110.02 60.02"),
        ("auto margins", "{grid-template-columns:100px 100px;grid-template-rows:50px;|{margin:auto|[30]}{margin-left:auto;margin-bottom:auto|[30]}}", "0 0 300 50, 35 20 30 10, 170 0 30 10"),
        ("auto margins at the end", "{grid-template-columns:100px 100px;grid-template-rows:50px;|{margin-right:auto;margin-top:auto|[30]}{margin-inline:auto|[30]}}", "0 0 300 50, 0 40 30 10, 135 0 30 50"),
        ("auto margins go before", "{grid-template-columns:100px 100px;grid-template-rows:50px;place-items:end|{margin-right:auto;margin-bottom:auto|[30]}{align-items:baseline;margin-block:auto|[30]}}", "0 0 300 50, 0 0 30 10, 170 20 30 10"),
        ("auto margins of what is too large", "{grid-template-columns:100px 100px;grid-template-rows:50px;|{margin:auto;width:120px;height:70px|}{margin-left:auto;margin-top:auto;width:120px;height:70px|}}", "0 0 300 50, 0 0 120 70, 100 0 120 70"),
        ("auto margins and a baseline", "{grid-template-columns:100px 100px;grid-template-rows:50px;align-items:baseline|{margin-top:auto|[30]}{padding-top:9px|[30]}}", "0 0 300 50, 0 40 100 10, 100 9 100 10"),
        ("an image", "{grid-template-columns:100px 100px;grid-template-rows:50px;place-items:center|<img src=a><img src=a style='margin:auto 0 0 auto'>}", "0 0 300 50, 30 15 40 20, 160 30 40 20"),
        ("an image goes to the start", "{grid-template-columns:100px 100px;grid-template-rows:50px;|<img src=a><img src=a style='align-self:end;justify-self:end'>}", "0 0 300 50, 0 0 40 20, 160 30 40 20"),
        ("grid_fit_content_caps_column", "{grid-template-columns:fit-content(40px) 1fr|{|[20]~[20]~[20]~[20]}{|}}", "0 0 300 20, 0 0 40 20, 40 0 260 20"),
        ("fit-content()", "{grid-template-columns:fit-content(40px) fit-content(40px) fit-content(40px) fit-content(10%)|{|[20]}{|[50]~[20]}{|[30]~[30]}{|[25]~[25]}}", "0 0 300 20, 0 0 20 20, 20 0 50 20, 70 0 40 20, 110 0 30 20"),
        ("fit-content() does not stretch", "{grid-template-columns:fit-content(40px) auto|{|[20]}{|[20]}}", "0 0 300 10, 0 0 20 10, 20 0 280 10"),
        ("fit-content() and a span", "{grid-template-columns:fit-content(40px) fit-content(200px)|{grid-column:span 2|[50]~[50]~[50]}{|}{|}}", "0 0 300 10, 0 0 150 10, 0 10 40 0, 40 10 110 0"),
        ("fit-content() next to each other", "{grid-template-columns:repeat(3,fit-content(40px)) auto|{grid-column:span 3|[50]~[50]~[50]~[50]}{|}}", "0 0 300 20, 0 0 120 20, 120 0 180 20"),
        ("fit-content() that is full", "{justify-content:start;grid-template-columns:fit-content(0) minmax(auto,max-content)|{grid-column:2|[20]}{grid-column:span 2|[50]~[50]~[50]}}", "0 0 300 20, 30 0 120 10, 0 10 150 10"),
        ("fit-content() that leaves some for the others", "{justify-content:start;grid-template-columns:auto fit-content(46px)|{grid-column:span 2|[59]~[36]}{min-width:33px|}}", "0 0 300 10, 0 0 95 10, 0 10 49 0"),
        ("fit-content() that leaves some, a fixed limit", "{justify-content:start;grid-template-columns:minmax(0,40px) auto fit-content(46px)|{grid-column:span 3|[59]~[36]}{grid-column:2;min-width:33px|}}", "0 0 300 10, 0 0 99 10, 40 10 33 0"),
        ("fit-content() that is nearly full", "{justify-content:start;grid-template-columns:minmax(auto,max-content) fit-content(30px)|{|[20]}{|[10]}{grid-column:span 2|[30]~[30]~[30]~[30]}}", "0 0 300 20, 0 0 90 10, 90 0 30 10, 0 10 120 10"),
        ("a row of fit-content() in no height", "{grid-template-rows:fit-content(10%)|{overflow:hidden|[200]~[200]~[200]}{|[20]}}", "0 0 300 40, 0 0 300 4, 0 4 300 36"),
        ("rows of fit-content()", "{height:200px;grid-template-rows:fit-content(15px) fit-content(10%)|{|[200]~[200]~[200]}{|[20]}}", "0 0 300 200, 0 0 300 30, 0 30 300 10"),
        ("fit-content() in a float", "{width:auto;float:left;grid-template-columns:fit-content(40px) fit-content(90px)|{|[30]~[30]}{|[30]~[30]}}", "0 0 100 20, 0 0 40 20, 40 0 60 20"),
    ]);
}

/// `justify-content` and `align-content`.
#[test]
fn alignment_of_tracks() {
    check(&[
        ("grid_justify_content_space_between", "{grid-template-columns:50px 50px 50px;justify-content:space-between|{|}{|}{|}}", "0 0 300 0, 0 0 50 0, 125 0 50 0, 250 0 50 0"),
        ("grid_justify_content_center", "{grid-template-columns:50px 50px 50px;justify-content:center|{|}{|}{|}}", "0 0 300 0, 75 0 50 0, 125 0 50 0, 175 0 50 0"),
        ("grid_justify_content_end", "{grid-template-columns:50px 50px 50px;justify-content:end|{|}{|}{|}}", "0 0 300 0, 150 0 50 0, 200 0 50 0, 250 0 50 0"),
        ("grid_justify_content_fr_no_distribution", "{grid-template-columns:1fr 1fr;justify-content:space-between|{|}{|}}", "0 0 300 0, 0 0 150 0, 150 0 150 0"),
        ("grid_align_content_center_definite_height", "{width:100px;height:200px;grid-template-columns:100px;grid-template-rows:50px 50px;align-content:center|{|}{|}}", "0 0 100 200, 0 50 100 50, 0 100 100 50"),
        ("what is between goes to what is over it", "{grid-template-columns:50px 50px 50px;gap:6px;justify-content:space-around|{grid-column:span 2|}{|}{|}{|}}", "0 0 300 6, 23 0 152 0, 227 0 50 0, 23 6 50 0, 125 6 50 0"),
        ("space-evenly", "{height:100px;grid-template-columns:50px 50px 50px;grid-auto-rows:10px;place-content:space-evenly|{|}{|}{|}{|}}", "0 0 300 100, 37.5 26.66 50 10, 125 26.66 50 10, 212.5 26.66 50 10, 37.5 63.31 50 10"),
        ("too large", "{width:100px;height:10px;grid-template-columns:50px 50px 50px;grid-template-rows:30px;place-content:center|{|}{|}}", "0 0 100 10, -25 -10 50 30, 25 -10 50 30"),
        ("too large, at the end", "{width:100px;height:10px;grid-template-columns:50px 50px 50px;grid-template-rows:30px;place-content:end|{|}{|}}", "0 0 100 10, -50 -20 50 30, 0 -20 50 30"),
        ("too large, with what is between", "{width:100px;height:10px;grid-template-columns:50px 50px 50px;grid-template-rows:30px;place-content:space-between|{|}{|}}", "0 0 100 10, 0 0 50 30, 50 0 50 30"),
        ("one track", "{height:100px;grid-template:20px/50px;align-content:space-around;justify-content:space-between|{|}}", "0 0 300 100, 0 40 50 20"),
        ("only normal and stretch make tracks larger", "{height:100px;grid-template-columns:auto auto;place-content:start|{|[30]}{|[30]}}", "0 0 300 100, 0 0 30 10, 30 0 30 10"),
        ("stretch", "{height:100px;grid-template-columns:auto auto;place-content:stretch|{|[30]}{|[30]}}", "0 0 300 100, 0 0 150 100, 150 0 150 100"),
        ("in min-height", "{min-height:100px;align-content:end;grid-auto-rows:10px|{|}{|}}", "0 0 300 100, 0 80 300 10, 0 90 300 10"),
        ("in max-height", "{max-height:15px;align-content:end;grid-auto-rows:10px|{|}{|}}", "0 0 300 15, 0 -5 300 10, 0 5 300 10"),
        ("no tracks", "{height:100px;place-content:center|}", "0 0 300 100"),
    ]);
}

/// Items on one line, and the line of the grid itself.
#[test]
fn baselines() {
    check(&[
        ("a row makes room", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{padding-top:20px|<b style='width:10px;height:20px;vertical-align:baseline'></b>}{|[10]}}", "0 0 300 50, 0 10 100 30, 100 20 100 20, 200 40 100 10"),
        ("in the first of its rows", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{grid-row:span 2|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{|<b style='width:10px;height:20px;vertical-align:baseline'></b>}{|<b style='width:10px;height:20px;vertical-align:baseline'></b>}{|<b style='width:10px;height:5px;vertical-align:baseline'></b>}{|<b style='width:10px;height:9px;vertical-align:baseline'></b>}}", "0 0 300 39, 0 0 100 30, 100 10 100 20, 200 10 100 20, 100 34 100 5, 200 30 100 9"),
        ("of the grid: the next item if the first has none", "{align-items:baseline;grid-template-columns:100px 100px|{display:grid;grid-template:1fr 1fr/auto auto|{|}{max-height:50%;align-self:baseline|}{|[9]}}{|}}", "0 0 300 20, 0 0 100 20, 0 0 54.5 10, 54.5 0 45.5 0, 0 10 54.5 10, 100 10 100 0"),
        ("over flexible rows without room for it", "{align-items:baseline;height:67.5px;grid-template-rows:1fr .5fr 6.75px auto|{height:45px|}{grid-row:1/span 2|}{grid-row:2|}{grid-row:4|}}", "0 0 300 67.5, 150 0 150 45, 0 45 150 0, 150 45 150 0, 0 59.63 150 0"),
        ("only some", "{grid-template-columns:100px 100px 100px;grid-template-rows:50px|{align-self:baseline|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{align-self:baseline|<b style='width:10px;height:20px;vertical-align:baseline'></b>}{|<b style='width:10px;height:5px;vertical-align:baseline'></b>}}", "0 0 300 50, 0 0 100 30, 100 10 100 20, 200 0 100 50"),
        ("one without a line, and an image", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{height:30px;margin:5px 0|}{|<b style='width:10px;height:20px;vertical-align:baseline'></b>}<img src=a>}", "0 0 300 40, 0 5 100 30, 100 15 100 20, 200 15 40 20"),
        ("across it is the start", "{grid-template-columns:100px;justify-items:baseline|{|[10]}}", "0 0 300 10, 0 0 10 10"),
        ("what is cut, a part of no height", "{align-items:baseline;grid-template-columns:100px 100px 100px;height:50px;grid-template-rows:0|{height:50%;overflow:hidden|<b style='width:10px;height:11px;vertical-align:baseline'></b>}{|<b style='width:10px;height:5px;vertical-align:baseline'></b>}}", "0 0 300 50, 0 5 100 0, 100 0 100 5"),
        ("both ways, it is only down", "{align-items:baseline;grid-template-columns:100px 100px 100px;justify-items:baseline|{|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{|<b style='width:10px;height:20px;vertical-align:baseline'></b>}}", "0 0 300 30, 0 0 10 30, 100 10 10 20"),
        ("one with an auto margin is not one of them", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{margin-top:auto|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{|<b style='width:10px;height:20px;vertical-align:baseline'></b>}}", "0 0 300 30, 0 0 100 30, 100 0 100 20"),
        ("what is cut, a part of rows that are not known", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{height:50%;overflow:hidden|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{|<b style='width:10px;height:12px;vertical-align:baseline'></b>}{grid-row:2|}}", "0 0 300 30, 0 0 100 15, 100 3 100 12, 0 30 100 0"),
        ("it goes down more than the row can be high", "{align-items:baseline;grid-template-columns:100px 100px 100px;grid-template-rows:minmax(auto,20px)|{|<b style='width:10px;height:5px;vertical-align:baseline'></b>}{|<b style='width:10px;height:40px;vertical-align:baseline'></b>}{grid-row:2|}}", "0 0 300 35, 0 35 100 5, 100 0 100 40, 0 35 100 0"),
        ("what is cut has it inside", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{height:15px;overflow:hidden|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{|<b style='width:10px;height:5px;vertical-align:baseline'></b>}{height:15px;overflow:hidden|<div style='margin-top:-20px'><b style='width:10px;height:5px;vertical-align:baseline'></b></div>}}", "0 0 300 30, 0 0 100 15, 100 10 100 5, 200 15 100 15, 200 -5 100 5"),
        ("the least height goes without it", "{align-items:baseline;grid-template-columns:100px 100px 100px;grid-template-rows:minmax(auto,20px)|{min-height:38px|<b style='width:10px;height:15px;vertical-align:baseline'></b>}{|<b style='width:10px;height:25px;vertical-align:baseline'></b>}{grid-row:2|}}", "0 0 300 38, 0 10 100 38, 100 0 100 25, 0 38 100 0"),
        ("and a height with it", "{align-items:baseline;grid-template-columns:100px 100px 100px;grid-template-rows:minmax(auto,20px)|{height:38px|<b style='width:10px;height:15px;vertical-align:baseline'></b>}{|<b style='width:10px;height:25px;vertical-align:baseline'></b>}{grid-row:2|}}", "0 0 300 48, 0 10 100 38, 100 0 100 25, 0 48 100 0"),
        ("a part of rows that are not known", "{align-items:baseline;grid-template-columns:100px 100px 100px;|{padding-top:9px;height:50%|}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 10, 0 9 100 5, 100 0 100 10"),
        ("a part of rows that are known", "{align-items:baseline;grid-template-columns:100px 100px 100px;grid-template-rows:50px|{padding-top:9px;height:50%|}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 50, 0 9 100 25, 100 24 100 10"),
        ("a part of rows that are a part", "{align-items:baseline;grid-template-columns:100px 100px 100px;height:90px;grid-template-rows:50%|{padding-top:9px;height:50%|}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 90, 0 9 100 22.5, 100 21.5 100 10"),
        ("a part of rows that are a part of nothing", "{align-items:baseline;grid-template-columns:100px 100px 100px;grid-template-rows:50%|{padding-top:9px;height:50%|}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 10, 0 9 100 2.5, 100 1.5 100 10"),
        ("a part of rows that are a part of nothing, with more below", "{align-items:baseline;grid-template-columns:100px 100px 100px;grid-template-rows:50%|{padding-top:30px;height:50%|}{padding-bottom:20px|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 30, 0 30 100 7.5, 100 27.5 100 10"),
        ("of the grid: the first item", "{display:flex;align-items:baseline|{display:grid;grid-template-columns:20px 20px|{|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{padding-top:20px|<b style='width:10px;height:30px;vertical-align:baseline'></b>}}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 50, 0 0 40 50, 0 0 20 50, 20 20 20 30, 40 20 10 10"),
        ("of the grid: those that share one", "{display:flex;align-items:baseline|{display:grid;grid-template-columns:20px 20px|{|<b style='width:10px;height:30px;vertical-align:baseline'></b>}{align-self:baseline;padding-top:20px|<b style='width:10px;height:30px;vertical-align:baseline'></b>}}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 50, 0 0 40 50, 0 0 20 50, 20 20 20 30, 40 40 10 10"),
        ("of the grid: the first row", "{display:flex;align-items:baseline|{display:grid;grid-template-columns:20px 20px;grid-template-rows:5px 20px|{grid-row:2|<b style='width:10px;height:9px;vertical-align:baseline'></b>}{grid-row:2;grid-column:1|<b style='width:10px;height:7px;vertical-align:baseline'></b>}}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 25, 0 0 40 25, 20 5 20 20, 0 5 20 20, 40 2 10 10"),
        ("of the grid: at the end of its area", "{display:flex;align-items:baseline|{display:grid;grid-template-rows:50px;align-items:end|{|<b style='width:10px;height:9px;vertical-align:baseline'></b>}}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 50, 0 0 10 50, 0 41 10 9, 10 40 10 10"),
        ("of the grid: a line in the middle of its item", "{display:block|{display:inline-grid;grid-template-rows:50px|{display:flex;align-items:center|{|<img src=a>}}}<img src=a style='height:9px'>}", "0 0 300 50, 0 0 40 50, 0 0 40 50, 0 15 40 20, 0 15 40 20, 40 26 18 9"),
        ("of the grid: no line", "{display:flex;align-items:baseline|{display:grid;grid-template-rows:50px;padding:3px|{margin:4px|}}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 56, 3 3 8 50, 7 7 0 42, 14 39 10 10"),
        ("of the grid: no items", "{display:flex;align-items:baseline|{display:grid;grid-template-rows:50px;padding:3px|}{|<b style='width:10px;height:10px;vertical-align:baseline'></b>}}", "0 0 300 56, 3 3 0 50, 6 46 10 10"),
    ]);
}

/// `auto-fill` and `auto-fit`.
#[test]
fn tracks_that_fill() {
    check(&[
        ("grid_auto_fill_count", "{width:350px;grid-template-columns:repeat(auto-fill,100px)|{|}{|}{|}}", "0 0 350 0, 0 0 100 0, 100 0 100 0, 200 0 100 0"),
        ("grid_auto_fill_exact", "{grid-template-columns:repeat(auto-fill,100px);grid-auto-rows:10px|{|}{|}{|}{|}}", "0 0 300 20, 0 0 100 10, 100 0 100 10, 200 0 100 10, 0 10 100 10"),
        ("grid_auto_fit_collapse", "{width:350px;grid-template-columns:repeat(auto-fit,100px)|{|}}", "0 0 350 0, 0 0 100 0"),
        ("with gaps", "{grid-template-columns:repeat(auto-fill,90px);gap:16px|{|}{grid-column:-1|}}", "0 0 300 0, 0 0 90 0, 212 0 88 0"),
        ("with gaps, 1 px more", "{grid-template-columns:repeat(auto-fill,90px);gap:15px|{|}{grid-column:-1|}}", "0 0 300 0, 0 0 90 0, 315 0 0 0"),
        ("as large as the minimum", "{grid-template-columns:repeat(auto-fill,minmax(80px,1fr))|{|}{|}{|}}", "0 0 300 0, 0 0 100 0, 100 0 100 0, 200 0 100 0"),
        ("as large as the maximum", "{grid-template-columns:repeat(auto-fill,minmax(auto,80px))|{|[10]}{|}{|}}", "0 0 300 10, 0 0 80 10, 80 0 80 10, 160 0 80 10"),
        ("the larger of the two", "{grid-template-columns:repeat(auto-fill,minmax(80px,20px))|{|}{grid-column:-1|}}", "0 0 300 0, 0 0 80 0, 240 0 60 0"),
        ("the larger of the two, the maximum", "{grid-template-columns:repeat(auto-fill,minmax(20px,80px))|{|}{grid-column:-1|}}", "0 0 300 0, 0 0 80 0, 240 0 60 0"),
        ("one of 0 px beside them", "{grid-template-columns:0 0 0 repeat(auto-fill,100px)|{|}{grid-column:-1|}}", "0 0 300 0, 0 0 0 0, 300 0 0 0"),
        ("beside others", "{grid-template-columns:50px repeat(auto-fill,40px 30px) minmax(20px,1fr) 5px|{|}{grid-column:-2|}{grid-column:-3|}}", "0 0 300 0, 0 0 50 0, 295 0 5 0, 260 0 35 0"),
        ("at least once", "{width:50px;grid-template-columns:repeat(auto-fill,100px)|{|}{|}}", "0 0 50 0, 0 0 100 0, 0 0 100 0"),
        ("of 0 px", "{width:20px;grid-template-columns:repeat(auto-fill,0);grid-auto-columns:7px|{grid-column:21|}{grid-column:20|}}", "0 0 20 0, 0 0 7 0, 0 0 0 0"),
        ("of a percentage", "{grid-template-columns:repeat(auto-fill,33.3%)|{|}{grid-column:-1|}}", "0 0 300 0, 0 0 99.89 0, 299.67 0 0.33 0"),
        ("rows in a height", "{height:100px;grid-template-rows:repeat(auto-fill,30px)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 100, 0 90 300 10, 0 60 300 30"),
        ("more rows in a least height in percent, end", "{align-items:end|{min-height:110%;display:grid;grid-template-rows:repeat(auto-fill,20px 10px)|{|[9]}{|[9]}{|[9]}}{|[9]~[200]~[200]~[200]~[200]~[200]~[200]}}", "0 0 300 100, 0 -20 300 60, 0 -20 300 20, 0 0 300 10, 0 10 300 20, 0 40 300 60"),
        ("more rows in a least height in percent, center", "{align-items:center|{min-height:110%;display:grid;grid-template-rows:repeat(auto-fill,20px 10px)|{|[9]}{|[9]}{|[9]}}{|[9]~[200]~[200]~[200]~[200]~[200]~[200]}}", "0 0 300 100, 0 -10 300 60, 0 -10 300 20, 0 10 300 10, 0 20 300 20, 0 40 300 60"),
        ("more rows in a least height in percent, the baseline", "{display:block|{display:inline-grid;grid-template-rows:33px;align-items:end|{min-height:110%;display:grid;grid-template-rows:repeat(auto-fill,20px 10px)|<img src=a>}}<img src=a style='height:9px'>}", "0 0 300 49, 0 16 40 33, 0 -11 40 60, 0 -11 40 20, 40 0 18 9"),
        ("rows in no height", "{grid-template-rows:repeat(auto-fill,30px)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 40, 0 30 300 10, 0 0 300 30"),
        ("rows until min-height is full", "{min-height:100px;grid-template-rows:repeat(auto-fill,30px)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 130, 0 120 300 10, 0 90 300 30"),
        ("rows in max-height", "{max-height:100px;grid-template-rows:repeat(auto-fill,30px)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 100, 0 90 300 10, 0 60 300 30"),
        ("rows in both", "{min-height:50px;max-height:100px;grid-template-rows:repeat(auto-fill,30px)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 100, 0 90 300 10, 0 60 300 30"),
        ("rows in a maximum that is less than the minimum", "{min-height:50px;max-height:20px;grid-template-rows:repeat(auto-fill,10px)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 50, 0 50 300 10, 0 40 300 10"),
        ("a percentage is of min-height", "{min-height:70px;max-height:134px;gap:10%;grid-template-rows:repeat(auto-fill,33.3%)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 70, 0 151.48 300 10, 0 121.19 300 23.3"),
        ("and not of max-height", "{max-height:20px;grid-template-rows:repeat(auto-fill,33.3%)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 10, 0 66.56 300 10, 0 63.23 300 3.33"),
        ("nearly full", "{min-height:134px;grid-template-rows:repeat(auto-fill,33.3%)|{grid-row:-1|[9]}{grid-row:-2|}}", "0 0 300 134, 0 133.83 300 10, 0 89.22 300 44.61"),
        ("in a float", "{width:auto;max-width:200px;float:left;grid-template-columns:repeat(auto-fill,40px);gap:5px|{|}}", "0 0 175 0, 0 0 40 0"),
        ("empty ones have no gap", "{grid-template-columns:repeat(auto-fit,50px);gap:10px;justify-content:space-between|{grid-column:2|}{grid-column:4|}}", "0 0 300 0, 0 0 50 0, 250 0 50 0"),
        ("and those of auto-fill have", "{grid-template-columns:repeat(auto-fill,50px);gap:10px;justify-content:center|{grid-column:2|}{grid-column:4|}}", "0 0 300 0, 65 0 50 0, 185 0 50 0"),
        ("one item with all of it", "{grid-template-columns:repeat(auto-fit,minmax(80px,1fr));gap:10px|{|}}", "0 0 300 0, 0 0 300 0"),
        ("those beside an auto-fit stay", "{grid-template-columns:20px repeat(auto-fit,50px) 20px;gap:10px|{grid-column:-1|}}", "0 0 300 0, 60 0 240 0"),
        ("an item over some of them", "{grid-template-columns:repeat(auto-fit,50px);gap:10px|{grid-column:2/span 2|}{grid-column:5|}}", "0 0 300 0, 0 0 110 0, 120 0 50 0"),
        ("all empty", "{height:100px;grid-template-rows:repeat(auto-fit,20px);gap:10px;align-content:end|{position:absolute|}}", "0 0 300 100, 0 0 0 0"),
        ("all empty, in no height", "{grid-template-rows:repeat(auto-fit,20px);gap:10px|{position:absolute|}}", "0 0 300 0, 0 0 0 0"),
        ("their names", "{grid-template-columns:«a» 20px «b» repeat(auto-fill,«c» 30px «d» 40px «e») «b f» 20px «a»|{grid-area:1/c|}{grid-area:2/c 3|}{grid-area:3/e 4|}{grid-area:4/b 2|}{grid-area:5/a 2|}{grid-area:6/d -1|}{grid-area:7/c 5|}{grid-area:8/e -4|}}", "0 0 300 0, 32.5 0 30 0, 172.5 0 30 0, 275 0 12.5 0, 242.5 0 20 0, 262.5 0 12.5 0, 202.5 0 40 0, 287.5 0 12.5 0, 0 0 12.5 0"),
        ("one name at both of their ends", "{grid-template-columns:repeat(auto-fill,«a» 60px «a»)|{grid-area:1/a 2|}{grid-area:2/a 5|}{grid-area:3/a -1|}{grid-area:4/2/span a 3|}{grid-area:5/span a 2/5|}}", "0 0 300 0, 60 0 60 0, 240 0 60 0, 300 0 0 0, 60 0 60 0, 0 0 60 0"),
        ("their names and areas", "{grid-template-columns:repeat(auto-fill,«x-start» 60px);grid-template-areas:`. x x`|{grid-area:1/x|}{grid-area:2/x-start 3|}{grid-area:3/x-end|}}", "0 0 300 0, 0 0 180 0, 120 0 60 0, 180 0 60 0"),
    ]);
}

/// `grid-auto-flow: column`.
#[test]
fn items_that_go_down_first() {
    check(&[
        ("down, then across", "{grid-auto-flow:column;grid-template-rows:10px 10px;grid-auto-columns:20px|{|}{|}{|}}", "0 0 300 20, 0 0 20 10, 0 10 20 10, 20 0 20 10"),
        ("in as many columns as there have to be", "{grid-auto-flow:column|{|[10]}{|[10]}{|[10]}}", "0 0 300 10, 0 0 100 10, 100 0 100 10, 200 0 100 10"),
        ("one with a column goes first", "{grid-auto-flow:column;grid-template:10px 10px/20px 20px;grid-auto-columns:30px|{grid-row:span 2|}{grid-column:1|}{grid-row:2|}{|}}", "0 0 300 20, 20 0 20 20, 0 0 20 10, 40 10 30 10, 70 0 30 10"),
        ("one row before the others", "{grid-auto-flow:column;grid-template:10px 10px/20px 20px|{grid-row:-4|}{|}{|}{|}}", "0 0 300 20, 0 0 20 0, 0 0 20 10, 0 10 20 10, 20 0 20 0"),
        ("grid: .. / auto-flow ..", "{grid:10px 20px/auto-flow 30px 40px|{|}{|}{|}{|}{|}}", "0 0 300 30, 0 0 30 10, 0 10 30 20, 30 0 40 10, 30 10 40 20, 70 0 30 10"),
        ("rows that fill", "{height:100px;grid-auto-flow:column;grid-template-rows:repeat(auto-fill,40px);justify-content:start|{|[9]}{|}{|[8]}}", "0 0 300 100, 0 0 9 40, 0 40 9 40, 9 0 8 40"),
    ]);
}

/// Each as if it were alone, in the padding if the grid holds it.
#[test]
fn alignment_of_absolute_children() {
    check(&[
        ("abs_children_of_flex_and_grid_sit_where_a_sole_item_would", "{border:1px solid;padding:2px;width:100px;height:100px;align-items:end|{position:absolute;width:20px;height:10px;justify-self:center|}}", "3 3 100 100, 43 93 20 10"),
        ("held by the grid", "{position:relative;padding:5px;width:100px;height:100px;place-items:center end|{position:absolute;width:20px;height:10px|}{position:absolute;width:20px;height:10px;place-self:end start|}}", "5 5 100 100, 90 50 20 10, 0 100 20 10"),
        ("the area is cut to 1/64 px", "{width:100.02px;height:50.02px;place-items:center|{position:absolute;width:10.02px;height:10.02px|}{position:absolute;width:200.05px;height:200.05px|}}", "0 0 100.02 50.02, 44.98 19.98 10.02 10.02, -50.02 -75.02 200.05 200.05"),
        ("nearer than its size", "{position:relative;width:100px;height:10001.234375px;align-items:center|{position:absolute;width:20px;height:0.140625px|}}", "0 0 100 10001.23, 0 5000.53 20 0.14"),
        ("below its containing block", "{position:relative;height:10px;align-content:start|{display:grid;width:100px;height:10001.234375px;align-items:center|{position:absolute;width:20px;height:0.140625px|}}}", "0 0 300 10, 0 0 100 10001.23, 0 5000.55 20 0.14"),
        ("a flex container, nearer than its size", "{display:flex;position:relative;width:100px;height:10001.234375px;align-items:center|{position:absolute;width:20px;height:0.140625px|}}", "0 0 100 10001.23, 0 5000.53 20 0.14"),
        ("a flex container, below its containing block", "{position:relative;height:10px;align-content:start|{display:flex;width:100px;height:10001.234375px;align-items:center|{position:absolute;width:20px;height:0.140625px|}}}", "0 0 300 10, 0 0 100 10001.23, 0 5000.55 20 0.14"),
        ("a flex container, across", "{display:flex;position:relative;width:10001.234375px;height:9px;justify-content:center|{position:absolute;width:0.140625px;height:3px|}}", "0 0 10001.23 9, 5000.53 0 0.14 3"),
        ("an inset goes before", "{position:relative;width:100px;height:100px;place-items:end|{position:absolute;left:3px;width:20px;height:10px|}}", "0 0 100 100, 3 90 20 10"),
    ]);
}

fn boxes(page: &str) -> Vec<[f32; 4]> {
    let tree = lay_out(&expand(page), CSS);
    let rects = tree.preorder().into_iter().map(|id| tree.get(id).dimensions.content);
    rects.map(|r| [r.x, r.y, r.width, r.height]).collect()
}

/// The names of the tracks of an `auto-fill` are where they are with its number written down.
#[test]
fn names_of_repeated_tracks() {
    for of in ["«a b» 10px «c» 10px «a»", "«b» 10px 10px", "10px «c» 10px «b c»", "«a» 5px «a» 5px «a» 10px", "20px"] {
        for around in ["10px REPEAT 10px 10px", "«a» 10px «b» REPEAT «a» 10px «c» 10px «a d»"] {
            for times in 1..5 {
                let mut items = String::new();
                for name in ["a", "b", "c", "d"] {
                    items += &format!("{{grid-area:{name}|}}");
                    for n in [-9, -3, -2, -1, 1, 2, 3, 4, 9i32] {
                        let (m, name) = (n.abs(), format!("{name} {n}"));
                        items += &format!("{{grid-column:{name}|}}{{grid-column:span {m} {}/{name}|}}{{grid-column:3/span {m} {}|}}", &name[..1], &name[..1]);
                    }
                }
                let page = |n: &str| {
                    let list = around.replace("REPEAT", &format!("repeat({n},{of})"));
                    let size = 30 + 20 * times;
                    boxes(&format!("{{width:{size}px;grid-auto-columns:7px;grid-auto-rows:3px;grid-template-areas:`. a`;grid-template-columns:{list}|{items}}}"))
                };
                assert_eq!(page("auto-fill"), page(&times.to_string()), "{times} times {of} in {around}");
            }
        }
    }
}

/// `grid-auto-flow: column` is the page turned over.
#[test]
fn down_first_is_across_first_turned_over() {
    let items = [
        "|", "A:2|", "B:3|", "A:span 2|", "B:span 2|", "|", "A:-2;B:span 2|", "A:2/4;B:2|", "|", "B:1|", "A:span 3|", "|", "A:-6|", "|", "B:5;A:span 2|", "|",
    ];
    let page = |[a, b]: [&str; 2], flow: &str| {
        let items: String = items.iter().map(|i| format!("{{{}}}", i.replace("A:", &format!("{a}:")).replace("B:", &format!("{b}:")))).collect();
        let tracks = "grid-template-columns:repeat(4,10px);grid-template-rows:repeat(4,10px);grid-auto-rows:10px;grid-auto-columns:10px";
        boxes(&format!("{{width:200px;height:200px;{tracks};{flow}|{items}}}")).split_off(3)
    };
    let turned = page(["grid-row", "grid-column"], "grid-auto-flow:column").iter().map(|r| [r[1], r[0], r[3], r[2]]).collect::<Vec<_>>();
    assert_eq!(turned, page(["grid-column", "grid-row"], ""));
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

/// Where the two cells begin: a table is as wide as its columns have to be, and as high as its rows.
#[test]
fn tables_that_do_not_stretch() {
    for (grid, table, cell, want) in [
        ("justify-items:start", "", "", [(0.0, 0.0), (40.0, 0.0)]),
        ("justify-items:start", "", "20%", [(0.0, 0.0), (40.0, 0.0)]),
        ("", "", "20%", [(0.0, 0.0), (60.0, 0.0)]),
        ("justify-items:end;grid-template-columns:150px", "", "20%", [(0.0, 0.0), (40.0, 0.0)]),
        ("justify-items:end;grid-template-columns:30px", "width:20px", "", [(-50.0, 0.0), (-10.0, 0.0)]),
        ("justify-items:center;grid-template-columns:30px", "max-width:20px", "", [(-25.0, 0.0), (15.0, 0.0)]),
        ("grid-template-columns:30px", "width:20px;margin-left:auto", "", [(0.0, 0.0), (40.0, 0.0)]),
        ("align-items:end;grid-template-rows:30px", "height:5px", "", [(0.0, 20.0), (150.0, 20.0)]),
        ("align-items:center;grid-template-rows:30px", "height:4px", "", [(0.0, 10.0), (150.0, 10.0)]),
    ] {
        let image = "<img src=a style='width:40px;height:10px'>";
        let page = format!("{{{grid}|<table cellspacing=0 cellpadding=0 style='{table}'><td width={cell}>{image}<td>{image}</table>}}");
        let tree = lay_out(&expand(&page), CSS);
        let images = tree.preorder().into_iter().filter(|b| tree.get(*b).kind == BoxKind::Image);
        assert_eq!(images.map(|b| tree.get(b).dimensions.content).map(|r| (r.x, r.y)).collect::<Vec<_>>(), want, "{page}");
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
    let kinds: [&[&str]; 15] = [
        &["display:grid"],
        &["display:grid;grid-template-columns:1fr"],
        &["display:grid;grid-template-columns:min-content auto;grid-auto-rows:1fr"],
        &["display:grid;grid-template-rows:50%;height:50%"],
        &["display:grid;min-height:50%;max-height:90%"],
        &["display:inline-grid;grid-template-columns:minmax(0,1fr)"],
        &["display:grid", "display:flex"],
        &["display:flex;flex-direction:column", "display:grid;flex:1"],
        &["display:grid;place-items:center"],
        &["display:grid;place-items:end;place-content:space-evenly;grid-template:50%/auto auto"],
        &["display:grid;align-items:baseline;grid-template-columns:fit-content(50%) auto;height:50%"],
        &["display:grid;align-items:baseline", "display:flex;align-items:baseline"],
        &["display:grid;margin:auto;grid-template-columns:repeat(auto-fit,1px)"],
        &["display:grid;grid-auto-flow:column;grid-template-rows:repeat(auto-fill,1px);min-height:9px;justify-self:end"],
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
    // As many as there can be, in a size without an end.
    for of in ["auto-fill", "auto-fit"] {
        let grid = format!("display:grid;align-content:space-evenly;gap:1px;grid-template-rows:repeat({of},[a] 0 0 0 [b a]);height:1e39px");
        let tree = lay_out(&format!("<div style='{grid}'>{}", "<p style='grid-area:a 9999/1/span b 7'></p>".repeat(10_000)), "");
        assert!(tree.preorder().len() > 10_000);
        lay_out(&format!("<div style='{grid}'></div>").repeat(20_000), "");
    }
    // Few tracks, but each item is over all of them.
    let css = format!("body,p{{margin:0}}div{{display:grid;grid-auto-flow:column;grid-template-rows:{}}}p{{grid-area:1/1/-1}}i{{grid-column:9000}}", "0 ".repeat(8000));
    let last = "<div style='width:100px;grid-template-columns:repeat(9000,1px)'><i></i>";
    let tree = lay_out(&(format!("<div>{}</div>", "<p></p>".repeat(100)).repeat(100) + last), &css);
    assert_eq!(tree.preorder().into_iter().map(|b| tree.get(b).dimensions.content.x).fold(0.0, f32::max), 19.0);
    // The list is gone through for each grid, until that is too much.
    let css = format!("body,p{{margin:0}}p{{display:grid;width:4100px;grid-template-columns:{} repeat(auto-fill,1px)}}i{{grid-column:-1}}", "1px ".repeat(4000));
    let few = "<p style='width:15px;grid-template-columns:repeat(auto-fill,1px)'><i></i>";
    let tree = lay_out(&("<p><i></i></p>".repeat(6000) + few), &css);
    let ends: Vec<_> = tree.preorder().into_iter().map(|b| tree.get(b).dimensions.content.x).filter(|x| *x > 0.0).collect();
    assert_eq!((ends[0], ends[5999], ends[6000]), (4100.0, 20.0, 15.0));
}

/// Each grid has a template of many parts, alike or not. After too much work, which those of `<b>` are, it is cut.
#[test]
fn many_parts_end() {
    let html = "<p><i></i></p>".to_string() + &"<b></b>".repeat(1100) + &"<p>".repeat(30_000);
    for part in ["repeat(1,0)", "repeat(2,0) repeat(2,1px) "] {
        let tracks = part.repeat(16_000 / part.len()) + "repeat(auto-fill,[a] 1px)";
        let css = format!(
            "body,p{{margin:0}}b,p{{display:grid;grid-template-rows:{tracks};grid-template-columns:{tracks};width:3000px;height:1px}}\
             b{{grid-template:repeat(9999,1px)/repeat(9999,1px)}}i{{grid-column:-1}}"
        );
        let tree = lay_out(&html, &css);
        let last = tree.preorder().into_iter().map(|b| tree.get(b).dimensions.content.x).fold(0.0, f32::max);
        assert_eq!((last, tree.page_height()), (3000.0, 31_101.0), "{part}");
    }
}

#[test]
fn huge_sizes_end() {
    for tracks in ["1e39fr 1fr", "1e39px 1e38fr", "minmax(1e39px,-1px)", "minmax(calc(1px / 0),1e-30fr) 1e30%", "auto min-content", "repeat(auto-fit,1e39px) 1e39px", "fit-content(1e39px) fit-content(1e30%)"] {
        for item in ["", "width:1e39px;height:1e39px", "margin:-1e39px", "place-self:center;width:1e39px", "align-self:baseline;height:1e39px;margin-left:auto", "min-width:1e30px;min-height:1e39%"] {
            let html = format!(
                "<div style='display:grid;gap:1e38px;place-content:space-around;grid-template-columns:{tracks};grid-template-rows:{tracks}'>\
                 <div style='{item}'>x</div><div style='grid-area:span 2/span 2;{item}'>x</div>"
            );
            lay_out(&html, "");
        }
    }
}
