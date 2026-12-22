// Ported from starfish-rs crates/layout/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Line breaking, whitespace, `text-align`, line heights and baselines.

use starfish_css::parse_stylesheet;
use starfish_dom::Document;
use starfish_html::parse;
use starfish_layout::inline::used_line_height;
use starfish_layout::{
    BoxKind, BoxStyleRef, BoxTree, DefaultMeasurer, FontQuery, ImageSizes, LayoutBox, Level,
    LineMetrics, TextMeasurer, Viewport,
};
use starfish_style::{ComputedStyle, LineHeight, StyledTree, style_tree};

/// With no images, in a viewport this wide.
fn layout<M: TextMeasurer>(doc: &Document, t: &StyledTree, width: f32, m: &M) -> BoxTree {
    starfish_layout::layout(doc, t, Viewport::from_width(width), &ImageSizes::new(), m)
}

fn build(html: &str, css: &str) -> (Document, StyledTree) {
    let doc = parse(html);
    let tree = style_tree(&doc, &[parse_stylesheet(css)]);
    (doc, tree)
}

fn by_id<'a>(t: &'a BoxTree, doc: &Document, id: &str) -> &'a LayoutBox {
    let found = t.preorder().into_iter().find(|b| {
        let b = t.get(*b);
        b.kind != BoxKind::LineBox && doc.get_attribute(b.style.node(), "id") == Some(id)
    });
    t.get(found.expect("a box with that id"))
}

fn kids<'a>(t: &'a BoxTree, b: &LayoutBox) -> Vec<&'a LayoutBox> {
    b.children.iter().map(|c| t.get(*c)).collect()
}

/// Words are 10 px per char; metrics are `size` and `size / 4`, no gap.
struct Fixed;
impl TextMeasurer for Fixed {
    fn measure(&self, text: &str, _font: &FontQuery) -> f32 {
        text.chars().count() as f32 * 10.0
    }
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: font.size,
            descent: font.size / 4.0,
            line_gap: 0.0,
        }
    }
}

#[test]
fn all_inline_no_anonymous() {
    let (doc, t) = build(
        "<html><body><div id='d'><span>a</span> <span>b</span></div></body></html>",
        "",
    );
    let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
    let d = by_id(&root, &doc, "d");
    // div ran inline layout → its children are LineBoxes, no AnonymousBlock.
    assert!(kids(&root, d).iter().all(|c| c.kind == BoxKind::LineBox));
    assert!(!d.children.is_empty());
}

#[test]
fn wraps_into_three_lines() {
    // 7 words, each 3 chars; per-char 10px → word=30, space=10.
    // avail width chosen so 3 words fit: 30+10+30+10+30 = 110, +10+30 = 150 > 120.
    let (doc, t) = build(
        "<html><body><p id='p'>aaa bbb ccc ddd eee fff ggg</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    let root = layout(&doc, &t, 120.0, &m);
    let p = by_id(&root, &doc, "p");
    let lines = kids(&root, p);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].children.len(), 3);
    assert_eq!(lines[1].children.len(), 3);
    assert_eq!(lines[2].children.len(), 1);
    // fragment x positions on the first line: 0, 40, 80 (relative to p.x=0)
    assert_eq!(kids(&root, lines[0])[0].dimensions.content.x, 0.0);
    assert_eq!(kids(&root, lines[0])[1].dimensions.content.x, 40.0);
    assert_eq!(kids(&root, lines[0])[2].dimensions.content.x, 80.0);
}

#[test]
fn line_height_normal_and_px() {
    let (doc, t) = build(
        "<html><body><p id='p'>hi</p></body></html>",
        "body{margin:0} p{margin:0;font-size:20px}",
    );
    let root = layout(&doc, &t, 800.0, &DefaultMeasurer);
    let p = by_id(&root, &doc, "p");
    let line = kids(&root, p)[0];
    assert_eq!(line.dimensions.content.height, 24.0); // 1.2 * 20

    let (doc2, t2) = build(
        "<html><body><p id='p'>hi</p></body></html>",
        "body{margin:0} p{margin:0;font-size:20px;line-height:30px}",
    );
    let root2 = layout(&doc2, &t2, 800.0, &DefaultMeasurer);
    let p2 = by_id(&root2, &doc2, "p");
    let line2 = kids(&root2, p2)[0];
    assert_eq!(line2.dimensions.content.height, 30.0);
}

