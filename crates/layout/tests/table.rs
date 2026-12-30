// Ported from starfish-rs crates/layout/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Tables: the tests of starfish-rs, pages with the numbers of Chrome, and pages that want too
//! much.
// Without `table_caption_side_bottom`: there is no `caption-side`.

use std::time::Instant;

use starfish_css::parse_stylesheet;
use starfish_dom::Document;
use starfish_html::parse;
use starfish_layout::{
    BoxId, BoxKind, BoxTree, Dimensions, FontQuery, ImageSizes, LineMetrics, NodeId, Rect,
    TablePart, TextMeasurer, Viewport, layout,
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

struct Page {
    doc: Document,
    tree: BoxTree,
}

fn page(html: &str, css: &str, width: f32) -> Page {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(css)]);
    let mut images = ImageSizes::new();
    for n in (0..doc.len()).map(NodeId::from_index) {
        if doc.tag_name(n) == Some("img") {
            images.set(n, 40.0, 20.0);
        }
    }
    let tree = layout(&doc, &styled, Viewport::from_width(width), &images, &Fixed);
    Page { doc, tree }
}

/// Without spacing and padding, and with lines that are 20 px high.
fn plain(html: &str, css: &str) -> Page {
    let base = "body{margin:0} table{border-spacing:0} td,th{padding:0;line-height:20px}";
    page(html, &format!("{base} {css}"), 1000.0)
}

impl Page {
    fn node(&self, id: &str) -> NodeId {
        let is_it = |n: &NodeId| self.doc.get_attribute(*n, "id") == Some(id);
        let mut nodes = (0..self.doc.len()).map(NodeId::from_index);
        nodes.find(is_it).expect("an element with that id")
    }

    fn id(&self, id: &str) -> BoxId {
        self.tree.box_for(self.node(id)).expect("a box")
    }

    fn at(&self, id: &str) -> Rect {
        self.tree.get(self.id(id)).dimensions.border_box()
    }

    /// The x, y, width and height of its border box.
    fn sides(&self, id: &str) -> [f32; 4] {
        let r = self.at(id);
        [r.x, r.y, r.width, r.height]
    }

    fn texts(&self, id: &str) -> Vec<(String, f32, f32)> {
        let mut todo = vec![self.id(id)];
        let mut out = Vec::new();
        while let Some(id) = todo.pop() {
            let b = self.tree.get(id);
            todo.extend(b.children.iter().rev());
            if let Some(t) = &b.text {
                out.push((
                    t.clone(),
                    b.dimensions.content.x,
                    b.dimensions.content.width,
                ));
            }
        }
        out
    }
}

const TWO_BY_TWO: &str =
    "<table id=t><tr><td id=a>abcde<td id=b>abcde<tr><td id=c>abcde<td id=d>abcde</table>";

#[test]
fn table_2x2_no_spacing() {
    let p = plain(TWO_BY_TWO, "");
    assert_eq!(p.sides("a"), [0.0, 0.0, 50.0, 20.0]);
    assert_eq!(p.sides("b"), [50.0, 0.0, 50.0, 20.0]);
    assert_eq!(p.sides("c"), [0.0, 20.0, 50.0, 20.0]);
    assert_eq!(p.sides("d"), [50.0, 20.0, 50.0, 20.0]);
    assert_eq!(p.at("t").height, 40.0);
}

#[test]
fn table_column_sizes_to_widest_cell() {
    let p = plain("<table><tr><td id=a>ab<tr><td id=b>abcdef</table>", "");
    assert_eq!([p.at("a").width, p.at("b").width], [60.0, 60.0]);
}

#[test]
fn table_border_spacing_gaps() {
    let p = plain(TWO_BY_TWO, "table{border-spacing:10px}");
    assert_eq!(p.sides("a"), [10.0, 10.0, 50.0, 20.0]);
    assert_eq!([p.at("b").x, p.at("c").y], [70.0, 40.0]);
    assert_eq!(p.sides("t"), [0.0, 0.0, 130.0, 70.0]);
}

#[test]
fn table_border_spacing_two_lengths() {
    let p = plain(TWO_BY_TWO, "table{border-spacing:4px 12px}");
    assert_eq!([p.at("b").x, p.at("c").y], [58.0, 44.0]);
}

#[test]
fn table_border_collapse_ignores_spacing() {
    let p = plain(
        TWO_BY_TWO,
        "table{border-spacing:10px;border-collapse:collapse}",
    );
    assert_eq!([p.at("b").x, p.at("c").y], [50.0, 20.0]);
    assert_eq!(p.sides("t"), [0.0, 0.0, 100.0, 40.0]);
    let p = plain(
        TWO_BY_TWO,
        "table{border-spacing:10px;border-collapse:separate}",
    );
    assert_eq!([p.at("b").x, p.at("c").y], [70.0, 40.0]);
    assert_eq!(p.sides("t"), [0.0, 0.0, 130.0, 70.0]);
}

#[test]
fn table_colspan_two() {
    let html = "<table><tr><td id=s colspan=2>x<tr><td id=l>abcd<td id=r>abcd</table>";
    let p = plain(html, "table{border-spacing:6px}");
    assert_eq!([p.at("s").x, p.at("s").width], [6.0, 86.0]);
    assert_eq!([p.at("l").x, p.at("r").x], [6.0, 52.0]);
}

#[test]
fn table_rowspan_two() {
    let html = "<table><tr><td id=s rowspan=2>x<td id=t>top<tr><td id=b>bot</table>";
    let p = plain(html, "td{line-height:25px} #s{line-height:60px}");
    assert_eq!(p.at("s").height, 60.0);
    assert!(p.at("b").y >= p.at("t").y + p.at("t").height);
    assert!(p.at("t").x > p.at("s").x);
    assert_eq!(p.at("b").x, p.at("t").x);
}

#[test]
fn table_rowspan_overhang_single_row_no_panic() {
    let p = plain("<table><tr><td id=x rowspan=2>x</table>", "");
    assert_eq!(p.sides("x"), [0.0, 0.0, 10.0, 20.0]);
}

#[test]
fn table_rowspan_overhang_last_row_no_panic() {
    let p = plain("<table><tr><td id=a>a<tr><td id=b rowspan=3>b</table>", "");
    assert_eq!(p.sides("b"), [0.0, 20.0, 10.0, 20.0]);
}

#[test]
fn table_rowspan_two_in_range_spans_both_rows() {
    let html = "<table><tr><td id=s rowspan=2>x<td>top<tr><td>bot</table>";
    let p = plain(html, "table{border-spacing:8px} td{line-height:25px}");
    assert_eq!([p.at("s").y, p.at("s").height], [8.0, 58.0]);
}

/// 25 deep, as in starfish-rs, and as deep as the parser makes them, which has the last ones next
/// to each other. There is no limit after which they are blocks.
#[test]
fn table_deeply_nested_no_stack_overflow() {
    for depth in [25, 120, 512] {
        let html = "<table><tr><td>".repeat(depth) + "<i id=x style='display:block'>x</i>";
        let x = plain(&html, "table{border-spacing:1px}").at("x");
        assert_eq!(x.width, 10.0);
        assert!(depth == 512 || [x.x, x.y] == [depth as f32; 2], "{x:?}");
    }
    // Each has an anonymous row and cell. 505 of these take 3.7 MB of stack in the build for
    // debugging, where the program has 8 MB, but a test 2 MB.
    let html = "<div class=t>".repeat(240) + "<i id=x style='display:block'>x</i>";
    let x = plain(&html, ".t{display:table;border-spacing:1px}").at("x");
    assert_eq!([x.x, x.y, x.width], [240.0, 240.0, 10.0]);
}

#[test]
fn table_ragged_rows_no_panic() {
    let p = plain("<table><tr><td>a<td>b<td id=c>c<tr><td>d<td>e</table>", "");
    assert_eq!(p.at("c").x, 20.0);
}

#[test]
fn table_set_width_distributes() {
    let p = plain(TWO_BY_TWO, "table{width:300px}");
    assert_eq!(p.sides("a"), [0.0, 0.0, 150.0, 20.0]);
    assert_eq!(p.sides("b"), [150.0, 0.0, 150.0, 20.0]);
}

const LONG_BELOW: &str = "<table><tr><td id=a style='width:200px'>x<td id=b>x
    <tr><td id=c>abcdefghijklmnop<td id=d>abcdefghijklmnop</table>";

#[test]
fn table_fixed_first_row_widths_ignore_content() {
    let p = plain(LONG_BELOW, "table{width:300px;table-layout:fixed}");
    let widths = ["a", "b", "c", "d"].map(|id| p.at(id).width);
    assert_eq!(widths, [200.0, 100.0, 200.0, 100.0]);
    assert_eq!(p.at("b").x, 200.0);
}

#[test]
fn table_auto_vs_fixed_differ_by_content() {
    let p = plain(LONG_BELOW, "table{width:300px}");
    assert_eq!(["a", "b"].map(|id| p.at(id).width), [160.0, 160.0]);
}

#[test]
fn table_auto_shrink_to_fit() {
    let p = plain(
        "<table id=t><tr><td id=a>abcde<td id=b>abcdefgh</table>",
        "",
    );
    assert_eq!(
        ["t", "a", "b"].map(|id| p.at(id).width),
        [130.0, 50.0, 80.0]
    );
}

#[test]
fn table_height_with_vertical_spacing() {
    let p = plain(
        "<table id=t><tr><td>x</table>",
        "table{border-spacing:0 5px} td{line-height:30px}",
    );
    assert_eq!(p.at("t").height, 40.0);
}

#[test]
fn table_thead_tbody_row_groups() {
    let html = "<table><thead><tr><th id=h>abcde</thead><tbody><tr><td id=d>abcde</tbody></table>";
    let p = plain(html, "");
    assert_eq!([p.at("h").y, p.at("d").y], [0.0, 20.0]);
}

#[test]
fn table_anonymous_cell_fixup() {
    let html =
        "<div style='display:table'> <div id=c style='display:table-cell'>abcde</div> </div>";
    let p = page(html, "body{margin:0}", 1000.0);
    assert_eq!(
        [p.at("c").x, p.at("c").y, p.at("c").width],
        [0.0, 0.0, 50.0]
    );
}

#[test]
fn table_row_box_sized_for_background() {
    let p = plain("<table><tr id=r><td>abcde<td>abcde</table>", "");
    assert_eq!(p.sides("r"), [0.0, 0.0, 100.0, 20.0]);
}

#[test]
fn table_cell_border_padding_in_geometry() {
    let p = plain(
        "<table><tr><td id=a>abcde</table>",
        "td{padding:6px;border:2px solid}",
    );
    let d: Dimensions = p.tree.get(p.id("a")).dimensions;
    assert_eq!([d.border.left, d.padding.left], [2.0, 6.0]);
    assert_eq!(p.sides("a"), [0.0, 0.0, 66.0, 36.0]);
}

#[test]
fn nested_table_in_cell() {
    let html = "<table><tr><td id=o><table><tr><td id=a>abcde<td id=b>abcde</table></table>";
    let p = plain(html, "");
    assert_eq!([p.at("a").width, p.at("b").x], [50.0, 50.0]);
    assert_eq!(p.sides("o"), [0.0, 0.0, 100.0, 20.0]);
}

/// Texts are found again when a cell is laid out for the second time.
fn assert_spaces(p: &Page, id: &str) {
    let texts = p.texts(id);
    let [(_, x, width), (_, next, _)] = &texts[..] else {
        panic!("{texts:?}");
    };
    assert_eq!(next - x - width, 10.0, "{texts:?}");
}

#[test]
fn table_cell_keeps_inter_word_space() {
    let p = plain("<table><tr><td id=c>Red apples</table>", "");
    assert_spaces(&p, "c");
    assert_eq!(p.at("c").width, 100.0);
}