#[test]
fn overlong_word_on_own_line() {
    let (doc, t) = build(
        "<html><body><p id='p'>aaaaaaaaaa bbb</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    // 10-char word = 100px > avail 50; goes alone, overflowing.
    let m = Fixed;
    let root = layout(&doc, &t, 50.0, &m);
    let p = by_id(&root, &doc, "p");
    let lines = kids(&root, p);
    assert_eq!(lines.len(), 2);
    assert_eq!(kids(&root, lines[0])[0].dimensions.content.width, 100.0);
}

#[test]
fn second_line_y_below_first() {
    let (doc, t) = build(
        "<html><body><p id='p'>aaa bbb ccc</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    // avail 40 → only 1 word per line (30 + 10 + 30 = 70 > 40)
    let root = layout(&doc, &t, 40.0, &m);
    let p = by_id(&root, &doc, "p");
    let lines = kids(&root, p);
    assert_eq!(lines.len(), 3);
    let h0 = lines[0].dimensions.content.height;
    assert_eq!(
        lines[1].dimensions.content.y,
        lines[0].dimensions.content.y + h0
    );
}

#[test]
fn text_align_center_offsets() {
    let (doc, t) = build(
        "<html><body><p id='p'>aaa</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px;text-align:center}",
    );
    let m = Fixed;
    // word width 30 in avail 100 → slack 70 → offset 35.
    let root = layout(&doc, &t, 100.0, &m);
    let p = by_id(&root, &doc, "p");
    let line = kids(&root, p)[0];
    assert_eq!(kids(&root, line)[0].dimensions.content.x, 35.0);
}

#[test]
fn a_line_too_long_starts_at_the_left_edge() {
    for align in ["right", "center"] {
        let css = format!("body{{margin:0}} p{{margin:0;text-align:{align}}}");
        let (doc, t) = build("<p id='p'>aaaaa</p>", &css);
        let tree = layout(&doc, &t, 30.0, &Fixed);
        let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
        assert_eq!(kids(&tree, line)[0].dimensions.content.x, 0.0, "{align}");
    }
}

#[test]
fn adjacent_inline_runs_no_whitespace() {
    // <p>a<span>b</span>c</p> — no source whitespace between pieces, so the
    // three single-char runs must abut: x = 0, N, 2N (N = 10).
    let (doc, t) = build(
        "<html><body><p id='p'>a<span>b</span>c</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    let root = layout(&doc, &t, 800.0, &m);
    let p = by_id(&root, &doc, "p");
    let line = kids(&root, p)[0];
    let xs: Vec<f32> = kids(&root, line)
        .iter()
        .map(|c| c.dimensions.content.x)
        .collect();
    assert_eq!(xs, vec![0.0, 10.0, 20.0]);
    let texts: Vec<Option<&str>> = kids(&root, line)
        .iter()
        .map(|c| c.text.as_deref())
        .collect();
    assert_eq!(texts, vec![Some("a"), Some("b"), Some("c")]);
}

#[test]
fn adjacent_inline_runs_with_whitespace() {
    // <p>a <span>b</span> c</p> — a space exists on each side of <span>, so
    // each word advances by an extra space (10px): x = 0, 20, 40.
    let (doc, t) = build(
        "<html><body><p id='p'>a <span>b</span> c</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    let root = layout(&doc, &t, 800.0, &m);
    let p = by_id(&root, &doc, "p");
    let line = kids(&root, p)[0];
    let xs: Vec<f32> = kids(&root, line)
        .iter()
        .map(|c| c.dimensions.content.x)
        .collect();
    assert_eq!(xs, vec![0.0, 20.0, 40.0]);
}

#[test]
fn exact_fit_wrap_boundary_stays_on_line() {
    // Two 3-char words (30px each) + one space (10px) = 70 == avail 70.
    // The `<=` boundary keeps the second word on the same line.
    let (doc, t) = build(
        "<html><body><p id='p'>aaa bbb</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    let root = layout(&doc, &t, 70.0, &m);
    let p = by_id(&root, &doc, "p");
    let lines = kids(&root, p);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].children.len(), 2);
    assert_eq!(kids(&root, lines[0])[1].dimensions.content.x, 40.0);
}

#[test]
fn multibyte_text_places_without_panic() {
    // "héllo wörld" — multibyte chars; FixedMeasurer counts by char, so each
    // word is 5 chars = 50px, space 10px → second word at x = 60.
    let (doc, t) = build(
        "<html><body><p id='p'>héllo wörld</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    let root = layout(&doc, &t, 800.0, &m);
    let p = by_id(&root, &doc, "p");
    let line = kids(&root, p)[0];
    assert_eq!(line.children.len(), 2);
    assert_eq!(kids(&root, line)[0].text.as_deref(), Some("héllo"));
    assert_eq!(kids(&root, line)[1].text.as_deref(), Some("wörld"));
    assert_eq!(kids(&root, line)[0].dimensions.content.x, 0.0);
    assert_eq!(kids(&root, line)[1].dimensions.content.x, 60.0);
}

#[test]
fn text_run_collapses_whitespace() {
    let (doc, t) = build(
        "<html><body><p id='p'>a    b</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px}",
    );
    let m = Fixed;
    let root = layout(&doc, &t, 800.0, &m);
    let p = by_id(&root, &doc, "p");
    let line = kids(&root, p)[0];
    // two words "a" and "b", collapsed single space between.
    assert_eq!(line.children.len(), 2);
    assert_eq!(kids(&root, line)[0].text.as_deref(), Some("a"));
    assert_eq!(kids(&root, line)[1].text.as_deref(), Some("b"));
}

#[test]
fn a_64th_of_a_pixel_too_much_still_fits() {
    let (doc, t) = build("<p id='p'>aaa bbb</p>", "body,p{margin:0}");
    for (avail, lines) in [(70.0 - 1.0 / 64.0, 1), (70.0 - 1.0 / 32.0, 2)] {
        let tree = layout(&doc, &t, avail, &Fixed);
        assert_eq!(by_id(&tree, &doc, "p").children.len(), lines);
    }
}

#[test]
fn mixed_font_sizes_share_a_baseline() {
    let (doc, t) = build(
        "<p id='p'>a <span>b</span> c</p>",
        "body,p{margin:0} p{font-size:16px} span{font-size:32px;line-height:31px}",
    );
    let tree = layout(&doc, &t, 800.0, &Fixed);
    let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
    let p = by_id(&tree, &doc, "p").style.node();
    assert_eq!(line.style, BoxStyleRef::Anonymous(p));
    // 16px: 16 above, 4 below. 32px: 32 + floor((31 - 40) / 2) = 27 and 4.
    assert_eq!(line.baseline, 27.0);
    assert_eq!(line.dimensions.content.height, 31.0);
    let runs = kids(&tree, line);
    let y: Vec<f32> = runs.iter().map(|r| r.dimensions.content.y).collect();
    assert_eq!(y, [11.0, -5.0, 11.0]);
    let h: Vec<f32> = runs.iter().map(|r| r.dimensions.content.height).collect();
    assert_eq!(h, [20.0, 40.0, 20.0]);
}

#[test]
fn a_line_is_as_high_as_one_in_the_font_of_its_container() {
    let (doc, t) = build(
        "<div id='d'><span>b</span><p>x</p></div>",
        "body,p{margin:0} div{font-size:16px;line-height:30px} span{font-size:8px;line-height:10px}",
    );
    let tree = layout(&doc, &t, 800.0, &Fixed);
    // Also in an anonymous block. 16 + floor((30 - 20) / 2) above the baseline.
    let anon = kids(&tree, by_id(&tree, &doc, "d"))[0];
    let line = kids(&tree, anon)[0];
    assert_eq!(line.baseline, 21.0);
    assert_eq!(line.dimensions.content.height, 30.0);
    assert_eq!(kids(&tree, line)[0].dimensions.content.y, 13.0);
}

#[test]
fn a_block_splits_the_inline_box_around_it() {
    let (doc, t) = build(
        "<div id='d'>a <a>b <i>c<div>block <b>d</b></div> e</i></a> f</div>",
        "body{margin:0} body,a,b,i{font-size:16px}",
    );
    let tree = layout(&doc, &t, 800.0, &Fixed);
    let d = by_id(&tree, &doc, "d");
    // Each block as its words with where they are.
    let words = |b: &LayoutBox| -> Vec<(String, f32, f32)> {
        let runs = kids(&tree, b).into_iter().flat_map(|l| kids(&tree, l));
        runs.map(|r| {
            (
                r.text.clone().unwrap(),
                r.dimensions.content.x,
                r.dimensions.content.y,
            )
        })
        .collect()
    };
    let word = |t: &str, x: f32, y: f32| (t.to_string(), x, y);
    let blocks = kids(&tree, d);
    let kinds: Vec<BoxKind> = blocks.iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        [
            BoxKind::AnonymousBlock,
            BoxKind::BlockContainer,
            BoxKind::AnonymousBlock
        ]
    );
    assert_eq!(
        words(blocks[0]),
        [
            word("a", 0.0, 0.0),
            word("b", 20.0, 0.0),
            word("c", 40.0, 0.0)
        ]
    );
    assert_eq!(
        words(blocks[1]),
        [word("block", 0.0, 20.0), word("d", 60.0, 20.0)]
    );
    assert_eq!(
        words(blocks[2]),
        [word("e", 0.0, 40.0), word("f", 20.0, 40.0)]
    );
}

#[test]
fn a_link_around_only_a_block_makes_no_other_line() {
    let (doc, t) = build(
        "<div id='d'> <a> <div>text</div> </a> </div><div id='e'>x</div>",
        "body{margin:0}",
    );
    let tree = layout(&doc, &t, 800.0, &Fixed);
    let runs = tree
        .preorder()
        .into_iter()
        .filter_map(|b| tree.get(b).text.clone());
    assert_eq!(runs.collect::<Vec<_>>(), ["text", "x"]);
    assert_eq!(by_id(&tree, &doc, "d").dimensions.content.height, 20.0);
}

#[test]
fn half_leading_is_rounded_down() {
    let (doc, t) = build(
        "<p id='p'>a b</p>",
        "body,p{margin:0} p{font-size:16px;line-height:1.5625}",
    );
    let tree = layout(&doc, &t, 10.0, &Fixed);
    let lines = kids(&tree, by_id(&tree, &doc, "p"));
    // 25px lines around 20px of text: 2 of the 5 px go above.
    assert_eq!(lines[0].baseline, 18.0);
    assert_eq!(lines[1].dimensions.content.y, 25.0);
    assert_eq!(kids(&tree, lines[1])[0].dimensions.content.y, 27.0);
}

#[test]
fn whitespace_between_inline_boxes_is_a_space() {
    for html in ["<b>a</b> <b>b</b>", "a<b> </b>b", "a <!-- x --> b"] {
        let (doc, t) = build(&format!("<p id='p'>{html}</p>"), "body,p{margin:0}");
        let tree = layout(&doc, &t, 800.0, &Fixed);
        let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
        assert_eq!(kids(&tree, line)[1].dimensions.content.x, 20.0, "{html}");
    }
}

#[test]
fn a_space_has_the_font_of_the_run_it_is_in() {
    // `DefaultMeasurer`: 5 px per char in the paragraph, 10 px in `b`.
    for (html, x) in [
        ("a <b>b</b>", 10.0),
        ("a<b> b</b>", 15.0),
        ("<b>a </b>b", 20.0),
        // Of two that meet the first stays.
        ("a <b> b</b>", 10.0),
        ("<b>a </b> b", 20.0),
        ("<b>a </b> <b> b</b>", 20.0),
    ] {
        let (doc, t) = build(
            &format!("<p id='p'>{html}</p>"),
            "body,p{margin:0} p{font-size:10px} b{font-size:20px}",
        );
        let tree = layout(&doc, &t, 800.0, &DefaultMeasurer);
        let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
        assert_eq!(kids(&tree, line)[1].dimensions.content.x, x, "{html}");
    }
}

#[test]
fn a_line_breaks_only_at_a_space() {
    for (html, avail, want) in [
        ("<b>aaaa</b>, bbbb", 40.0, vec!["aaaa,", "bbbb"]),
        ("cc <b>aaaa</b>, bb", 70.0, vec!["cc", "aaaa,", "bb"]),
        ("cc <b>aaaa</b>, bb", 80.0, vec!["ccaaaa,", "bb"]),
        ("c <b>a</b><i>a</i><b>a</b> b", 40.0, vec!["c", "aaa", "b"]),
        ("c <b>a</b><i>a</i><b>a</b> b", 50.0, vec!["caaa", "b"]),
    ] {
        let (doc, t) = build(&format!("<p id='p'>{html}</p>"), "body,p{margin:0}");
        let tree = layout(&doc, &t, avail, &Fixed);
        let lines = kids(&tree, by_id(&tree, &doc, "p"));
        let text = |l: &&LayoutBox| -> String {
            let runs = kids(&tree, l).into_iter();
            runs.map(|r| r.text.clone().unwrap()).collect()
        };
        assert_eq!(lines.iter().map(text).collect::<Vec<_>>(), want, "{html}");
    }
}

#[test]
fn anonymous_block_inherits_text_align() {
    let (doc, t) = build(
        "<div id='d'>aaa<p>b</p></div>",
        "body,p{margin:0} div{text-align:right}",
    );
    let tree = layout(&doc, &t, 100.0, &Fixed);
    let anon = kids(&tree, by_id(&tree, &doc, "d"))[0];
    assert_eq!(anon.kind, BoxKind::AnonymousBlock);
    let line = kids(&tree, anon)[0];
    assert_eq!(kids(&tree, line)[0].dimensions.content.x, 70.0);
}

#[test]
// For now they come after the lines and are at their top, and no line makes room for them.
fn what_is_out_of_the_flow_starts_at_the_line_it_is_met_on() {
    let html = "<u id=a></u>aaaa <u id=b></u><s id=c></s>bbbb <u id=d></u>cccc";
    let css = "body{margin:0;font-size:10px;line-height:10px} s{position:absolute}
        u{float:right;width:5px;height:3px}";
    let (doc, t) = build(
        &format!("<p id=p>{html}</p>"),
        &format!("p{{margin:0}} {css}"),
    );
    let tree = layout(&doc, &t, 25.0, &DefaultMeasurer);
    let y = ["a", "b", "c", "d"].map(|id| by_id(&tree, &doc, id).dimensions.content.y);
    assert_eq!(y, [0.0, 0.0, 0.0, 10.0]);
    // The lines are as high as without them.
    let p = by_id(&tree, &doc, "p");
    let levels: Vec<Level> = kids(&tree, p).iter().map(|b| b.level).collect();
    use Level::{Float, Inline, Positioned};
    assert_eq!(
        levels,
        [Inline, Inline, Inline, Float, Float, Positioned, Float]
    );
    assert_eq!(p.dimensions.content.height, 30.0);
}

#[test]
fn used_line_height_of_each_kind() {
    let lm = LineMetrics {
        ascent: 15.0,
        descent: 4.0,
        line_gap: 1.0,
    };
    let mut style = ComputedStyle::initial();
    assert_eq!(used_line_height(&style, &lm), 20.0);
    style.line_height = LineHeight::Number(1.5);
    assert_eq!(used_line_height(&style, &lm), 24.0);
    style.line_height = LineHeight::Px(7.0);
    assert_eq!(used_line_height(&style, &lm), 7.0);
}