#[test]
fn table_multi_column_cells_keep_spaces() {
    let p = plain(
        "<table><tr><td id=a>Red apples<td id=b>Ripe bananas</table>",
        "",
    );
    assert_spaces(&p, "a");
    assert_spaces(&p, "b");
}

#[test]
fn table_colspan_cell_keeps_spaces() {
    let html = "<table><tr><td id=s colspan=2>Red apples<tr><td>abcd<td>abcd</table>";
    assert_spaces(&plain(html, "table{border-spacing:6px}"), "s");
}

#[test]
fn table_caption_above_grid() {
    let html = "<table id=t><caption id=c>Cap</caption><tr><td id=a>abcde</table>";
    let p = plain(html, "caption{line-height:20px}");
    assert_eq!([p.at("c").y, p.at("a").y], [0.0, 20.0]);
    // The height of the box has the caption in it.
    assert_eq!(p.at("t").height, 40.0);
}

#[test]
fn table_col_width_sets_column() {
    let p = plain(
        "<table><col width=120><col><tr><td id=a>x<td id=b>ab</table>",
        "",
    );
    assert_eq!(
        [p.at("a").width, p.at("b").x, p.at("b").width],
        [120.0, 120.0, 20.0]
    );
}

#[test]
fn table_col_span_two_widths() {
    let p = plain(
        "<table><col span=2 width=80><tr><td id=a>x<td id=b>x</table>",
        "",
    );
    assert_eq!(
        [p.at("a").width, p.at("b").x, p.at("b").width],
        [80.0, 80.0, 80.0]
    );
}

#[test]
fn table_col_width_fixed_layout() {
    let html = "<table><col width=200><col><tr><td id=a>abcdefghij<td id=b>x</table>";
    let p = plain(html, "table{width:300px;table-layout:fixed}");
    assert_eq!([p.at("a").width, p.at("b").width], [200.0, 100.0]);
}

#[test]
fn auto_table_distributes_between_min_and_max() {
    let html = "<table><tr><td id=a>1.<td id=b>aa bb cc dd ee</table>";
    let p = page(
        html,
        "body{margin:0} table{border-spacing:0} td{padding:0}",
        100.0,
    );
    assert_eq!(
        [p.at("a").width, p.at("b").x, p.at("b").width],
        [20.0, 20.0, 80.0]
    );
}

#[test]
fn cell_vertical_align_top_middle_bottom() {
    let html = "<table><tr><td style='line-height:100px'>tall<td id=m>mid<td id=t valign=top>top\
                <td id=b valign=bottom>bot<td id=l valign=baseline>base</table>";
    let p = plain(html, "");
    let line = |id: &str| {
        let line = p.tree.get(p.id(id)).children[0];
        p.tree.get(line).dimensions.content.y
    };
    assert_eq!(["m", "t", "b", "l"].map(line), [40.0, 0.0, 80.0, 0.0]);
}

#[test]
fn table_cells_in_an_inline_box_get_an_inline_table() {
    // One line: `a`, the cells, `d` (CSS 2.1 §17.2.1).
    let css = "body,p{margin:0} p{font-size:10px;line-height:20px}";
    let html = "<p id=p><span>a <i id=b>b</i><i id=c>c</i> d</span></p>";
    let p = page(html, &format!("{css} i{{display:table-cell}}"), 800.0);
    assert_eq!(p.at("p").height, 20.0);
    assert_eq!(p.at("b").y, p.at("c").y);
    assert!(p.at("c").x > p.at("b").x);
    let kinds: Vec<_> = p.tree.preorder().iter().map(|b| p.tree.get(*b)).collect();
    let table = kinds
        .iter()
        .find(|b| b.part == Some(TablePart::Table))
        .unwrap();
    assert_eq!(table.kind, BoxKind::InlineBlock);
    // With two rows the line keeps the baseline of the first one.
    let html = "<p id=p><span>a <i><i id=b>b</i></i><i><i id=c>c</i></i></span></p>";
    let p = page(
        html,
        &format!("{css} i{{display:table-row}} i i{{display:table-cell}}"),
        800.0,
    );
    assert_eq!([p.at("b").y, p.at("c").y], [0.0, 20.0]);
    assert_eq!(p.at("p").height, 40.0);
}

#[test]
fn block_img_in_table_cell_measures_tight() {
    let p = plain(
        "<table><tr><td id=t><img src=x style='display:block'></table>",
        "",
    );
    assert_eq!(p.at("t").width, 40.0);
}

/// Percentages of the height of an image are of that of the cell, which that image can make higher;
/// else of the height that the row gives the cell.
#[test]
fn percentage_heights_of_images() {
    let img = "<img id=i src=x style='display:block;width:9px;height:100%'>";
    let below = "<div style='height:5px'></div>";
    let heights = |table: &str, cell: &str| {
        let html = format!(
            "<table id=t {table}><tr><td id=c {cell}>{img}{below}<td style='height:100px'></table>"
        );
        let p = plain(&html, "");
        [p.at("t").height, p.at("i").height]
    };
    assert_eq!(heights("", "style='height:120px'"), [125.0, 120.0]);
    assert_eq!(heights("", "style='height:60px'"), [100.0, 60.0]);
    assert_eq!(heights("style='height:200px'", ""), [200.0, 200.0]);
    assert_eq!(
        heights("style='height:200px'", "style='height:60px'"),
        [200.0, 60.0]
    );
    let auto = heights("", "")[1];
    assert!(auto < 40.0, "{auto}");
}

/// Within the limits of the plan for pages of a few KB or MB that want much more.
#[test]
fn large_tables() {
    let row = |cell: &str, n: usize| format!("<tr>{}", cell.repeat(n));
    let huge = "<td colspan=1000 rowspan=65534>a";
    let pages = [
        ("100,000 rows", "<tr><td>a".repeat(100_000)),
        ("1,000 columns", row("<td>a", 1000).repeat(100)),
        ("50,000 cells in a row", row("<td>a", 50_000)),
        ("wide and high cells", format!("<tr>{huge}").repeat(10_000)),
        ("all in a row", row(huge, 10_000)),
        ("high cells", "<tr><td rowspan=65534>a<td>b".repeat(10_000)),
        (
            "high ones that grow",
            "<tr><td rowspan=3 style='height:200px'>a<td>b".repeat(20_000),
        ),
        (
            "wide cells",
            "<tr><td colspan=7>a<td colspan=990>b<td>c".repeat(10_000),
        ),
        (
            "columns",
            format!("{}<tr><td>a", "<col span=1000 width=9>".repeat(10_000)),
        ),
        ("groups", "<tbody><tr><td>a</tbody>".repeat(30_000)),
        ("empty groups", "<tbody></tbody>".repeat(50_000)),
        ("captions", "<caption>a</caption>".repeat(10_000)),
    ];
    let joined = "table{border-collapse:collapse} td,col{border:1px solid}";
    for ((name, html), css) in pages.iter().flat_map(|p| [(p, ""), (p, joined)]) {
        let start = Instant::now();
        let p = plain(
            &format!("<table id=t style='height:9000px'>{html}</table>"),
            css,
        );
        assert!(p.at("t").height >= 9000.0);
        // The test takes the build for debugging, which is some 10 times slower than the limit is
        // for.
        let seconds = start.elapsed().as_secs();
        assert!(seconds < 50, "{name}: {seconds} s");
    }
}

/// `[w,h]` is a block of that size, and `{a,b}` two inline-blocks with a height of 10 px in a line
/// of 20 px.
fn expand(html: &str) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut rest = html;
    while let Some(at) = rest.find(['[', '{', '@']) {
        out.push_str(&rest[..at]);
        let end = match rest.as_bytes()[at] {
            b'@' => {
                n += 1;
                out.push_str(&format!("id=e{n}"));
                rest = &rest[at + 1..];
                continue;
            }
            _ => at + rest[at..].find([']', '}']).unwrap(),
        };
        let (a, b) = rest[at + 1..end].split_once(',').unwrap();
        if rest[at..].starts_with('[') {
            out.push_str(&format!("<div style='width:{a}px;height:{b}px'></div>"));
        } else {
            for w in [a, b] {
                out.push_str(&format!("<s style='width:{w}px'></s>"));
            }
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

/// Pages 400 px wide, each followed by a line with the border boxes that Chrome 159 has for the
/// elements with an `@`: x, y, width, height. The one of a table is without its captions.
fn check(cases: &str) {
    let css = "body{margin:0;font-size:16px;line-height:20px} s{display:inline-block;height:10px}
               .c{border-collapse:collapse} .z{border-spacing:0} .z>*>*>*{padding:0}";
    let mut lines = cases.trim().lines();
    while let (Some(html), Some(want)) = (lines.next(), lines.next()) {
        let p = page(&format!("<!DOCTYPE html>{}", expand(html)), css, 400.0);
        for (i, want) in want.trim().split(' ').enumerate() {
            let want: Vec<f32> = want.split(',').map(|v| v.parse().unwrap()).collect();
            let id = p.id(&format!("e{}", i + 1));
            let b = p.tree.get(id);
            let mut r = b.dimensions.border_box();
            if b.part == Some(TablePart::Table) {
                let children = b.children.iter().map(|c| p.tree.get(*c));
                for c in children.filter(|c| c.part == Some(TablePart::Caption)) {
                    let height = c.dimensions.margin_box().height;
                    r.y += height;
                    r.height -= height;
                }
            }
            let got = [r.x, r.y, r.width, r.height];
            let same = got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 0.001);
            assert!(same, "{html}: e{} is {got:?}, not {want:?}", i + 1);
        }
    }
}

#[test]
fn boxes_and_columns_as_in_chrome() {
    check(
        r##"
<table @ style="width:200px;padding:10px;border:5px solid"><tr><td @>[20,10]</table>
  0,0,200,46 17,17,166,12
<div @ style="display:table;width:200px;padding:10px;border:5px solid"><div @ style="display:table-cell">[20,10]</div></div>
  0,0,230,40 15,15,200,10
<div @ style="display:table;width:20px;padding:10px"><div @ style="display:table-cell">[50,10]</div></div>
  0,0,70,30 10,10,50,10
<table @ style="min-width:200px"><tr><td @>[20,10]</table>
  0,0,200,16 2,2,196,12
<table @ style="max-width:100px"><tr><td @>[200,10]</table>
  0,0,206,16 2,2,202,12
<table @ style="max-width:100px;width:300px"><tr><td @>[20,10]</table>
  0,0,100,16 2,2,96,12
<table @ style="max-width:50px"><tr><td @>{40,40}</table>
  0,0,50,46 2,2,46,42
<table @ style="height:100px"><tr><td @>[20,10]</table>
  0,0,26,100 2,2,22,96
<table @ style="min-height:100px"><tr><td @>[20,10]</table>
  0,0,26,100 2,2,22,96
<table @ style="max-height:10px"><tr><td @>[20,30]</table>
  0,0,26,36 2,2,22,32
<table @ style="max-height:50px;height:100px"><tr><td @>[20,30]</table>
  0,0,26,50 2,2,22,46
<table @ style="height:100px;padding:10px;border:3px solid"><tr><td @>[20,10]</table>
  0,0,52,100 15,15,22,70
<div @ style="display:table;height:100px;padding:10px;border:3px solid"><div @ style="display:table-cell">[20,10]</div></div>
  0,0,46,126 13,13,20,100
<table class=z @><tr><td @ style="min-height:50px">[20,10]</table>
  0,0,20,10 0,0,20,10
<table class=z @><tr><td @ style="max-height:5px">[20,10]</table>
  0,0,20,10 0,0,20,10
<table class=z @><tr><td @ style="height:50px;padding:5px;border:2px solid">[20,10]</table>
  0,0,34,64 0,0,34,64
<table class=z @><tr><td @ style="height:50px;padding:5px;box-sizing:border-box">[20,10]</table>
  0,0,30,50 0,0,30,50
<table class=z @><tr><td @ style="min-width:50px;padding:5px">[20,10]</table>
  0,0,60,20 0,0,60,20
<table class=z @><tr><td @ style="max-width:10px">[20,10]</table>
  0,0,10,10 0,0,10,10
<table class=z @><tr><td @ style="max-width:50px">{40,40}</table>
  0,0,50,40 0,0,50,40
<table class=z @ style="width:300px"><tr><td @ style="max-width:50px">{40,40}</table>
  0,0,300,20 0,0,300,20
<table class=z @><tr><td @ style="width:30px;min-width:50px">[20,10]</table>
  0,0,50,10 0,0,50,10
<table class=z @><tr><td @ style="width:30px;max-width:20px">[10,10]</table>
  0,0,20,10 0,0,20,10
<table class=z @><tr><td @ style="width:10px">[20,10]</table>
  0,0,20,10 0,0,20,10
<table class=z @><tr><td @ style="width:10px" nowrap>{20,20}</table>
  0,0,40,20 0,0,40,20
<table class=z @><tr><td @ style="margin:10px;position:relative;left:3px">[20,10]</table>
  0,0,20,10 3,0,20,10
<table class=z @ style="width:200px"><tr><td @ style="padding:10%">[20,10]<td @>[20,10]</table>
  0,0,200,50 0,0,100,50 100,0,100,50
<table class=z @><tr><td @ style="padding:10%">[20,10]<td @>[20,10]</table>
  0,0,40,18 0,0,20,18 20,0,20,18
<table class=z @><tr><td @ style="width:50%">[20,10]<td @>[60,10]</table>
  0,0,120,10 0,0,60,10 60,0,60,10
<table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table>
  0,0,100,10 0,0,20,10 20,0,80,10
<table class=z @><tr><td @ style="width:20%;padding:5px">[20,10]<td @>[20,10]</table>
  0,0,150,20 0,0,30,20 30,0,120,20
<table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table>
  0,0,400,10 0,0,380,10 380,0,20,10
<table class=z @><tr><td @ style="width:100%">[20,10]</table>
  0,0,20,10 0,0,20,10
<table class=z @><tr><td @ style="width:80%">[20,10]<td @ style="width:80%">[20,10]</table>
  0,0,100,10 0,0,80,10 80,0,20,10
<table class=z @><tr><td @ style="width:60%">[20,10]<td @ style="width:60%">[20,10]<td @>[20,10]</table>
  0,0,400,10 0,0,227.765625,10 227.765625,0,152.234375,10 380,0,20,10
<table class=z @><tr><td @ style="width:0%">[20,10]<td @>[60,10]</table>
  0,0,80,10 0,0,20,10 20,0,60,10
<table @ style="width:200px"><tr><td @ style="width:50%">[20,10]<td @>[60,10]<td @>[10,10]</table>
  0,0,200,16 2,2,96,12 100,2,80.421875,12 182.421875,2,15.578125,12
<div @ style="float:left"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div>
  0,0,400,10 0,0,400,10 0,0,380,10 380,0,20,10
<div @ style="display:inline-block"><table class=z @ style="width:100%"><tr><td @>[20,10]<td @>[20,10]</table></div>
  0,5,40,10 0,5,40,10 0,5,20,10 20,5,20,10
<table class=z><tr><td @><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></table>
  0,0,40,10 0,0,40,10 0,0,20,10 20,0,20,10
<table class=z><tr><td @><table class=z @ style="width:100%"><tr><td @>[20,10]<td @>[20,10]</table><td @>[100,10]</table>
  0,0,40,10 0,0,40,10 0,0,20,10 20,0,20,10 40,0,100,10
<div style="display:flex"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div>
  0,0,40,10 0,0,20,10 20,0,20,10
"##,
    );
}

#[test]
fn wide_cells_and_percentages_as_in_chrome() {
    check(
        r##"
<table @ style="margin:7px;border:3px solid;padding:4px"><caption @>[10,10]</caption><tr><td @>[20,10]</table>
  7,17,40,30 7,7,40,10 16,26,22,12
<table @><caption @>[100,10]</caption><tr><td @>[20,10]</table>
  0,10,100,16 0,0,100,10 2,12,96,12
<table @><caption @ style="margin:5px 3px;padding:2px;border:1px solid">[100,10]</caption><tr><td @>[20,10]</table>
  0,26,112,16 3,5,106,16 2,28,108,12
<table @><caption @>{50,40}</caption><tr><td @>[20,10]</table>
  0,40,50,16 0,0,50,40 2,42,46,12
<table @><caption @ style="width:80px">[10,10]</caption><tr><td @>[20,10]</table>
  0,10,80,16 0,0,80,10 2,12,76,12
<table @><caption @ style="width:50%">[10,10]</caption><tr><td @>[20,10]</table>
  0,10,26,16 0,0,13,10 2,12,22,12
<table @><caption @>[10,10]</caption><caption @>[10,8]</caption><tr><td @>[20,10]</table>
  0,18,26,16 0,0,26,10 0,10,26,8 2,20,22,12
<table @ style="height:100px"><caption @>[10,10]</caption><tr><td @>[20,10]</table>
  0,10,26,100 0,0,26,10 2,12,22,96
<table @><caption @>[10,10]</caption></table>
  0,10,10,0 0,0,10,10
<table @ style="width:50px;border:3px solid"><caption @>[100,10]</caption><tr><td @>[20,10]</table>
  0,10,100,22 0,0,100,10 5,15,90,12
<table @ style="margin:auto"><caption @>[100,10]</caption><tr><td @>[20,10]</table>
  150,10,100,16 150,0,100,10 152,12,96,12
<table @><caption @ style="float:left">[10,10]</caption><tr><td @>[20,10]</table>
  0,0,26,28 2,2,10,10 2,14,22,12
<table @><caption @ style="position:absolute">[10,10]</caption><tr><td @>[20,10]</table>
  0,0,26,18 2,2,10,10 2,4,22,12
<div @ style="float:left"><table @><caption @>{50,40}</caption><tr><td @>[20,10]</table></div>
  0,0,50,56 0,40,50,16 0,0,50,40 2,42,46,12
<table @><caption @ style="margin:10px auto;width:10px">[10,10]</caption><tr><td @>[50,10]</table>
  0,30,56,16 23,10,10,10 2,32,52,12
<div @ style="display:table"><div style="display:table-caption" @>[10,10]</div>[30,10]</div>
  0,10,30,10 0,0,30,10
<table @></table>
  0,0,0,0
<table @><tr></table>
  0,0,0,0
<table @ style="width:100px;height:30px"></table>
  0,0,100,30
<table @ style="width:100px;border:2px solid"><tr></table>
  0,0,100,4
<table @><tbody></table>
  0,0,0,0
<table @><tr><tr><td @>[20,10]<tr></table>
  0,0,26,20 2,4,22,12
<table @><tbody><tbody><tr><td @>[20,10]<tbody></table>
  0,0,26,16 2,2,22,12
<table @><tr style="height:20px"><tr><td @>[20,10]<tr></table>
  0,0,26,40 2,24,22,12
<table @><tr><td @></table>
  0,0,6,6 2,2,2,2
<table @ style="padding:5px"></table>
  0,0,10,10
<table @ style="padding:5px;height:100px"><tr></table>
  0,0,10,100
<table @ style="width:200px;border:10px solid;border-spacing:5px;padding:3px"><tr><td @ style="padding:10% 0"><td @>[20,10]</table>
  0,0,200,70.78125 18,18,0,34.78125 23,18,159,34.78125
<table @ style="width:200px;table-layout:fixed"><tr><td @ style="padding:10%">[20,10]<td @>[20,10]</table>
  0,0,200,54 2,2,97,50 101,2,97,50
<table @ style="width:200px"><tr><td @><div @ style="width:50%;height:10px"></div><td @>[20,10]</table>
  0,0,200,16 2,2,16.15625,12 3,3,7.078125,10 20.15625,2,177.84375,12
<table @ style="width:200px"><tr><td @><div @ style="padding:10%"></div><td @>[20,10]</table>
  0,0,200,16 2,2,16.15625,12 3,6.59375,14.15625,2.8125 20.15625,2,177.84375,12
<table @ style="width:200px"><caption @ style="padding:10%">[10,10]</caption><tr><td @><td @>[20,10]</table>
  0,50,200,16 0,0,200,50 2,52,16.15625,12 20.15625,52,177.84375,12
"##,
    );
}

#[test]
fn heights_as_in_chrome() {
    check(
        r##"
<table class=z @><tr><td @>[20,10]<td @ style="position:absolute">[5,5]<td @>[20,10]</table>
  0,0,40,10 0,0,20,10 20,0,5,5 20,0,20,10
<table @><tr><td @>[20,10]<td @ style="position:absolute">[5,5]<td @ style="position:absolute">[5,5]<td @>[20,10]</table>
  0,0,52,16 2,2,22,12 26,2,7,7 26,2,7,7 28,2,22,12
<table @><tr><td @>[20,10]<td @ style="float:left">[5,5]<td @ style="float:left">[5,5]<td @>[20,10]</table>
  0,0,66,16 2,2,22,12 26,2,7,7 33,2,7,7 42,2,22,12
<table @><tr><td @>[20,10]<tr style="position:absolute"><td @>[5,5]<tr><td @>[20,10]</table>
  0,0,26,32 2,2,22,12 4,18,7,7 2,18,22,12
<table @><tr><td @>[20,10]<tbody style="position:absolute"><tr><td @>[5,5]<tbody><tr><td @>[20,10]</table>
  0,0,26,32 2,2,22,12 4,18,7,7 2,18,22,12
<table class=z @><tr style="height:50px"><td @>[20,10]<tr><td @>[20,10]</table>
  0,0,20,60 0,0,20,50 0,50,20,10
<table class=z @ style="height:100px"><tr style="height:50px"><td @>[20,10]<tr><td @>[20,10]</table>
  0,0,20,100 0,0,20,50 0,50,20,50
<table class=z @ style="height:100px"><tr style="height:20%"><td @>[20,10]<tr><td @>[20,10]</table>
  0,0,20,100 0,0,20,20 0,20,20,80
<table class=z @><tr style="height:20%"><td @>[20,10]<tr><td @>[20,10]</table>
  0,0,20,20 0,0,20,10 0,10,20,10
<table class=z @ style="height:100px"><tr><td @ style="height:20%">[20,10]<tr><td @>[20,10]</table>
  0,0,20,100 0,0,20,20 0,20,20,80
<table class=z @ style="height:200px"><tr><td @>[20,10]<tr><td @>[20,30]</table>
  0,0,20,200 0,0,20,50 0,50,20,150
<table class=z @ style="height:200px"><tr><td @><tr><td @>[20,30]</table>
  0,0,20,200 0,0,20,0 0,0,20,200
<table class=z @ style="height:200px"><tr><td @><tr><td @></table>
  0,0,0,200 0,0,0,100 0,100,0,100
<table class=z @ style="height:200px"><tr style="height:20px"><td @><tr><td @></table>
  0,0,0,200 0,0,0,20 0,20,0,180
<table class=z @ style="height:200px"><tr><td @>[20,10]<tbody><tr><td @>[20,30]</table>
  0,0,20,200 0,0,20,50 0,50,20,150
<table class=z @ style="height:200px"><thead><tr><td @>[20,10]<tbody><tr><td @>[20,30]<tfoot><tr><td @>[20,10]</table>
  0,0,20,200 0,0,20,10 0,10,20,180 0,190,20,10
<table class=z @ style="height:200px"><thead><tr><td @>[20,10]<tfoot><tr><td @>[20,10]</table>
  0,0,20,200 0,0,20,100 0,100,20,100
<table class=z @ style="height:200px"><tbody style="height:50px"><tr><td @>[20,10]<tbody><tr><td @>[20,30]</table>
  0,0,20,200 0,0,20,50 0,50,20,150
<table class=z @ style="height:200px"><tbody style="height:50%"><tr><td @>[20,10]<tbody><tr><td @>[20,30]</table>
  0,0,20,200 0,0,20,100 0,100,20,100
<table class=z @><tbody style="height:50px"><tr><td @>[20,10]<tr><td @>[20,30]</table>
  0,0,20,50 0,0,20,12.5 0,12.5,20,37.5
<table class=z @><tbody style="height:50%"><tr><td @>[20,10]<tr><td @>[20,30]</table>
  0,0,20,40 0,0,20,10 0,10,20,30
<table class=z @><tr style="min-height:50px"><td @>[20,10]</table>
  0,0,20,10 0,0,20,10
<table class=z @><tr style="height:50px;max-height:30px"><td @>[20,10]</table>
  0,0,20,50 0,0,20,50
<table class=z @><tr><td @ rowspan=2>[20,100]<td @>[20,10]<tr><td @>[20,30]</table>
  0,0,40,100 0,0,20,100 20,0,20,25 20,25,20,75
<table class=z @><tr><td @ rowspan=2>[20,100]<td @>[20,10]<tr><td @></table>
  0,0,40,100 0,0,20,100 20,0,20,100 20,100,20,0
<table class=z @><tr><td @ rowspan=2>[20,100]<td @><tr><td @></table>
  0,0,20,100 0,0,20,100 20,0,0,0 20,0,0,100
<table class=z @><tr style="height:20px"><td @ rowspan=2>[20,100]<td @>[20,10]<tr><td @>[20,10]</table>
  0,0,40,100 0,0,20,100 20,0,20,20 20,20,20,80
<table class=z @><tr style="height:20px"><td @ rowspan=2>[20,100]<td @>[20,10]<tr style="height:20px"><td @>[20,10]</table>
  0,0,40,100 0,0,20,100 20,0,20,50 20,50,20,50
<table class=z @><tr><td @ rowspan=3>[20,100]<td @>[20,10]<tr><td @>[20,10]<td @ rowspan=2>[20,60]<tr><td @>[20,10]</table>
  0,0,60,100 0,0,20,100 20,0,20,10 20,10,20,60 40,10,20,90 20,70,20,30
<table class=z @><tr><td @ rowspan=3>[20,100]<td @>[20,10]<tr><tr></table>
  0,0,40,100 0,0,20,100 20,0,20,100
<table class=z @><tr><td @ rowspan=0>[20,100]<td @>[20,10]<tr><td @>[20,10]</table>
  0,0,40,100 0,0,20,100 20,0,20,50 20,50,20,50
"##,
    );
}

#[test]
fn other_columns_as_in_chrome() {
    check(
        r##"
<table class=z @><tr><td @ colspan=2>[100,10]<tr><td @>[20,10]<td @>[30,10]</table>
  0,0,100,20 0,0,100,10 0,10,40,10 40,10,60,10
<table class=z @><tr><td @ colspan=2>[100,10]<tr><td @>[20,10]<td @></table>
  0,0,100,20 0,0,100,10 0,10,100,10 100,10,0,10
<table class=z @><tr><td @ colspan=2>[100,10]<tr><td @><td @></table>
  0,0,100,10 0,0,100,10 0,10,50,0 50,10,50,0
<table class=z @><tr><td @ colspan=2>[100,10]<tr><td @ style="width:20px">[10,10]<td @>[30,10]</table>
  0,0,100,20 0,0,100,10 0,10,20,10 20,10,80,10
<table class=z @><tr><td @ colspan=2>[100,10]<tr><td @ style="width:20px">[10,10]<td @ style="width:20px">[10,10]</table>
  0,0,100,20 0,0,100,10 0,10,50,10 50,10,50,10
<table class=z @><tr><td @ colspan=2>{100,20}<tr><td @ style="width:20px">[10,10]<td @ style="width:20px">[10,10]</table>
  0,0,100,50 0,0,100,40 0,40,50,10 50,40,50,10
<table class=z @><tr><td @ colspan=2 style="width:150px">[100,10]<tr><td @ style="width:20px">[10,10]<td @ style="width:20px">[10,10]</table>
  0,0,150,20 0,0,150,10 0,10,75,10 75,10,75,10
<table class=z @><tr><td @ colspan=2 style="width:50%">[100,10]<td @>[50,10]<tr><td @>[20,10]<td @>[10,10]</table>
  0,0,200.0625,20 0,0,100.015625,10 100.015625,0,100.046875,10 0,10,66.671875,10 66.671875,10,33.34375,10
<table class=z @><tr><td @ colspan=2 style="width:50%">[100,10]<td @>[50,10]<tr><td @ style="width:20%">[20,10]<td @>[10,10]</table>
  0,0,200,20 0,0,100,10 100,0,100,10 0,10,40,10 40,10,60,10
<table @><tr><td @ colspan=3>[100,10]<tr><td @>[20,10]</table>
  0,0,106,30 2,2,102,12 2,16,102,12
<table @><tr><td @ colspan=3>[100,10]<td @>[20,10]</table>
  0,0,130,16 2,2,102,12 106,2,22,12
<table @><tr><td @ colspan=3>[100,10]<td @>[20,10]<tr><td @ colspan=2>[20,10]<td @ colspan=2>[20,10]</table>
  0,0,130,30 2,2,102,12 106,2,22,12 2,16,100,12 104,16,24,12
<table @ style="width:300px"><tr><td @ colspan=3>[100,10]<td @>[20,10]<tr><td @ colspan=2>[20,10]<td @ colspan=2>[20,10]</table>
  0,0,300,30 2,2,241.34375,12 245.34375,2,52.65625,12 2,16,239.34375,12 243.34375,16,54.65625,12
<table @ style="width:300px;table-layout:fixed"><tr><td @ colspan=3>[100,10]<td @>[20,10]</table>
  0,0,300,16 2,2,221.5,12 225.5,2,72.5,12
<table @ style="table-layout:fixed"><tr><td @ colspan=3>[100,10]<td @>[20,10]</table>
  0,0,130,16 2,2,102,12 106,2,22,12
<table @><col width=50><col width=60><tr><td @>[20,10]</table>
  0,0,116,16 2,2,50,12
<table @><col width=50><col width=60><col><tr><td @>[20,10]<td @>[20,10]</table>
  0,0,116,16 2,2,50,12 54,2,60,12
<table @><col width=50><tr><td @>[80,10]<td @>[20,10]</table>
  0,0,110,16 2,2,82,12 86,2,22,12
<table @><col width=50><tr><td @ style="width:30px">[10,10]<td @>[20,10]</table>
  0,0,78,16 2,2,50,12 54,2,22,12
<table @><col width="50%"><tr><td @>[80,10]<td @>[20,10]</table>
  0,0,170,16 2,2,82,12 86,2,82,12
<table @><col style="min-width:50px"><tr><td @>[10,10]<td @>[20,10]</table>
  0,0,78,16 2,2,50,12 54,2,22,12
<table @><col style="width:50px;max-width:30px"><tr><td @>[10,10]<td @>[20,10]</table>
  0,0,78,16 2,2,50,12 54,2,22,12
<table @><colgroup width=50><tr><td @>[10,10]<td @>[20,10]</table>
  0,0,78,16 2,2,50,12 54,2,22,12
<table @><colgroup width=50 span=2><tr><td @>[10,10]<td @>[20,10]</table>
  0,0,106,16 2,2,50,12 54,2,50,12
<table @><colgroup width=50><col><col width=30><tr><td @>[10,10]<td @>[20,10]</table>
  0,0,86,16 2,2,50,12 54,2,30,12
<table @><colgroup width=50><col style="width:auto"><col width=30><tr><td @>[10,10]<td @>[20,10]</table>
  0,0,86,16 2,2,50,12 54,2,30,12
<table @><col span=3 width=30><tr><td @ colspan=3>[10,10]<td @>[20,10]</table>
  0,0,122,16 2,2,94,12 98,2,22,12
<table @><col span=3 width=30><tr><td @ colspan=3>{100,20}<td @>[20,10]</table>
  0,0,130,46 2,2,102,42 106,2,22,42
<table @ style="width:300px"><col span=2><col span=3 width=30><tr><td @>[20,10]</table>
  0,0,300,16 2,2,200,12
<table @ style="width:300px;table-layout:fixed"><col span=2><col span=3 width=30><tr><td @>[20,10]</table>
  0,0,300,16 2,2,99,12
<table @ style="width:300px"><col span=2><tr><td @ colspan=2>[20,10]<td @>[20,10]</table>
  0,0,300,16 2,2,147,12 151,2,147,12
<table @><col width=50></table>
  0,0,54,0
<table @ style="width:200px"><col width=50></table>
  0,0,200,0
<table @><col width=50><tr></table>
  0,0,54,4
<table @><caption @>[20,20]</caption><col width=50><tr></table>
  0,20,54,4 0,0,54,20
<table @><col width=50 style="padding:20px;border:5px solid"><tr><td @>[20,10]</table>
  0,0,54,16 2,2,50,12
<table @><col width=50><tr><td @ style="padding:20px">[20,10]</table>
  0,0,64,54 2,2,60,50
<table @ style="width:300px"><col width=50><col width=60><tr><td @>[20,10]<td @>[20,10]</table>
  0,0,300,16 2,2,133.625,12 137.625,2,160.375,12
<table @ style="width:300px"><col width=0><tr><td @>[20,10]<td @>[20,10]</table>
  0,0,300,16 2,2,22,12 26,2,272,12
<table @ style="table-layout:fixed;width:300px"><tr><td @>[20,10]<td @>[60,10]</table>
  0,0,300,16 2,2,147,12 151,2,147,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:50px">[20,10]<td @>[60,10]</table>
  0,0,300,16 2,2,52,12 56,2,242,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:50px">[20,10]<td @ style="width:30px">[60,10]</table>
  0,0,300,16 2,2,182,12 186,2,112,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:50px">[20,10]<td @ style="width:30%">[60,10]</table>
  0,0,300,16 2,2,203.8125,12 207.8125,2,90.1875,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:20%">[20,10]<td @ style="width:30%">[60,10]</table>
  0,0,300,16 2,2,118.375,12 122.375,2,175.625,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:20%;padding:0 10px">[20,10]<td @ style="width:30%">[60,10]<td @></table>
  0,0,300,16 2,2,78.390625,12 82.390625,2,89.59375,12 173.984375,2,124.015625,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:200px">[20,10]<td @ style="width:200px">[60,10]</table>
  0,0,410,16 2,2,202,12 206,2,202,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:200px">[20,10]<td @ style="width:200px">[60,10]<td @></table>
  0,0,412,16 2,2,202,12 206,2,202,12 410,2,0,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ colspan=2 style="width:200px">[20,10]<td @>[60,10]</table>
  0,0,300,16 2,2,202,12 206,2,92,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ colspan=2 style="width:50%">[20,10]<td @>[60,10]</table>
  0,0,300,16 2,2,148,12 152,2,146,12
<table @ style="table-layout:fixed;width:300px"><tr><td @>[20,10]<td @>[60,10]<tr><td @ style="width:200px">[60,10]<td @><td @></table>
  0,0,300,30 2,2,97.328125,12 101.328125,2,97.328125,12 2,16,97.328125,12 101.328125,16,97.328125,12 200.65625,16,97.34375,12
<table @ style="table-layout:fixed;width:300px"><tr><tr><td @ style="width:200px">[60,10]<td @><td @></table>
  0,0,300,18 2,4,97.328125,12 101.328125,4,97.328125,12 200.65625,4,97.34375,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="min-width:200px">[60,10]<td @><td @></table>
  0,0,300,16 2,2,97.328125,12 101.328125,2,97.328125,12 200.65625,2,97.34375,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="max-width:50px;width:80px">[60,10]<td @><td @></table>
  0,0,300,16 2,2,52,12 56,2,120,12 178,2,120,12
<table @ style="table-layout:fixed;width:20px"><tr><td @>[60,10]<td @><td @></table>
  0,0,20,16 2,2,4,12 8,2,4,12 14,2,4,12
<table @ style="table-layout:fixed;width:20px"><tr><td @ style="padding:15px">[60,10]<td @><td @></table>
  0,0,20,44 2,2,4,40 8,2,4,40 14,2,4,40
<table @ style="table-layout:fixed;width:100%"><tr><td @>[60,10]<td @><td @></table>
  0,0,400,16 2,2,130.65625,12 134.65625,2,130.65625,12 267.3125,2,130.6875,12
<table @ style="table-layout:fixed;min-width:200px"><tr><td @>[60,10]<td @><td @></table>
  0,0,200,16 2,2,180.359375,12 184.359375,2,5.8125,12 192.171875,2,5.828125,12
<div @ style="float:left"><table @ style="table-layout:fixed;width:100%"><tr><td @>[60,10]<td @><td @></table></div>
  0,0,400,16 0,0,400,16 2,2,130.65625,12 134.65625,2,130.65625,12 267.3125,2,130.6875,12
<table @ style="table-layout:fixed;width:300px"><col style="width:20%"><tr><td @ style="width:50px">[60,10]<td @><td @></table>
  0,0,300,16 2,2,58.390625,12 62.390625,2,116.796875,12 181.1875,2,116.8125,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:0">[60,10]<td @ style="width:50px"></table>
  0,0,300,16 2,2,10.875,12 14.875,2,283.125,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:0;padding:0">[60,10]<td @ style="width:0;padding:0"></table>
  0,0,300,14 2,2,147,10 151,2,147,10
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:80%">[60,10]<td @ style="width:80%"><td @>[5,5]</table>
  0,0,300,16 2,2,146,12 150,2,146,12 298,2,0,12
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:80%">[60,10]<td @ style="width:80px"></table>
  0,0,300,16 2,2,212,12 216,2,82,12
"##,
    );
}

#[test]
fn tables_beside_others_as_in_chrome() {
    check(
        r##"
<table class=z @><tr><td @>{30,20}<tr><td @ style="width:40px">[10,10]</table>
  0,0,40,50 0,0,40,40 0,40,40,10
<table class=z @><tr><td @>{45,20}<tr><td @ style="width:40px">[10,10]</table>
  0,0,45,50 0,0,45,40 0,40,45,10
<table class=z @><col width=40><tr><td @>{30,20}</table>
  0,0,40,40 0,0,40,40
<table class=z @ style="width:300px"><tr><td @>{30,20}<td @>[30,10]<tr><td @ style="width:40px">[10,10]</table>
  0,0,300,50 0,0,40,40 40,0,260,40 0,40,40,10
<table class=z @ style="width:200px"><tr><td @ style="width:0%">[20,10]<td @>[20,10]</table>
  0,0,200,10 0,0,20,10 20,0,180,10
<table class=z @ style="width:200px"><tr><td @ style="width:0">[20,10]<td @>[20,10]</table>
  0,0,200,10 0,0,20,10 20,0,180,10
<table class=z @ style="width:200px"><tr><td @ style="width:10%">[20,10]<td @ style="width:0%">[20,10]</table>
  0,0,200,10 0,0,180,10 180,0,20,10
<table class=z @ style="width:200px"><tr><td @ style="width:calc(10% + 20px)">[20,10]<td @>[20,10]</table>
  0,0,200,10 0,0,100,10 100,0,100,10
<table class=z @ style="width:200px"><tr><td @ style="width:30%">[20,10]<tr><td @ style="width:50px">[20,10]<td @>[5,5]</table>
  0,0,200,20 0,0,60,10 0,10,60,10 60,10,140,10
<table class=z @><tr><td @><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></table>
  0,0,40,10 0,0,40,10 0,0,40,10 0,0,20,10 20,0,20,10
<table class=z @><tr><td @><div><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></div></table>
  0,0,40,10 0,0,40,10 0,0,40,10 0,0,20,10 20,0,20,10
<table class=z @><tr><td @><div><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div></table>
  0,0,40,10 0,0,40,10 0,0,40,10 0,0,20,10 20,0,20,10
<table class=z @ style="width:300px"><tr><td @><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></table>
  0,0,300,10 0,0,300,10 0,0,100,10 0,0,20,10 20,0,80,10
<table class=z @><tr><td @><div style="width:200px"><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></div></table>
  0,0,200,10 0,0,200,10 0,0,100,10 0,0,20,10 20,0,80,10
<table class=z @><tr><td @ style="width:200px"><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></table>
  0,0,200,10 0,0,200,10 0,0,100,10 0,0,20,10 20,0,80,10
<div style="display:flex"><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></div>
  0,0,40,10 0,0,20,10 20,0,20,10
<div style="display:flex"><div><table class=z @><tr><td @ style="width:20%">[20,10]<td @>[20,10]</table></div></div>
  0,0,40,10 0,0,20,10 20,0,20,10
<div style="display:flex"><div><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div></div>
  0,0,40,10 0,0,20,10 20,0,20,10
<div style="display:flex"><div><div style="float:left"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div></div></div>
  0,0,40,10 0,0,20,10 20,0,20,10
<table class=z><tr><td @><div style="float:left"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div></table>
  0,0,40,10 0,0,40,10 0,0,20,10 20,0,20,10
<table class=z><tr><td @><div style="position:absolute"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div></table>
  0,0,0,0 0,0,400,10 0,0,380,10 380,0,20,10
<div style="position:absolute"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div>
  0,0,400,10 0,0,380,10 380,0,20,10
<div style="display:inline-block"><table class=z @><tr><td @ style="width:100%">[20,10]<td @>[20,10]</table></div>
  0,5,400,10 0,5,380,10 380,5,20,10
<div style="float:left" @>[300,20]</div><table @><tr><td @>{40,80}</table>
  0,0,300,20 300,0,100,46 302,2,96,42
<div style="float:left" @>[300,20]</div><table @><tr><td @>{120,80}</table>
  0,0,300,20 0,20,206,26 2,22,202,22
<div style="float:left" @>[300,20]</div><table @ style="margin:auto"><tr><td @>{40,10}</table>
  0,0,300,20 322,0,56,26 324,2,52,22
<div style="float:left" @>[300,20]</div><table @ style="width:50%"><tr><td @>{40,10}</table>
  0,0,300,20 0,20,200,26 2,22,196,22
<div style="float:left" @>[300,20]</div><table @ style="width:20%"><tr><td @>{40,10}</table>
  0,0,300,20 300,0,80,26 302,2,76,22
<center><div style="float:left" @>[300,20]</div><table @><tr><td @>{40,10}</table></center>
  0,0,300,20 322,0,56,26 324,2,52,22
<center><div style="float:left" @>[300,20]</div><div @ style="overflow:hidden;width:20px">[20,10]</div></center>
  0,0,300,20 340,0,20,10
<center><div style="float:left" @>[300,20]</div><div @ style="width:20px">[20,10]</div></center>
  0,0,300,20 190,0,20,10
<center><table @><caption @>[10,10]</caption><tr><td @>{40,10}</table><div @ style="max-width:50px;height:5px"></div></center>
  172,10,56,26 172,0,56,10 174,12,52,22 175,36,50,5
<table @ style="margin-left:20px"><tr><td @ style="width:100%">[20,5]<td>[5,5]</table>
  20,0,380,11 22,2,367,7
<table @ style="margin-left:20px;width:100%"><tr><td @ style="width:100%">[20,5]<td>[5,5]</table>
  20,0,400,11 22,2,387,7
<table @ style="border:3px solid;width:auto"><tr><td @ style="width:100%">[20,5]<td>[5,5]</table>
  0,0,400,17 5,5,381,7
"##,
    );
}

#[test]
fn percentage_heights_as_in_chrome() {
    check(
        r##"
<table class=z @><tr><td @ style="height:40px"><div @ style="width:9px;height:50%"></div><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,25,9,50 9,0,10,100
<table class=z @><tr><td @ style="height:60px"><div @ style="display:inline-block;width:9px;height:100%"></div></table>
  0,0,9,60 0,0,9,60 0,0,9,60
<table class=z @><tr><td @ style="height:60px"><div @ style="width:9px;height:100%"></div>[10,5]</table>
  0,0,10,60 0,0,10,60 0,0,9,60
<table class=z @ style="height:200px"><tr><td @ style="height:60px"><div @ style="width:9px;height:50%"></div></table>
  0,0,9,200 0,0,9,200 0,50,9,100
<table class=z @ style="height:200px"><tr><td @><div @ style="width:9px;height:100%"></div>[10,5]</table>
  0,0,10,200 0,0,10,200 0,0,9,200
<table class=z @ style="height:10px"><tr><td @><div @ style="width:9px;height:50%"></div><td>[10,50]</table>
  0,0,19,50 0,0,9,50 0,12.5,9,25
<table class=z @ style="min-height:100px"><tr><td @><div @ style="width:9px;height:50%"></div><td>[10,50]</table>
  0,0,19,100 0,0,9,100 0,50,9,0
<table class=z @ style="height:50%"><tr><td @><div @ style="width:9px;height:50%"></div><td>[10,50]</table>
  0,0,19,50 0,0,9,50 0,12.5,9,25
<table class=z @><tr><td @ style="height:40px"><div @ style="width:9px;height:50%"><div @ style="width:5px;height:50%"></div></div><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,25,9,50 0,25,5,25 9,0,10,100
<table class=z @><tr><td @ style="height:40px;vertical-align:middle"><div @ style="width:9px;height:100%"></div>[10,30]<td @>[10,100]</table>
  0,0,20,100 0,0,10,100 0,0,9,100 10,0,10,100
<table class=z @><tr><td @ style="height:40px"><table @ style="height:100%;width:9px"><tr><td>[2,2]</table><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,0,9,100 9,0,10,100
<table class=z @><tr><td @ rowspan=2 style="height:40px"><div @ style="width:9px;height:50%"></div><td @>[10,100]<tr><td>[10,100]</table>
  0,0,19,200 0,0,9,200 0,50,9,100 9,0,10,100
<table class=z @><tr><td @ style="height:40px"><div @ style="width:9px;height:100%;min-height:50px"></div><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,0,9,100 9,0,10,100
<table class=z @><tr><td @ style="height:40px;padding:5px"><div @ style="width:9px;height:100%;"></div><td @>[10,100]</table>
  0,0,29,100 0,0,19,100 5,5,9,90 19,0,10,100
<table class=z @><tr><td @ style="height:40px"><div style="display:flex" @><div @ style="width:9px;height:100%;"></div></div><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,50,9,0 0,50,9,0 9,0,10,100
<table class=z @><tr><td @ style="height:40px"><div @ style="width:9px;height:100%;overflow:hidden">[4,90]</div><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,0,9,100 9,0,10,100
<table class=z @ style="height:200px"><tr><td @><div @ style="width:9px;height:100%;overflow:hidden">[4,90]</div><td @>[10,100]</table>
  0,0,19,200 0,0,9,200 0,0,9,200 9,0,10,200
<table class=z @ style="height:200px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div><td @>[10,20]</table>
  0,0,19,200 0,0,9,200 0,50,9,100 9,0,10,200
<table class=z @><tr><td @ style="height:60px"><div @ style="width:9px;height:50%">[4,90]</div></table>
  0,0,9,90 0,0,9,90 0,22.5,9,45
<table class=z @><tr><td @ style="height:60px"><div @ style="width:9px;height:50%;overflow:hidden">[4,90]</div></table>
  0,0,9,90 0,0,9,90 0,22.5,9,45
<table class=z @><tr><td @ style="height:60px"><div @ style="width:9px;height:50%;min-height:90px"></div></table>
  0,0,9,90 0,0,9,90 0,0,9,90
<table class=z @><tr><td @ style="height:60px"><div @ style="width:9px;height:50px;max-height:50%"></div>[5,30]</table>
  0,0,9,80 0,0,9,80 0,5,9,40
<table class=z @><tr><td @ style="height:60px"><div @ style="width:9px;min-height:50%"></div>[5,50]</table>
  0,0,9,60 0,0,9,60 0,0,9,30
<table class=z @ style="height:60px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div></table>
  0,0,9,90 0,0,9,90 0,0,9,90
<table class=z @ style="height:60px"><tr><td @><div @ style="width:9px;height:50%;overflow:hidden">[4,90]</div></table>
  0,0,9,90 0,0,9,90 0,0,9,90
<table class=z @><tr><td @ style="height:60px"><table @ class=z style="height:100%"><tr><td @>[5,80]</table></table>
  0,0,5,80 0,0,5,80 0,0,5,80 0,0,5,80
<table class=z @><tr><td @ style="height:60px"><table @ class=z style="height:100%"><tr><td @>[5,8]</table>[5,5]</table>
  0,0,5,60 0,0,5,60 0,0,5,60 0,0,5,60
<table class=z @><tr><td @ style="height:20%">[5,8]<div @ style="height:50%"></div></table>
  0,0,5,8 0,0,5,8 0,8,5,0
<table class=z @ style="height:100px"><tr><td @ style="height:20%">[5,8]<div @ style="height:50%"></div><tr><td @>[5,8]<div @ style="height:50%"></div></table>
  0,0,5,100 0,0,5,20 0,9,5,10 0,20,5,80 0,44,5,40
<div style="height:120px"><table class=z @ style="height:50%"><tr><td @><div @ style="width:9px;height:50%"></div><td>[10,50]</table></div>
  0,0,19,60 0,0,9,60 0,15,9,30
<table class=z @ style="height:0"><tr><td @><div @ style="width:9px;height:50%"></div><td>[10,50]</table>
  0,0,19,50 0,0,9,50 0,12.5,9,25
<table class=z @><tr><td @ style="height:0"><div @ style="width:9px;height:50%"></div><td>[10,50]</table>
  0,0,19,50 0,0,9,50 0,12.5,9,25
<table class=z @><tr><td @ style="height:50%"><div @ style="width:9px;height:50%"></div><td>[10,50]</table>
  0,0,19,50 0,0,9,50 0,25,9,0
<table class=z @ style="height:60px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div><td @>[10,100]</table>
  0,0,19,100 0,0,9,100 0,25,9,50 9,0,10,100
<table class=z @ style="height:60px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div><td @>[10,90]</table>
  0,0,19,90 0,0,9,90 0,0,9,90 9,0,10,90
<table class=z @ style="height:60px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div><td @>[10,20]</table>
  0,0,19,90 0,0,9,90 0,0,9,90 9,0,10,90
<table class=z @ style="height:91px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div></table>
  0,0,9,91 0,0,9,91 0,22.75,9,45.5
<table class=z @ style="height:90px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div></table>
  0,0,9,90 0,0,9,90 0,0,9,90
<table class=z @ style="height:200px"><tr><td @><div @ style="width:9px;height:50%">[4,90]</div><tr><td @>[4,110]<div @ style="width:9px;height:50%"></div></table>
  0,0,9,200 0,0,9,90 0,0,9,90 0,90,9,110 0,200,9,0
<table class=z @ style="height:20px"><tr><td @>[4,30]<div @ style="width:9px;height:50%"></div></table>
  0,0,9,30 0,0,9,30 0,30,9,0
<table class=z @ style="height:20px"><tr><td @ style="padding:3px">[4,30]<div @ style="width:9px;height:50%"></div></table>
  0,0,15,36 0,0,15,36 3,33,9,0
<table class=z @ style="height:20px"><tr valign=top><td @>[4,30]<div @ style="width:9px;height:50%"></div></table>
  0,0,9,30 0,0,9,30 0,30,9,0
<table class=z @ style="height:20px"><tr valign=baseline><td @>[4,30]<div @ style="width:9px;height:50%"></div></table>
  0,0,9,30 0,0,9,30 0,30,9,0
<table class=z @ style="height:20px"><tr><td @ style="height:30%">[4,30]<div @ style="width:9px;height:50%"></div></table>
  0,0,9,30 0,0,9,30 0,30,9,0
<table class=z @ style="height:100px"><thead @><tr><td @>[5,10]</thead><tbody></tbody></table>
  0,0,5,100 0,0,5,10 0,0,5,10
<table @ style="height:116px"><tbody><tbody><tfoot><tr><th @ rowspan=2 style="height:55px">[40,2]</table>
  0,0,46,116 2,53,42,57
<table @><thead><tr><td @>[66,39]<td @>[66,1]<tbody style="height:60px"></table>
  0,0,142,105 2,2,68,41 72,2,68,41
<table @ style="height:210px"><tbody style="height:60px"><tr><td @>[58,5]<tbody style="height:40%"><tr><td @>[20,32]</table>
  0,0,64,210 2,2,60,122.40625 2,126.40625,60,81.59375
<table class=z @ style="height:200px"><tr style="height:50%"><td @>[5,5]<tr style="height:70%"><td @>[5,5]<tr style="height:20%"><td @>[5,5]</table>
  0,0,5,200 0,0,5,97.5 0,97.5,5,97.5 0,195,5,5
<table class=z @><tr><td @ rowspan=2>[9,42]<td @>[9,31]<tr><td @ rowspan=0>[9,60]<tr><td @>[9,42]</table>
  0,0,18,91 0,0,9,43.4375 9,0,9,31 9,31,9,60 0,43.4375,9,47.5625
<table class=z @><tr><td @ colspan=2 rowspan=3>[90,62]<tr><td @ rowspan=0>[9,82]<tr><td @ colspan=3>[46,34]</table>
  0,0,145,82 0,0,90,82 90,0,9,82 99,0,46,82
<table @><tr><td @>{18,16}<td @ colspan=3 rowspan=2>[63,35]<tr><td @ colspan=2 rowspan=2>{24,57}<td @ colspan=3>[39,26]<tr><td @>[49,3]<td @ colspan=4>{38,26}<tr><td @>{3,8}<td @ colspan=2 rowspan=2>{22,5}</table>
  0,0,218,104 2,2,81,22 85,2,65,52 2,26,83,52 152,26,64,28 87,56,61,22 150,56,66,22 2,80,81,22 85,80,63,22
<table @><tr><td @>{27,55}<td @ colspan=2 rowspan=2>[19,39]<td @ colspan=2>{10,52}<tr><td @>[29,20]<td @ colspan=2>{12,37}<td @>{1,34}<tr><td @ colspan=2>{30,5}<th @>{32,1}<td @ rowspan=0>{2,10}<tr><th @>{3,43}<td @>[10,15]<td @ colspan=2>{26,41}</table>
  0,0,256.84375,98 2,2,84,22 88,2,61.84375,46 151.84375,2,64,22 2,26,84,22 151.84375,26,64,22 217.84375,26,37,22 2,50,98,22 102,50,47.84375,22 151.84375,50,64,46 2,74,84,22 88,74,12,22 102,74,113.84375,22
<table @><tr><td @ style="min-width:107px;max-width:104px">[40,17]</table>
  0,0,113,23 2,2,109,19
<table @><tr><td @ style="width:100%">[24,25]<td @>[6,34]<tr><td @>{15,33}<td @ style="width:10%">[78,37]</table>
  0,0,400,81 2,2,314,36 318,2,80,36 2,40,314,39 318,40,80,39
<table @><col style="min-width:40px" span=2><tr><td @>[29,1]</table>
  0,0,44,7 2,2,40,3
<div @ style="display:flex;flex-wrap:wrap"><table @><caption @>{23,25}</caption><tr><td @>[46,30]<th @>{24,22}</table><div @>[20,30]</div></div>
  0,0,400,56 0,20,102,36 0,0,102,20 2,22,48,32 52,22,48,32 102,0,20,56
<div @ style="display:flex"><table @><tr><td @>[4,5]<div @ style="height:100%"></div></table><div @>[20,30]</div></div>
  0,0,400,30 0,0,10,30 2,2,6,26 3,17.5,4,0 10,0,20,30
<table @ style="table-layout:fixed;width:300px"><tr><td @ style="width:100%"><td @ style="width:100%"><td @ style="width:50%"></table>
  0,0,300,6 2,2,116.40625,2 120.40625,2,116.40625,2 238.8125,2,59.1875,2
<div style="display:flex"><div @ style="display:table-cell">[5,5]</div><div @ style="display:table-row">[6,6]</div></div>
  0,0,5,6 5,0,6,6
<div @ style="display:table-cell">[5,5]</div><div @ style="display:table-cell">[6,6]</div>[7,7]<div @ style="display:table-row">[8,8]</div>
  0,0,5,6 5,0,6,6 0,13,8,8
<div @ style="display:table"><div @ style="float:left">[5,5]</div><div @ style="display:table-cell">[6,9]</div></div>
  0,0,11,9 0,4,5,5 5,0,6,9
<table class=z @><tr><td @ style="margin:9px;max-height:3px;min-height:30px">[5,5]<td @>[6,8]</table>
  0,0,11,8 0,0,5,8 5,0,6,8
<table @ align=center width=100><tr><td @>[5,5]</table>
  150,0,100,11 152,2,96,7
<table @ align=right width=100><tr><td @>[5,5]</table>
  300,0,100,11 302,2,96,7
<table @ border=3 cellpadding=4 cellspacing=5><tr><td @>[5,5]<th @>[5,5]</table>
  0,0,51,31 8,8,15,15 28,8,15,15
<table @ border><tr><td @>[5,5]</table>
  0,0,15,15 3,3,9,9
<table @ border=0 cellpadding=0><tr><td @ height=30 valign=bottom>[5,5]<td @ valign=top><div @ style="height:7px"></div></table>
  0,0,11,34 2,2,5,30 9,2,0,30 9,2,0,7
<table @><tr height=40 align=right><td @ width=50><div @ style="width:20px;height:7px"></div><td @ width=50 align=left><div @ style="width:20px;height:7px"></div></table>
  0,0,110,44 2,2,52,40 33,18.5,20,7 56,2,52,40 57,18.5,20,7
"##,
    );
}

#[test]
fn columns_without_rows_as_in_chrome() {
    // The spacing above the first group of rows is there even if no group has a row.
    check(
        r##"
<table @ style="border-spacing:3px 7px"><col width=30><col width=20></table>
  0,0,59,0
<table @ style="border-spacing:3px 7px"><col width=30><col width=20><tbody></table>
  0,0,59,7
<table @ style="border-spacing:3px 7px"><col width=30><col width=20><tbody style="height:9px"></table>
  0,0,59,16
<table @ style="border-spacing:3px 7px;height:50px"><col width=30><col width=20><tbody></table>
  0,0,59,50
"##,
    );
}

#[test]
fn tables_narrower_than_their_columns_as_in_chrome() {
    // What is around them has room for the columns.
    check(
        r##"
<div @ style="display:flex"><table @ style="width:9px"><tr><td @>[44,18]<td @>[20,30]</table><div @>[9,9]</div></div>
  0,0,400,36 0,0,74,36 2,2,46,32 50,2,22,32 74,0,9,36
<div @ style="display:flex;width:50px"><table @ style="max-width:9px"><tr><td @>[44,18]</table><div @ style="flex:1">[9,9]</div></div>
  0,0,50,24 0,0,50,24 2,2,46,20 50,0,9,24
<div @ style="display:flex;flex-direction:column;align-items:flex-start"><table @ style="width:9px"><tr><td @>[44,18]</table></div>
  0,0,400,24 0,0,50,24 2,2,46,20
<div @ style="float:left"><table @ style="width:9px"><tr><td @>[44,18]</table></div>
  0,0,50,24 0,0,50,24 2,2,46,20
<table @><tr><td @><table @ style="width:9px"><tr><td @>[44,18]</table></table>
  0,0,56,30 2,2,52,26 3,3,50,24 5,5,46,20
"##,
    );
}

#[test]
fn tables_in_flex_containers_as_in_chrome() {
    check(
        r##"
<div @ style="display:flex"><table @ style="flex:1"><tr><td>[30,18]</table><div @ style="flex:1">[30,18]</div></div>
  0,0,400,24 0,0,200,24 200,0,200,24
<div @ style="display:flex"><table @ style="flex-grow:1;width:10px"><tr><td>[201,18]</table><div @ style="flex:1">[30,18]</div></div>
  0,0,400,24 0,0,207,24 207,0,193,24
<div @ style="display:flex;flex-direction:column"><table @ style="height:20px"><tr><td>[30,18]<tr><td>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,64 0,0,400,46 0,46,400,18
<div @ style="display:flex;flex-direction:column;height:30px"><table @ style="height:20px;min-height:0;max-height:9px"><tr><td>[30,18]<tr><td>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,30 0,0,400,46 0,46,400,18
<div @ style="display:flex;flex-direction:column"><table @ style="height:100px"><caption @>[5,9]</caption><tr><td @>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,127 0,9,400,100 0,0,400,9 2,11,396,96 0,109,400,18
<div @ style="display:flex;flex-direction:column;height:200px"><table @ style="flex:1 1 5px"><caption @>[5,9]</caption><tr><td @>[30,18]</table><div @ style="flex:3">[30,18]</div></div>
  0,0,400,200 0,9,400,51.5 0,0,400,9 2,11,396,47.5 0,60.5,400,139.5
<div @ style="display:flex;flex-direction:column;height:200px"><table @ style="flex:1;max-height:60px"><caption @>[5,9]</caption><tr><td @>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,200 0,9,400,51 0,0,400,9 2,11,396,47 0,60,400,18
<div @ style="display:flex;flex-direction:column;height:100px"><table @ style="min-height:60px"><caption @>[5,9]</caption><tr><td @>[30,18]</table><div @ style="flex:none">[30,90]</div></div>
  0,0,400,100 0,9,400,51 0,0,400,9 2,11,396,47 0,60,400,90
<div @ style="display:flex;flex-direction:column"><table @ style="flex:1;height:70px"><tr><td @>[30,18]</table></div>
  0,0,400,24 0,0,400,24 2,2,396,20
<div @ style="display:flex;flex-direction:column"><table @ style="max-height:9px"><tr><td @>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,42 0,0,400,24 2,2,396,20 0,24,400,18
<div @ style="display:flex;height:20px"><table @><tr><td @>[30,18]<tr><td>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,20 0,0,36,46 2,2,32,20 36,0,30,20
<div @ style="display:flex;flex-direction:column;align-items:center"><table @><tr><td @ style="width:30%">[30,18]<td @>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,42 143.671875,0,112.65625,24 145.671875,2,32,20 179.671875,2,74.65625,20 185,24,30,18
<div @ style="display:flex"><table @><tr><td @ style="width:30%">[30,18]<td @>[30,18]</table><div @>[30,18]</div></div>
  0,0,400,24 0,0,70,24 2,2,32,20 36,2,32,20 70,0,30,24
"##,
    );
}

#[test]
fn percentages_and_boxes_as_in_chrome() {
    check(
        r##"
<table @ style="width:200px"><tr><td @ style="width:20%">[5,5]<td @>[5,5]<tr><td style="width:60%">[5,5]<td>[5,5]</table>
  0,0,200,20 2,2,116.390625,7 120.390625,2,77.609375,7
<table @ style="width:200px"><tr><td @ style="width:60%">[5,5]<td @>[5,5]<tr><td style="width:20%">[5,5]<td>[5,5]</table>
  0,0,200,20 2,2,116.390625,7 120.390625,2,77.609375,7
<table @ style="table-layout:fixed;width:200px"><tr><td @ style="box-sizing:border-box;width:50%;padding:0 7px">[5,5]<td @>[5,5]</table>
  0,0,200,11 2,2,97,7 101,2,97,7
<table @ style="table-layout:fixed;width:200px"><tr><td @ style="box-sizing:border-box;width:50px;padding:0 7px">[5,5]<td @>[5,5]</table>
  0,0,200,11 2,2,50,7 54,2,144,7
<table @ style="table-layout:fixed;width:9px"><tr><td @ style="width:80%">[50,5]<td @ style="width:20px">[5,5]</table>
  0,0,28,11 2,2,0,7 4,2,22,7
<table @ style="table-layout:fixed;width:9px"><col style="width:50%;min-width:80px"><tr><td @>[5,5]<td @ style="width:20px">[5,5]</table>
  0,0,108,11 2,2,80,7 84,2,22,7
<table @ style="table-layout:fixed;width:200px"><tr><td @ style="width:70%;padding:0 20px">[5,5]<td @ style="width:70%">[5,5]<td @ style="width:30px">[5,5]</table>
  0,0,200,11 2,2,92.984375,7 96.984375,2,67.015625,7 166,2,32,7
<table @ style="table-layout:fixed;width:200px"><tr><td @ style="width:90%;padding:0 20px">[5,5]<td @ style="width:90%">[5,5]</table>
  0,0,200,11 2,2,112.609375,7 116.609375,2,81.390625,7
<table @ style="table-layout:fixed;width:200px"><col width="20%"><col><tr><td @ style="width:50%;padding:0 7px">[5,5]<td @>[5,5]</table>
  0,0,200,11 2,2,111,7 115,2,83,7
<table @ style="table-layout:fixed;width:200px"><col width="50%"><col><tr><td @ style="width:20%">[5,5]<td @>[5,5]</table>
  0,0,200,11 2,2,97,7 101,2,97,7
<table @ style="table-layout:fixed;width:300px"><col width="10%"><col width="5%"><col><tr><td @ colspan=2 style="width:60%">[5,5]<td @>[5,5]<tr><td @>[5,5]</table>
  0,0,300,20 2,2,45.78125,7 49.78125,2,248.21875,7 2,11,29.1875,7
"##,
    );
}

#[test]
fn spans_and_percentages_of_heights_as_in_chrome() {
    check(
        r##"
<table @ style="height:106px"><tr><td @ style="height:20%">[5,5]<td style="height:60%">[5,5]<tr><td @>[5,5]</table>
  0,0,20,106 2,2,7,61.1875 2,65.1875,7,38.8125
<table @ style="height:106px"><tr><td @ style="height:60%">[5,5]<td style="height:20%">[5,5]<tr><td @>[5,5]</table>
  0,0,20,106 2,2,7,61.1875 2,65.1875,7,38.8125
<table @><tr><td @ rowspan=2>[5,100]<td @>[5,5]<tr><td @>[5,5]<td @ rowspan=2>[5,60]<tr><td @>[5,5]</table>
  0,0,29,115 2,2,7,102 11,2,7,7 11,11,7,93 20,11,7,102 2,106,7,7
<table @><tr style="height:20%"><td @ rowspan=2>[5,80]<td @>[5,20]<tr><td @>[5,40]</table>
  0,0,20,86 2,2,7,82 11,2,7,27.5 11,31.5,7,52.5
<table @><tr><td @ rowspan=2>[5,80]<td @>[5,2]<tr style="height:40px"><td @ style="height:30%">[5,20]</table>
  0,0,20,86 2,2,7,82 11,2,7,7.265625 11,11.265625,7,72.734375
<table @><tr><td @ rowspan=2>[5,80]<td @>[5,2]<tr style="height:40px"><td @>[5,20]</table>
  0,0,20,86 2,2,7,82 11,2,7,40 11,44,7,40
"##,
    );
}

#[test]
fn joined_borders_as_in_chrome() {
    // Not those tables where Chrome 159 has the right border from a line inside of the table.
    check(
        r##"
<table class=c @><tr><td @ style="border:1px solid">[20,10]<td @ style="border:1px solid">[20,10]<tr><td @ style="border:1px solid">[20,10]<td @ style="border:1px solid">[20,10]</table>
  0,0,47,27 0.5,0.5,23,13 23.5,0.5,23,13 0.5,13.5,23,13 23.5,13.5,23,13
<table class=c @><tr><td @ style="border:3px solid">[20,10]<td @ style="border:1px solid">[20,10]<tr><td @ style="border:1px solid">[20,10]<td @ style="border:5px solid">[20,10]</table>
  0,0,56,36 1.5,1.5,25,15 26.5,1.5,27,15 1.5,16.5,25,17 26.5,16.5,27,17
<table class=c @ style="border:5px solid;padding:9px"><tr><td @>[20,10]<td @ style="border:2px solid">[20,10]</table>
  0,0,56,22 2.5,2.5,25.5,17 28,2.5,25.5,17
<table class=c @ style="border:5px solid;width:100px"><tr><td @>[20,10]<td @ style="border:2px solid">[20,10]</table>
  0,0,100,22 2.5,2.5,47.5,17 50,2.5,47.5,17
<table class=c @><tr><td @ style="border:1px solid">[20,10]<tr><td @ style="border:9px solid">[20,10]<tr><td @ style="border:3px solid">[20,10]</table>
  0,0,40,58 4.5,0.5,31,17 4.5,17.5,31,21 4.5,38.5,31,18
<table class=c @><tr><td @ style="border:9px solid">[20,10]<tr><td @ style="border:1px solid">[20,10]<tr><td @ style="border:3px solid">[20,10]</table>
  0,0,40,60 4.5,4.5,31,21 4.5,25.5,31,18 4.5,43.5,31,15
<table class=c @><tr style="border-bottom:3px solid"><td @>[20,10]<td @>[20,10]<tr><td @>[20,10]</table>
  0,0,44,27 0,0,22,13.5 22,0,22,13.5 0,13.5,22,13.5
<table class=c @><tr style="border:3px solid"><td @>[20,10]<td @>[20,10]<tr style="border:3px solid"><td @>[20,10]</table>
  0,0,50,33 1.5,1.5,23.5,15 25,1.5,23.5,15 1.5,16.5,23.5,15
<table class=c @><thead style="border:3px solid"><tr><td @>[20,10]<tbody style="border-top:5px solid"><tr><td @>[20,10]<tr><td @>[20,10]</table>
  0,0,28,44 1.5,1.5,25,16 1.5,17.5,25,14.5 1.5,32,25,12
<table class=c @><col style="border:3px solid"><col><tr><td @>[20,10]<td @>[20,10]<tr><td @ colspan=2>[20,10]</table>
  0,0,50,30 1.5,1.5,25,13.5 26.5,1.5,23.5,13.5 1.5,15,48.5,13.5
<table class=c @><colgroup style="border:3px solid"><col><col></colgroup><tr><td @>[20,10]<td @>[20,10]</table>
  0,0,50,18 1.5,1.5,23.5,15 25,1.5,23.5,15
<table class=c @><tr><td @ style="border:3px solid" colspan=2>[20,10]<tr><td @ style="border:1px solid">[20,10]<td @ style="border:7px solid">[20,10]</table>
  0,0,60,41 1.5,1.5,55,17 1.5,18.5,26,19 27.5,18.5,29,19
<table class=c @><tr><td @ rowspan=2 style="border:1px solid">[20,10]<td @ style="border:3px solid">[20,10]<tr><td @ style="border:9px solid">[20,10]</table>
  0,0,63,45 0.5,1.5,27,39 27.5,1.5,31,18 27.5,19.5,31,21
<table class=c @><tr><td @ style="border:3px solid">[20,10]<tr><td @ style="border:1px solid">[20,10]<td @ style="border:7px solid">[20,10]</table>
  0,0,60,39 1.5,1.5,26,15 1.5,16.5,26,19 27.5,16.5,29,19
<table @ border=1 class=c><tr><td @>[20,10]<td @>[20,10]</table>
  0,0,47,14 0.5,0.5,23,13 23.5,0.5,23,13
<table @ border=6 class=c><tr><td @>[20,10]<td @>[20,10]</table>
  0,0,57,24 3,3,25.5,18 28.5,3,25.5,18
<table class=c @ style="border:5px solid"><caption @>[20,10]</caption><tr><td @>[20,10]</table>
  0,10,32,22 0,0,32,10 2.5,12.5,27,17
<table class=c @ style="border:5px solid"></table>
  0,0,0,0
<table class=c @ style="border:5px solid"><tr></table>
  0,0,0,0
<table class=c @ style="table-layout:fixed;width:200px"><tr><td @ style="border:3px solid;width:40px">[20,10]<td @ style="border:1px solid">[20,10]<td @ style="border:1px solid">[20,10]</table>
  0,0,200,18 1.5,1.5,45,15 46.5,1.5,76.5,15 123,1.5,76.5,15
<table class=c @><tr><td @ style="border:1px solid">[20,10]<tr><td @ style="border-top:0">[20,10]</table>
  0,0,24,26 0.5,0.5,23,13 0.5,13.5,23,12.5
<table @ class=c><tr><td @ style="border:8px solid">[10,10]<tr><td @>[10,10]<td @>[10,10]</table>
  0,0,36,40 4,4,20,20 4,24,20,16 24,24,12,16
<table @ class=c><tr><td @ colspan=2 style="border:8px solid">[10,10]<tr><td @ colspan=4>[60,10]</table>
  0,0,70,40 4,4,62,20 4,24,62,16
<table @ class=c><tr><td @ colspan=4>[60,10]<tr><td @ colspan=2 style="border:8px solid">[10,10]</table>
  0,0,70,40 4,0,62,16 4,16,62,20
<table @ class=c><tr><td @ colspan=6>[60,10]<tr><td @ colspan=2 style="border:8px solid">[10,10]<td @ colspan=2>[10,10]</table>
  0,0,66,40 4,0,62,16 4,16,34.4375,20 38.4375,16,27.5625,20
<table @ class=c><tr><td @ colspan=6>[60,10]<tr><td @ style="border:8px solid">[10,10]<td @>[10,10]</table>
  0,0,66,40 4,0,62,16 4,16,34.4375,20 38.4375,16,27.5625,20
<table @ class=c style="border:6px solid"><tr><td @ colspan=6>[60,10]<tr><td @ style="border:8px solid">[10,10]<td @>[10,10]</table>
  0,0,75,46 4,3,68,19 4,22,34.8594,20 38.8594,22,33.1406,20
<table @ class=c><tr><td @ colspan=3 style="border:4px solid">[60,10]<tr><td @ style="border:8px solid">[10,10]</table>
  0,0,74,44 4,2,66,18 4,20,66,20
<table @ class=c><col style="border:8px solid"><tr><td @ colspan=3>[60,10]</table>
  0,0,78,28 4,4,70,20
<table @ class=c><col><col style="border:8px solid"><tr><td @ colspan=3>[60,10]</table>
  0,0,62,12 0,0,62,12
<table @ class=c><col span=2><col style="border:8px solid"><tr><td @>[60,10]</table>
  0,0,62,12 0,0,62,12
<table @ class=c><col span=2><col width=20 style="border:8px solid"><tr><td @>[60,10]</table>
  0,0,86,20 0,4,62,12
<table @ class=c><colgroup style="border:8px solid"><col><col></colgroup><tr><td @>[60,10]</table>
  0,0,78,28 4,4,70,20
<table @ class=c><tr style="border:8px solid"><td @>[60,10]<tr><td @>[60,10]<td @>[60,10]</table>
  0,0,136,40 4,4,66,20 4,24,66,16 70,24,62,16
<table @ class=c><tr><td @ colspan=2 rowspan=2 style="border:6px solid">[10,10]<td @ style="border:2px solid">[10,10]<tr><td @ style="border:4px solid">[10,10]</table>
  0,0,40,37 3,3,18,31 21,3,17,15 21,18,17,16
<table @ class=c><colgroup style="border:8px solid"></colgroup><colgroup span=2 style="border:4px solid"></colgroup><tr><td @>[10,10]<td @>[10,10]<td @>[10,10]</table>
  0,0,56,28 4,4,20,20 24,4,16,20 40,4,14,20
<table @ class=c><tbody style="border:4px solid"><tr><td @>[10,10]<tr><td @>[10,10]<tbody style="border:2px solid"><tr><td @>[10,10]</table>
  0,0,20,46 2,2,16,14 2,16,16,14 2,30,16,15
<table @ class=c style="border-spacing:9px;border:3px solid;padding:20px"><tr><td @ style="padding:5px;border:1px solid">[10,10]<td @>[10,10]</table>
  0,0,39,26 1.5,1.5,22,23 23.5,1.5,14,23
<table @ class=c style="width:100%;margin:12px 0"><tr><td @ style="border:1px solid;padding:6px 13px">{20,20}<td @ style="border:1px solid;padding:6px 13px">{40,40}<tr><td @ style="border:1px solid;padding:6px 13px">{20,20}<td @ style="border:1px solid;padding:6px 13px">{40,30}</table>
  0,12,400,67 0.5,12.5,153.625,33 154.125,12.5,245.375,33 0.5,45.5,153.625,33 154.125,45.5,245.375,33
<div style="display:flex"><table @ class=c style="border:4px solid"><tr><td @ style="border:2px solid">[10,10]</table><div @>[10,40]</div></div>
  0,0,20,40 2,2,16,36 20,0,10,40
<div @ style="float:left"><table @ class=c style="border:4px solid;padding:7px"><tr><td @ style="border:10px solid">[30,10]</table></div>
  0,0,52,32 0,0,52,32 5,5,42,22
<div @ style="position:absolute;padding:1px"><table @ class=c style="border:4px solid;padding:7px"><tr><td @ style="border:10px solid">[30,10]</table></div>
  0,0,54,34 1,1,52,32 6,6,42,22
<table @ class=c style="position:absolute;right:0;border:4px solid;padding:7px"><tr><td @ style="border:10px solid">[30,10]</table>
  348,0,52,32 353,5,42,22
<div @ style="display:inline-block"><table @ class=c style="display:inline-table;border:4px solid;padding:7px"><tr><td @ style="border:10px solid">[30,10]</table></div>
  0,0,52,32 0,0,52,32 5,5,42,22
<table @ class=c style="height:100px;border:4px solid;padding:7px"><tr><td @ style="border:10px solid">[30,10]<tr><td @>[30,10]</table>
  0,0,52,100 5,5,42,49.8906 5,54.8906,42,43.1094
<table @ class=c style="height:100px;width:150px;box-sizing:content-box;border:4px solid;padding:7px"><tr><td @ style="border:10px solid">[30,10]<tr><td @>[30,10]</table>
  0,0,160,107 5,5,150,53.6562 5,58.6562,150,46.3438
<table @ class=c><tr><td @ style="width:50px;box-sizing:border-box;border:10px solid">[3,10]<td @ style="width:50px;border:10px solid">[3,10]</table>
  0,0,122,32 5,5,50,22 55,5,62,22
<table @ class=c><tr><td @ style="border:1px solid"><table @><tr><td @ style="border:2px solid">[10,10]</table></table>
  0,0,24,24 0.5,0.5,23,23 2,2,20,20 4,4,16,16
<table @ class=c><tr><td @ style="border:4px solid"><table @ class=c><tr><td @ style="border:2px solid">[10,10]</table></table>
  0,0,26,26 2,2,22,22 5,5,16,16 6,6,14,14
<table @ class=c style="table-layout:fixed;width:200px"><tr><td @>[10,10]<td @ colspan=3 style="border:4px solid">[10,10]</table>
  0,0,200,20 0,2,49.5,16 49.5,2,148.5,16
<table @ class=c style="table-layout:fixed;width:200px"><tr><td @ style="width:40px">[10,10]<td @ colspan=3>[10,10]<tr><td @>[10,10]<td @ style="border:4px solid">[10,10]</table>
  0,0,200,32 0,0,42,14 42,0,158,14 0,14,42,16 42,14,52.6562,16
<table @ class=c style="table-layout:fixed;width:200px"><col><col><col style="border:6px solid"><tr><td @>[10,10]</table>
  0,0,200,18 0,3,65.6562,12
<table @ class=c><tr><td @>[10,10]<tr><td @>[10,10]<tbody style="border:8px solid"></tbody><tbody><tr><td @>[10,10]</table>
  0,0,12,36 0,0,12,12 0,12,12,12 0,24,12,12
"##,
    );
}

#[test]
fn joined_borders_have_a_limit() {
    // 1,500 rows with 1,000 columns: the second table is over it, and has two borders at each side.
    let row = "<tr><td>a";
    let table = |id: &str| {
        let first = format!("<tr>{}", "<td>".repeat(1000));
        format!(
            "<table id={id}><tr><td id=c{id}>a{}{first}</table>",
            row.repeat(1499)
        )
    };
    let css = "table{border-collapse:collapse;border-spacing:3px} td{border:6px solid}";
    let p = plain(&(table("a") + &table("b")), css);
    assert_eq!(p.at("ca").height, 26.0);
    assert_eq!(p.at("cb").height, 32.0);
    assert_eq!(p.at("cb").x, 0.0);
}

/// A line between two groups goes with the first one (measured in Chrome).
#[test]
fn joined_borders_move_with_their_row_group() {
    let css =
        "table{border-collapse:collapse} td{border:4px solid;width:20px;height:20px;padding:0}
        .m{position:relative;top:9px;left:5px}";
    // The left ends of the lines from the first crossing of each row, across and down.
    let lines = |html: &str| -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
        let p = plain(html, css);
        let lines = &p.tree.get(p.id("t")).borders.as_ref().unwrap().lines;
        let (down, across): (Vec<_>, Vec<_>) =
            lines.iter().partition(|l| l.rect.height > l.rect.width);
        let ends = |lines: Vec<&starfish_layout::Line>| {
            let ends = lines.iter().map(|l| (l.rect.x, l.rect.y));
            ends.filter(|(x, _)| *x < 10.0).collect()
        };
        (ends(across), ends(down))
    };
    let (across, _) = lines("<table id=t><tbody class=m><tr><td><tbody><tr><td></table>");
    let still = lines("<table id=t><tbody><tr><td><tbody><tr><td></table>");
    let by = |i: usize, (dx, dy): (f32, f32)| (still.0[i].0 + dx, still.0[i].1 + dy);
    assert_eq!(
        across,
        [by(0, (5.0, 9.0)), by(1, (5.0, 9.0)), by(2, (0.0, 0.0))]
    );
    let (across, down) = lines("<table id=t><tbody><tr><td><tbody class=m><tr><td></table>");
    assert_eq!(
        across,
        [by(0, (0.0, 0.0)), by(1, (0.0, 0.0)), by(2, (5.0, 9.0))]
    );
    assert_eq!(down[0], still.1[0]);
    assert_eq!(down[1], (still.1[1].0 + 5.0, still.1[1].1 + 9.0));
    // A row that no group is written around does not take the place of the table.
    let html = "<div style='display:table;border-collapse:collapse' class=m id=t><div style='display:table-row'><p style='display:table-cell;border:4px solid;width:20px;height:20px;margin:0'></div></div>";
    assert_eq!(lines(html).0[0], still.0[0]);
}

#[test]
fn a_cell_with_a_transform_is_above_the_joined_borders() {
    let raised = |css: &str| {
        let html = "<table><tbody id=b><tr id=r><td id=d>x<td>x</table>";
        let css = format!("table{{border-collapse:collapse}} td{{border:1px solid}} {css}");
        let tree = page(html, &css, 400.0).tree;
        let cells = tree.preorder().into_iter().map(|id| tree.get(id)).filter(|b| b.part == Some(TablePart::Cell));
        cells.map(|b| b.borders.as_ref().unwrap().is_raised).collect::<Vec<_>>()
    };
    assert_eq!(raised(""), [false, false]);
    assert_eq!(raised("#d{transform:translate(0)}"), [true, false]);
    assert_eq!(raised("#r{transform:translate(0)}"), [true, true]);
    assert_eq!(raised("#b{transform:translate(0)}"), [true, true]);
}
