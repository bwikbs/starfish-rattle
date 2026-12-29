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
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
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
            x_height: 0.0,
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

/// The box tree of `html` in a paragraph this wide, with words of 10 px per char, 20 px lines at 16 px,
/// and the classes `L` and `R` (floats of 30 x 15), `I` (an inline-block of 20 x 20) and `A` (absolute).
fn lines_of(html: &str, css: &str, width: f32) -> (Document, BoxTree) {
    let all = ".L{float:left;width:30px;height:15px} .R{float:right;width:30px;height:15px}
        .I{display:inline-block;width:20px;height:20px} .A{position:absolute;width:5px;height:5px}
        body,p{margin:0} i,b{font-weight:normal}";
    let (doc, t) = build(&format!("<div id=p>{html}</div>"), &format!("{all} {css}"));
    let tree = layout(&doc, &t, width, &Fixed);
    (doc, tree)
}

/// What is in each line, as `y height: name@x..`. A name is that of a class if there is no text.
fn drawn(html: &str, css: &str, width: f32) -> Vec<String> {
    let (doc, tree) = lines_of(html, css, width);
    let name = |b: &LayoutBox| {
        let class = doc.get_attribute(b.style.node(), "class").unwrap_or("?");
        b.text.clone().unwrap_or(class.to_string())
    };
    let mut out = Vec::new();
    for line in kids(&tree, by_id(&tree, &doc, "p")) {
        let r = line.dimensions.content;
        if line.kind != BoxKind::LineBox {
            out.push(format!("{}@{},{}", name(line), r.x, r.y));
            continue;
        }
        let on_it = kids(&tree, line);
        let on_it = on_it.iter().map(|b| (b, b.dimensions.margin_box()));
        let on_it = on_it.map(|(b, m)| match b.level {
            Level::Inline => format!(" {}@{}", name(b), m.x),
            _ => format!(" {}@{},{}", name(b), m.x, m.y),
        });
        out.push(format!(
            "{} {}:{}",
            r.y,
            r.height,
            on_it.collect::<String>()
        ));
    }
    out
}

/// The expectations are what Chrome 159 does with the same boxes, but for the widths of the words.
fn check_lines(cases: &[(&str, &[&str])]) {
    for (html, want) in cases {
        assert_eq!(drawn(html, "", 200.0), *want, "{html}");
    }
}

#[test]
fn a_float_goes_beside_the_line_it_is_met_on_if_it_fits() {
    check_lines(&[
        // The line starts beside it, and so do the next ones as far as it reaches.
        (
            "aaaaaaaaaa <u class=L></u>bbbbbbbb c",
            &["0 20: aaaaaaaaaa@30 L@0,0", "20 20: bbbbbbbb@0 c@90"],
        ),
        (
            "aaaaa <u class=R></u>bbbbb",
            &["0 20: aaaaa@0 R@170,0 bbbbb@60"],
        ),
        (
            "<u class=L style=height:21px></u>a<br>b<br>c",
            &["0 20: L@0,0 a@30", "20 20: b@30", "40 20: c@0"],
        ),
        // The space before it needs no room, and with too little it goes below.
        (
            "aaaaaaaaaaaaaaaaa <u class=L></u>b",
            &["0 20: aaaaaaaaaaaaaaaaa@30 L@0,0", "20 20: b@0"],
        ),
        (
            "aaaaaaaaaaaaaaaaaa <u class=L></u>b",
            &["0 20: aaaaaaaaaaaaaaaaaa@0 L@0,20 b@190"],
        ),
        // None goes above an earlier one, not even with room there.
        (
            "aaaaaaaaaaaaaaaaaa <u class=L></u><u class=R style=width:9px></u><br>b",
            &["0 20: aaaaaaaaaaaaaaaaaa@0 L@0,20 R@191,20", "20 20: b@30"],
        ),
        (
            "a <u class=L></u><u class=L style=clear:left></u>b",
            &["0 20: a@30 L@0,0 L@0,20 b@50"],
        ),
        // At the start of a line it is placed first, however wide.
        (
            "a<br><u class=L style=width:150px></u><u class=L style=width:90px></u>b",
            &["0 20: a@0", "20 20: L@0,20 L@0,35 b@150"],
        ),
        (
            "<u class=L style=width:150px></u><u class=L style=width:90px></u>a <u class=R style=width:5px></u>",
            &["0 20: L@0,0 L@0,15 a@150 R@195,20"],
        ),
        // After the last line.
        ("a<br><u class=L></u>", &["0 20: a@0", "L@0,20"]),
    ]);
}

#[test]
fn a_float_fits_with_the_ends_of_the_inline_boxes_around_it() {
    check_lines(&[
        (
            "<i style='padding:0 6px'><u class=L style=width:188px></u></i>",
            &["0 20: L@0,0"],
        ),
        (
            "<i style='padding:0 6px'><u class=L style=width:189px></u></i>",
            &["0 20: L@0,20"],
        ),
        (
            "<i style=padding-right:6px>aaa<u class=L style=width:164px></u></i>",
            &["0 20: aaa@164 L@0,0"],
        ),
        (
            "<i style=padding-right:6px>aaa<u class=L style=width:165px></u></i>",
            &["0 20: aaa@0 L@0,20"],
        ),
    ]);
}

#[test]
fn a_float_in_the_middle_of_a_word_stays_with_it() {
    check_lines(&[
        (
            "aaaaaaaaaa bbbb<u class=L></u>cccccc",
            &["0 20: aaaaaaaaaa@0", "20 20: bbbb@30 L@0,20 cccccc@70"],
        ),
        // Even if the word would fit without it.
        (
            "aaaaaaaaaa bbbb<u class=L></u>cccc",
            &["0 20: aaaaaaaaaa@0", "20 20: bbbb@30 L@0,20 cccc@70"],
        ),
        (
            "aaaaaaaaaa bb<u class=L></u>cc",
            &["0 20: aaaaaaaaaa@30 bb@140 L@0,0 cc@160"],
        ),
        // In an inline box that ends before the word, the float is not part of that.
        (
            "aaaaaaaaaa <i><u class=L></u></i>bbbbbbb",
            &["0 20: aaaaaaaaaa@30 L@0,0", "20 20: bbbbbbb@0"],
        ),
        (
            "aaaaaaaaaa <i><u class=L></u>bbbbbbb</i>",
            &["0 20: aaaaaaaaaa@0", "20 20: L@0,20 bbbbbbb@30"],
        ),
        // It ends the line if it fits only without the space there.
        (
            "aaaaaaaaaa <i><u class=L style=width:95px></u>b</i>",
            &["0 20: aaaaaaaaaa@95 L@0,0", "20 20: b@0"],
        ),
        (
            "aaaaaaaaaa <i><u class=L></u><u class=R style=width:65px></u><s class=A></s>b</i>",
            &["0 20: aaaaaaaaaa@30 L@0,0 R@135,0", "20 20: A@0,20 b@0"],
        ),
        (
            "aaaaaaaaaa <i><u class=L style=width:90px></u>b</i>",
            &["0 20: aaaaaaaaaa@0", "20 20: L@0,20 b@90"],
        ),
        // That space has to be in the same text as the word before it.
        (
            "<b>aaaaaaaaaa</b> <i><u class=L style=width:95px></u>b</i>",
            &["0 20: aaaaaaaaaa@0", "20 20: L@0,20 b@95"],
        ),
        (
            "<b><i>aaaaaaaaaa</i> </b><i><u class=L style=width:95px></u>b</i>",
            &["0 20: aaaaaaaaaa@0", "20 20: L@0,20 b@95"],
        ),
        (
            "aaaaaaaaaa<b></b> <i><u class=L style=width:95px></u>b</i>",
            &["0 20: aaaaaaaaaa@0", "20 20: L@0,20 b@95"],
        ),
        (
            "<b>aaaaaaaaaa</b> <i><u class=R style=width:95px></u>b</i>",
            &["0 20: aaaaaaaaaa@0", "20 20: R@105,20 b@0"],
        ),
        (
            "<b>aaaaaaaaaa </b><i><u class=L style=width:95px></u>b</i>",
            &["0 20: aaaaaaaaaa@95 L@0,0", "20 20: b@0"],
        ),
        // One without a height takes no room.
        (
            "aaaaaaaaaa b<u class=L style=height:0></u>bbbbbbb",
            &["0 20: aaaaaaaaaa@0 b@110 L@0,0 bbbbbbb@120"],
        ),
    ]);
}

#[test]
fn a_line_without_room_beside_a_float_goes_below_it() {
    check_lines(&[
        (
            "<u class=L style=width:150px></u>aaaaaa bb",
            &["15 20: L@0,0 aaaaaa@0 bb@70"],
        ),
        // With the float inside the inline box, too.
        (
            "<i><u class=L style=width:150px></u>aaaaaa</i>",
            &["15 20: L@0,0 aaaaaa@0"],
        ),
        // A step at a time.
        (
            "<u class=L style=width:150px></u><u class=R style=width:40px;height:30px></u>aaaaaa",
            &["15 20: L@0,0 R@160,0 aaaaaa@0"],
        ),
        // Without a float in the way a word that is too long stays.
        (
            "<u class=L style=width:0></u>aaaaaaaaaaaaaaaaaaaaaa b",
            &["0 20: L@0,0 aaaaaaaaaaaaaaaaaaaaaa@0", "20 20: b@0"],
        ),
        // What a line keeps clear of is all that is at its own height, not at that of a small one.
        (
            "<u class=L style=width:9px;height:22px></u><u class=L style=clear:left;width:150px;height:50px></u>\
             <i style=line-height:30px>aa</i> b",
            &["0 30: L@0,0 L@0,22 aa@150 b@180"],
        ),
        (
            "<u class=L style=width:9px;height:22px></u><u class=L style=clear:left;width:190px;height:50px></u>\
             <i style=line-height:30px>aa</i>",
            &["72 30: L@0,0 L@0,22 aa@0"],
        ),
    ]);
}

/// The second float begins at 22 px, which only a line of 30 px reaches.
#[test]
fn a_high_word_or_empty_box_narrows_the_band_of_its_line() {
    let floats = "<u class=R style=width:9px;height:22px></u>\
        <u class=R style=clear:right;width:150px;height:50px></u>";
    let css = "div{text-align:right} i{line-height:30px}";
    let of = |html: &str| {
        let lines = drawn(&format!("{floats}{html}"), css, 200.0);
        lines.join("|").replace("R@191,0 R@50,22 ", "")
    };
    assert_eq!(of("a b"), "0 20: a@161 b@181");
    assert_eq!(of("a <i>b</i>"), "0 30: a@20 b@40");
    assert_eq!(of("a <q class=I style=height:26px></q>"), "0 30: a@10 I@30");
    assert_eq!(of("a<i></i>"), "0 30: a@40");
    assert_eq!(of("a <i>bbbb</i>"), "0 20: a@181|20 30: bbbb@10");
}

#[test]
fn a_br_ends_its_line() {
    check_lines(&[
        ("a<br>b", &["0 20: a@0", "20 20: b@0"]),
        ("a <br> b <br> ", &["0 20: a@0", "20 20: b@0"]),
        ("<br>", &["0 20:"]),
        ("<br><br>a", &["0 20:", "20 20:", "40 20: a@0"]),
        // It needs no room, has the line height of the box around it, and no font of its own.
        ("<u class=L style=width:200px></u><br>", &["0 20: L@0,0"]),
        (
            "a<i style=line-height:50px><br></i>b",
            &["0 50: a@0", "50 20: b@0"],
        ),
        ("<br style=line-height:50px>", &["0 20:"]),
        // The next line can go below floats; those that waited for the end of the line come first.
        (
            "<u class=L style=height:50px></u>a<br style=clear:left>b",
            &["0 20: L@0,0 a@30", "50 20: b@0"],
        ),
        (
            "<u class=L style=height:50px></u>a<br style=clear:right>b",
            &["0 20: L@0,0 a@30", "20 20: b@30"],
        ),
    ]);
    // Beside a float that is wider than the block nothing is left.
    let html = "<u class=L style=width:100px></u><p id=q style=width:50px><br>a</p>";
    let (doc, tree) = lines_of(html, "", 200.0);
    let lines = kids(&tree, by_id(&tree, &doc, "q"));
    let r = |i: usize| lines[i].dimensions.content;
    assert_eq!((r(0).y, r(0).width, r(1).y, r(1).x), (0.0, 0.0, 20.0, 0.0));
    let height = |html: &str| {
        let (doc, tree) = lines_of(html, "", 200.0);
        by_id(&tree, &doc, "p").dimensions.content.height
    };
    assert_eq!(height("a<br>b<br>"), 40.0);
    assert_eq!(
        height("<u class=L style=height:50px></u>a<br style=clear:left>"),
        50.0
    );
}

#[test]
fn a_static_position_is_where_the_box_was_met() {
    check_lines(&[
        ("a <s class=A></s>b", &["0 20: a@0 A@20,0 b@20"]),
        ("a<s class=A></s> b", &["0 20: a@0 A@10,0 b@20"]),
        // The space before it goes at the end of a line.
        ("a <s class=A></s>", &["0 20: a@0 A@10,0"]),
        ("a <s class=A></s><br>", &["0 20: a@0 A@10,0"]),
        (
            "aaaaaaaaaaaa <s class=A></s>bbbbbbbbbbbb",
            &["0 20: aaaaaaaaaaaa@0 A@120,0", "20 20: bbbbbbbbbbbb@0"],
        ),
        (
            "aaaaaaaaaaaa <i><s class=A></s>bbbbbbbbbbbb</i>",
            &["0 20: aaaaaaaaaaaa@0", "20 20: A@0,20 bbbbbbbbbbbb@0"],
        ),
        (
            "aaaaaaaaaaaaaaaaaaaaaaa <s class=A></s>",
            &["0 20: aaaaaaaaaaaaaaaaaaaaaaa@0", "A@0,20"],
        ),
        ("a<br><s class=A></s>", &["0 20: a@0", "A@0,20"]),
        // With what is around it, also if that ends before the next word.
        (
            "<i>aaaaaaaaaaaaaaaaaaaaaaa <s class=A></s></i> b",
            &["0 20: aaaaaaaaaaaaaaaaaaaaaaa@0", "20 20: A@0,20 b@0"],
        ),
        (
            "aaaaaaaaaaaaaaaaaaaaaaa <i style=padding-left:7px><s class=A></s></i> b",
            &["0 20: aaaaaaaaaaaaaaaaaaaaaaa@0", "20 20: A@7,20 b@7"],
        ),
        // A block is on a line of its own.
        ("a <div class=A></div>b", &["0 20: a@0 A@0,20 b@20"]),
        ("<div class=A></div>b", &["0 20: A@0,0 b@0"]),
        ("a<br><div class=A></div>", &["0 20: a@0", "A@0,20"]),
    ]);
    // `text-align` moves it as the words.
    let css = "div{text-align:right}";
    assert_eq!(
        drawn("a <s class=A></s>b", css, 200.0),
        ["0 20: a@170 A@190,0 b@190"]
    );
    assert_eq!(
        drawn("<u class=R></u>a <s class=A></s>", css, 200.0),
        ["0 20: R@170,0 a@160 A@170,0"]
    );
}

/// An inline box is on a line from its start on, be it only with a space at the end of the line.
#[test]
fn the_start_of_an_inline_box_counts_for_the_height_of_its_line() {
    let css = "i{line-height:50px} b{line-height:80px}";
    for (html, want) in [
        // `x<span> word</span>`: the space inside is on the first line.
        ("aaaaaaaaaa<i> bbbbbbbbbb</i>", [50.0, 50.0]),
        ("aaaaaaaaaa<i><b> bbbbbbbbbb</b></i>", [80.0, 80.0]),
        ("aaaaaaaaaa<i> <b>bbbbbbbbbb</b></i>", [50.0, 80.0]),
        ("aaaaaaaaaa <i>bbbbbbbbbb</i>", [20.0, 50.0]),
        // Also with no more than a float in it on that line.
        ("a<i>b<br><u class=L></u></i>c", [50.0, 50.0]),
        ("a<i>b<br></i>c", [50.0, 20.0]),
        // An empty one stays with what is before it.
        ("aaaaaaaaaa<i></i> bbbbbbbbbb", [50.0, 20.0]),
        ("aaaaaaaaaa <i></i>bbbbbbbbbb", [50.0, 20.0]),
        ("aaaaaaaaaa <i><b></b>bbbbbbbbbb</i>", [20.0, 80.0]),
        (
            "aaaaaaaaaa <u class=L style=width:1px></u>bbbbbbbb<i></i>b",
            [20.0, 50.0],
        ),
    ] {
        let (doc, tree) = lines_of(html, css, 200.0);
        let lines = kids(&tree, by_id(&tree, &doc, "p"));
        let heights: Vec<f32> = lines.iter().map(|l| l.dimensions.content.height).collect();
        assert_eq!(heights, want, "{html}");
    }
    // On its own it makes no line, nor after a `<br>`.
    assert_eq!(drawn("<i></i>", css, 200.0), [""; 0]);
    assert_eq!(drawn("a<br><i></i>", css, 200.0), ["0 20: a@0"]);
}

#[test]
fn all_inline_boxes_around_a_word_count_for_its_line() {
    let css = "i{line-height:50px} b{font-size:32px;line-height:10px} p{line-height:20px}";
    // 32 - 15 px above the baseline, and none below; the line has 16 and 4 of its own.
    assert_eq!(drawn("<b>a</b>", css, 200.0), ["0 21: a@0"]);
    assert_eq!(drawn("<i><b>a</b></i>", css, 200.0), ["0 50: a@0"]);
    // Also in the parts of one that a block splits, and in the block, which inherits it.
    let (doc, tree) = lines_of("<i>a<p>b</p><b>c</b></i>d", css, 200.0);
    let blocks = kids(&tree, by_id(&tree, &doc, "p"));
    let heights: Vec<f32> = blocks.iter().map(|b| b.dimensions.content.height).collect();
    assert_eq!(heights, [50.0, 20.0, 50.0]);
    // And around an atomic box.
    assert_eq!(drawn("<i><q class=I></q></i>", css, 200.0), ["0 50: I@0"]);
}

#[test]
fn a_relative_inline_box_takes_what_is_in_it_along() {
    let css = "i{position:relative;left:3px;top:7px} b{position:relative;right:10%}";
    let html = "a<i>b<b>c<q class=I></q></b><u class=L></u><s class=A></s></i>d";
    let (doc, tree) = lines_of(html, css, 200.0);
    let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
    let at = |b: &LayoutBox| (b.dimensions.content.x, b.dimensions.content.y);
    // `<i>` has a box of its own, as `<s>` goes by it.
    let places = |tree: &BoxTree, line: &LayoutBox| -> Vec<(f32, f32)> {
        let boxes = kids(tree, line).into_iter();
        boxes.filter(|b| b.kind != BoxKind::InlineBox).map(at).collect()
    };
    let got = places(&tree, line);
    // The float is at 0, and the box on the baseline at 20, 4 px below which the line ends.
    let want = [
        (30.0, 4.0),
        (43.0, 11.0),
        (33.0, 11.0),
        (43.0, 7.0),
        (3.0, 7.0),
        (83.0, 7.0),
        (80.0, 4.0),
    ];
    assert_eq!(got, want);
    // It moves nothing outside, and the line is as high as without.
    assert_eq!(line.dimensions.content.height, 24.0);
    // The offsets of an atomic box and of a float add to those.
    let css = format!("{css} q,u{{position:relative;top:1px}}");
    let (doc, tree) = lines_of(html, &css, 200.0);
    let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
    let got = places(&tree, line);
    assert_eq!([got[3], got[4]], [(43.0, 8.0), (3.0, 8.0)]);
}

/// The sizes are those of Chrome 159.
#[test]
fn an_inline_control_has_a_size() {
    let size = |html: &str, css: &str| {
        let (doc, t) = build(&format!("<p>{html}</p>"), &format!("p {{ font-size: 16px }} #c {{ all: unset; {css} }}"));
        let boxes = layout(&doc, &t, 800.0, &Fixed);
        let b = by_id(&boxes, &doc, "c").dimensions.border_box();
        (b.width, b.height)
    };
    let button = "<button id=c>ab</button>";
    assert_eq!(size(button, "width: 32px; height: 32px"), (32.0, 32.0));
    // One line of 20 px.
    assert_eq!(size(button, "padding: 6px 12px"), (44.0, 32.0));
    for html in ["<input id=c>", "<select id=c></select>", "<textarea id=c></textarea>"] {
        assert_eq!(size(html, "width: 100px; height: 20px"), (100.0, 20.0), "{html}");
    }
}

#[test]
fn the_baseline_of_an_atomic_box() {
    // Text is 16 px above the baseline and 4 below.
    let css =
        "q{display:inline-block;width:20px;margin:3px 0 5px;padding-top:2px} div{line-height:20px}
        .f{display:inline-flex} .h{height:9px}";
    for (html, y, line) in [
        // On the baseline with its last line, whatever its height.
        ("a<q>b</q>", 5.0, (21.0, 30.0)),
        ("a<q>b<br>c</q>", 25.0, (41.0, 50.0)),
        ("a<q class=h>b<br>c</q>", 25.0, (41.0, 45.0)),
        // A flex container has the first one.
        ("a<q class=f>b<br>c</q>", 5.0, (21.0, 50.0)),
        // And without a line it is the bottom edge.
        ("a<q></q>", 0.0, (16.0, 20.0)),
        ("a<q class=h></q>", 3.0, (19.0, 23.0)),
    ] {
        let (doc, tree) = lines_of(html, css, 200.0);
        let l = kids(&tree, by_id(&tree, &doc, "p"))[0];
        assert_eq!((l.baseline, l.dimensions.content.height), line, "{html}");
        assert_eq!(kids(&tree, l)[0].dimensions.content.y, y, "{html}");
    }
}

/// `trail` and `trail_decorations` of each text.
#[test]
fn the_space_after_a_word_belongs_to_the_decorations_around_it() {
    let css =
        "i{text-decoration:underline} b{text-decoration:line-through} s{text-decoration:overline}";
    for (html, want) in [
        ("a b", vec![(10.0, 0), (0.0, 0)]),
        ("<i>a b</i> c", vec![(10.0, 1), (10.0, 0), (0.0, 0)]),
        ("<i>a </i>b", vec![(10.0, 1), (0.0, 0)]),
        (
            "<i>a <b>b c</b> d</i>",
            vec![(10.0, 1), (10.0, 2), (10.0, 1), (0.0, 0)],
        ),
        ("<i>a<b> b</b></i>", vec![(10.0, 1), (0.0, 0)]),
        // Those of the space count only as far as they are those of the word.
        ("<i>a</i><b> b</b>", vec![(10.0, 0), (0.0, 0)]),
        ("<b><i>a</i></b><s><i> b</i></s>", vec![(10.0, 0), (0.0, 0)]),
        // Up to an atomic box, too, but not up to the end of the line, nor without a space.
        ("<i>a <q class=I></q></i>", vec![(10.0, 1)]),
        ("<i>a <br>b<u class=L></u>c </i>", vec![(0.0, 0); 3]),
        ("<i>aaaaaaaaaaaaaaaaa b</i>", vec![(0.0, 0); 2]),
    ] {
        let (_, tree) = lines_of(html, css, 180.0);
        let texts = tree.preorder().into_iter().map(|b| tree.get(b));
        let texts = texts.filter(|b| b.kind == BoxKind::TextRun);
        let trails: Vec<(f32, usize)> = texts.map(|b| (b.trail, b.trail_decorations)).collect();
        assert_eq!(trails, want, "{html}");
    }
}

#[test]
fn inline_block_occupies_its_size_on_a_line() {
    let css = "#s{display:inline-block;width:100px;height:50px}";
    let (doc, tree) = lines_of("<span id=s>x</span>", css, 800.0);
    let r = by_id(&tree, &doc, "s").dimensions.margin_box();
    assert_eq!((r.width, r.height), (100.0, 50.0));
    let line = kids(&tree, by_id(&tree, &doc, "p"))[0];
    assert!(line.dimensions.content.height >= 50.0);
}

#[test]
fn two_inline_blocks_side_by_side_then_wrap() {
    let css = ".i{display:inline-block;width:100px;height:20px}";
    let html = "<span class=i></span><span class=i></span><span class=i></span>";
    let (_, tree) = lines_of(html, css, 250.0);
    let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
    let boxes = boxes.filter(|b| b.kind == BoxKind::InlineBlock);
    let at: Vec<(f32, f32)> = boxes
        .map(|b| (b.dimensions.margin_box().x, b.dimensions.margin_box().y))
        .collect();
    assert_eq!(at, [(0.0, 0.0), (100.0, 0.0), (0.0, 24.0)]);
}

#[test]
fn inline_block_wraps_when_exceeding_container() {
    let css = ".i{display:inline-block;width:100px;height:20px}";
    assert_eq!(drawn("<span class=i>x</span>", css, 80.0), ["0 20: i@0"]);
    assert_eq!(
        drawn("a<span class=i>x</span>b", css, 80.0),
        ["0 20: a@0", "20 20: i@0", "40 20: b@0"]
    );
}

fn markers(tree: &BoxTree) -> Vec<&LayoutBox> {
    let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
    boxes.filter(|b| b.kind == BoxKind::Marker).collect()
}

fn marker_texts(tree: &BoxTree) -> Vec<&str> {
    markers(tree)
        .iter()
        .map(|m| m.text.as_deref().unwrap())
        .collect()
}

#[test]
fn ul_li_produces_disc_markers() {
    let (_, tree) = lines_of("<ul><li>a</li><li>b</li></ul>", "", 400.0);
    assert_eq!(marker_texts(&tree), ["\u{2022}"; 2]);
}

#[test]
fn marker_positioned_left_of_content() {
    let css = "ul,ol{margin:0;padding:0 0 0 40px} li{line-height:30px}";
    let html = "<ul><li id=a>a</li></ul><ol><li id=b>a</li></ol><ul><li id=c></li></ul>\
        <u class=L style=height:99px></u><ul><li id=d>a</li></ul>";
    let (doc, tree) = lines_of(html, css, 400.0);
    let at = |id: &str| {
        let line = kids(&tree, by_id(&tree, &doc, id))[0];
        let marker = tree.get(line.children[0]);
        assert_eq!(marker.kind, BoxKind::Marker);
        let r = marker.dimensions.content;
        (
            line.dimensions.content.x,
            r.x,
            r.y - line.dimensions.content.y,
            r.width,
            r.height,
        )
    };
    // 16 px above the baseline: 10 + 7 px left of the line. A number has a space after it.
    assert_eq!(at("a"), (40.0, 23.0, 5.0, 5.0, 20.0));
    assert_eq!(at("b"), (40.0, 10.0, 5.0, 20.0, 20.0));
    // An empty item has a line, too, and a float moves the marker with the line.
    assert_eq!(at("c"), (40.0, 23.0, 5.0, 5.0, 20.0));
    assert_eq!(at("d").0 - at("d").1, 17.0);
}

/// All with the marker at `x` of `li`, which starts at 40, as in Chrome.
#[test]
fn a_marker_hangs_at_the_border_box_of_its_item() {
    let css = "ul{margin:0;padding:0 0 0 40px} div,p{margin:0} .w{width:60px}";
    for (html, x) in [
        ("<ul><li>x</ul>", 23.0),
        ("<ul><li style=padding-left:9px>x</ul>", 23.0),
        ("<ul><li style='padding-left:9px'></ul>", 23.0),
        (
            "<ul><li style='margin-left:11px;border:4px solid red'>x</ul>",
            34.0,
        ),
        ("<ul><li style=text-align:center>x</ul>", 23.0),
        // With the line in a block of the item,
        (
            "<ul><li><p style='margin-left:13px;padding:5px'>x</ul>",
            23.0,
        ),
        (
            "<ul><li style=padding-left:5px><div style=padding:9px><p style=margin-left:-7px>x</ul>",
            23.0,
        ),
        ("<ul><li><p style='width:50px;margin:0 auto'>x</ul>", 23.0),
        ("<ul><li style=padding-left:9px>x<p>y</ul>", 23.0),
        // also with percentages: of 160, 144 and so on.
        (
            "<ul><li style=padding-left:10%><div style='margin-left:5%;padding-left:10%'><p style=margin-left:9px>x</ul>",
            23.0,
        ),
        // That a block in it is relative does not count.
        (
            "<ul><li><div style=position:relative;left:8px><p style=position:relative;left:5%>x</ul>",
            23.0,
        ),
        ("<ul><li style=position:relative;left:8px>x</ul>", 31.0),
        // Floats in the item do not move it,
        ("<ul><li><u class=L></u>x</ul>", 23.0),
        ("<ul><li><u class=L></u><p>x</ul>", 23.0),
        ("<ul><li><div><u class=L></u></div><p>x</ul>", 23.0),
        (
            "<ul><li><u class='L w' style=width:140px></u>xxxxx</ul>",
            23.0,
        ),
        // and those before it do, as far as they are in its content box.
        ("<u class='L w'></u><ul><li>x</ul>", 43.0),
        ("<u class='L w'></u><ul><li><u class=L></u>x</ul>", 43.0),
        (
            "<u class='L w'></u><ul><li style=padding-left:9px>x</ul>",
            34.0,
        ),
        (
            "<u class='L w'></u><ul><li><p style=padding-left:29px>x</ul>",
            43.0,
        ),
        (
            "<u class='L w'></u><ul><li style=padding-left:30px>x</ul>",
            23.0,
        ),
        (
            "<u class='L w' style=height:12px></u><ul><li><p style=padding-top:12px>x</ul>",
            23.0,
        ),
        ("<u class='R w'></u><ul><li>x</ul>", 23.0),
    ] {
        let (_, tree) = lines_of(html, css, 200.0);
        let marker = markers(&tree)[0].dimensions.content;
        assert!((marker.x - x).abs() < 0.01, "{html}: {}", marker.x);
    }
    // Nor does a relative block move it down.
    let y = |html: &str| {
        markers(&lines_of(html, css, 200.0).1)[0]
            .dimensions
            .content
            .y
    };
    assert_eq!(y("<ul><li><p style=position:relative;top:9px>x</ul>"), 0.0);
    // Each of a nested list goes by its own item.
    let html = "<ul><li style=padding-left:20px>x<ul><li style=padding-left:7px>y</ul></ul>";
    let (_, tree) = lines_of(html, css, 200.0);
    let x: Vec<f32> = markers(&tree)
        .iter()
        .map(|m| m.dimensions.content.x)
        .collect();
    assert_eq!(x, [23.0, 40.0 + 20.0 + 23.0]);
}

#[test]
fn ol_produces_decimal_markers() {
    let (_, tree) = lines_of("<ol><li>x</li><li>y</li><li>z</li></ol>", "", 400.0);
    assert_eq!(marker_texts(&tree), ["1.", "2.", "3."]);
}

#[test]
fn list_style_none_hides_marker() {
    let (_, tree) = lines_of("<ul><li>a</li></ul>", "ul{list-style-type:none}", 400.0);
    assert!(markers(&tree).is_empty());
}

#[test]
fn nested_ol_numbers_restart_per_list() {
    let html = "<ol><li>a<ol><li>x</li><li>y</li></ol></li><li>b</li></ol>";
    let (_, tree) = lines_of(html, "", 400.0);
    // 1a56606 gave `a` no marker, as there is a block in its item.
    assert_eq!(marker_texts(&tree), ["1.", "1.", "2.", "2."]);
}

#[test]
// The other way round than in 1a56606: such an item has a marker, on the line of the block.
fn li_with_block_child_has_no_marker() {
    let css = "ul{margin:0;padding:0}";
    let (doc, tree) = lines_of("<ul><li id=l><p id=q>x</p></li></ul>", css, 400.0);
    assert_eq!(markers(&tree).len(), 1);
    let (l, q) = (by_id(&tree, &doc, "l"), by_id(&tree, &doc, "q"));
    assert_eq!(q.dimensions.content.y, l.dimensions.content.y);
    assert_eq!(q.dimensions.content.height, 20.0);
}

#[test]
fn text_align_center_shifts_text_and_inline_block_equally() {
    let css = "div{text-align:center} q{display:inline-block;width:40px;height:20px}";
    // 60 px of 200 are used.
    assert_eq!(
        drawn("aa<q class=s>b</q>", css, 200.0),
        ["0 20: aa@70 s@90"]
    );
}

#[test]
fn left_float_shortens_following_lines() {
    let css = "p{font-size:10px;line-height:20px} #f{float:left;width:100px;height:40px}";
    let html =
        "<div id=f>x</div><p id=q>aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa aa</p>";
    let (doc, tree) = lines_of(html, css, 300.0);
    let lines = kids(&tree, by_id(&tree, &doc, "q"));
    let band = |l: &&LayoutBox| (l.dimensions.content.x, l.dimensions.content.width);
    let bands: Vec<(f32, f32)> = lines.iter().map(band).collect();
    assert_eq!(bands, [(100.0, 200.0), (100.0, 200.0), (0.0, 300.0)]);
}

#[test]
fn right_float_reduces_line_end() {
    let css = "p{font-size:10px;line-height:20px} #f{float:right;width:80px;height:40px}";
    let (doc, tree) = lines_of("<div id=f>x</div><p id=q>aa aa aa aa aa aa</p>", css, 300.0);
    let f = by_id(&tree, &doc, "f").dimensions.margin_box();
    assert_eq!(f.x + f.width, 300.0);
    let line = kids(&tree, by_id(&tree, &doc, "q"))[0].dimensions.content;
    assert_eq!((line.x, line.width), (0.0, 220.0));
}

/// starfish-rs lays a float beside text out twice, which takes more than 20 s at 24 levels.
#[test]
fn deep_floats_and_long_text_take_little_time() {
    let start = std::time::Instant::now();
    let deep = |css: &str| {
        let html = format!("<body>{}x", "<div>x <b>y</b> ".repeat(500));
        let (doc, t) = build(&html, &format!("body{{margin:0}} div{{{css}}}"));
        let tree = layout(&doc, &t, 800.0, &Fixed);
        assert!(tree.page_height() >= 20.0);
    };
    deep("float:left");
    deep("float:left;width:90%");
    deep("display:inline-block;width:90%");
    // Many inline boxes, one after the other and in each other, and floats in one long line.
    let (_, tree) = lines_of(&"<b>x</b> ".repeat(20_000), "", 800.0);
    assert!(tree.len() > 40_000);
    let spans = format!("{}{}", "<b>".repeat(500), "x <i></i>".repeat(20_000));
    assert!(lines_of(&spans, "", 800.0).1.len() > 40_000);
    let floats = "x<u class=L></u>".repeat(1_000);
    assert!(lines_of(&floats, "", 800.0).1.len() > 2_000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

#[test]
fn used_line_height_of_each_kind() {
    let lm = LineMetrics {
        ascent: 15.0,
        descent: 4.0,
        line_gap: 1.0,
        x_height: 8.0,
    };
    let mut style = ComputedStyle::initial();
    assert_eq!(used_line_height(&style, &lm), 20.0);
    style.line_height = LineHeight::Number(1.5);
    assert_eq!(used_line_height(&style, &lm), 24.0);
    style.line_height = LineHeight::Px(7.0);
    assert_eq!(used_line_height(&style, &lm), 7.0);
    // A length takes the nearest 1/64 px, and a multiple is cut (as measured in Chrome).
    style.line_height = LineHeight::Px(17.03);
    assert_eq!(used_line_height(&style, &lm), 1090.0 / 64.0);
    (style.line_height, style.font_size) = (LineHeight::Number(1.333), 16.0);
    assert_eq!(used_line_height(&style, &lm), 1364.0 / 64.0);
}

/// The numbers are those of Chrome.
#[test]
fn a_first_line_makes_room_for_its_marker() {
    // Tops and heights of the item and of what is in it, and the top of what follows.
    for (li, inside, want) in [
        (
            "line-height:40px",
            "<p>x</p><p>y</p>",
            vec![(0, 50), (10, 20), (30, 20), (50, 20)],
        ),
        (
            "line-height:40px",
            "<div><p>x</p></div>",
            vec![(0, 30), (10, 20), (10, 20), (30, 20)],
        ),
        (
            "line-height:40px",
            "<p style='margin:7px 0;padding-top:4px'>x</p>",
            vec![(7, 30), (13, 24), (44, 20)],
        ),
        // One that is high enough, and an item without a marker.
        (
            "",
            "<p style='line-height:40px'>x</p>",
            vec![(0, 40), (0, 40), (40, 20)],
        ),
        (
            "line-height:40px;list-style:none",
            "<p>x</p>",
            vec![(0, 20), (0, 20), (20, 20)],
        ),
        // It is measured so, too.
        (
            "line-height:40px;display:block",
            "<p>x</p><div style='display:flex'><ul><li style='line-height:40px'><p>y</p></li></ul></div>",
            vec![
                (0, 60),
                (10, 20),
                (30, 30),
                (30, 30),
                (30, 30),
                (40, 20),
                (60, 20),
            ],
        ),
    ] {
        let html = format!("<ul><li style='{li}'>{inside}</li></ul><div>z</div>");
        let css = "body,ul,p{margin:0} div,p{line-height:20px}";
        let (doc, styled) = build(&html, css);
        let tree = layout(&doc, &styled, 400.0, &Fixed);
        let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
        let blocks = boxes.filter(|b| b.kind == BoxKind::BlockContainer);
        let got: Vec<(i32, i32)> = blocks
            .map(|b| b.dimensions.border_box())
            .map(|r| (r.y as i32, r.height as i32))
            .skip(3)
            .collect();
        assert_eq!(got, want, "{li} {inside}");
        // The marker is on the baseline of the line: the fonts are the same.
        let boxes = tree.preorder().into_iter().map(|b| tree.get(b));
        for line in boxes.filter(|b| b.kind == BoxKind::LineBox) {
            let words = kids(&tree, line);
            assert!(
                words
                    .iter()
                    .all(|w| w.dimensions.content.y == words[0].dimensions.content.y)
            );
        }
    }
}

/// A char is 9.7890625 px wide, or 626.5 of 1/64 px.
struct Odd;
impl TextMeasurer for Odd {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        text.chars().count() as f32 * 626.5 / 64.0
    }
    fn line_metrics(&self, _: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: 15.0,
            descent: 4.0,
            line_gap: 0.0,
            x_height: 8.0,
        }
    }
}

/// Each text on a line takes whole 1/64 px, rounded up, with the spaces in it, as in Chrome.
#[test]
fn texts_take_whole_64ths() {
    for (html, want) in [
        ("a", 627.0),
        ("a a", 1880.0),
        ("a a a", 3133.0),
        ("a <i>a</i>", 1253.0 + 627.0),
        ("a <i>a</i> a", 1253.0 + 627.0 + 1253.0),
        ("a<i> </i>a", 3.0 * 627.0),
        ("a<i> a</i>", 627.0 + 1253.0),
        // What is between two texts parts them, even if nothing is in it.
        ("a<i></i>a", 2.0 * 627.0),
        ("a<b></b>a", 2.0 * 627.0),
        ("a <b></b>a", 1253.0 + 627.0),
        ("a<br>a a", 1880.0),
    ] {
        let css = "body{margin:0} p{margin:0;float:left} b{float:left}";
        let (doc, styled) = build(&format!("<p id=p>{html}</p>"), css);
        let tree = layout(&doc, &styled, 300.0, &Odd);
        let p = by_id(&tree, &doc, "p");
        assert_eq!(p.dimensions.content.width * 64.0, want, "{html}");
        // And it has room for them.
        let lines = kids(&tree, p)
            .iter()
            .filter(|b| b.kind == BoxKind::LineBox)
            .count();
        assert_eq!(lines, 1 + html.matches("<br>").count(), "{html}");
    }
}

#[test]
fn boxes_on_a_line_are_on_whole_64ths() {
    let css =
        "body,p{margin:0} b{display:inline-block;width:10px} p{width:100px;text-align:center}";
    let (doc, styled) = build("<p>a<b id=b></b>a <b id=c></b></p>", css);
    let tree = layout(&doc, &styled, 300.0, &Odd);
    let [b, c] = ["b", "c"].map(|id| by_id(&tree, &doc, id).dimensions.content.x * 64.0);
    // The line is 627 + 640 + 1253 + 640 wide, so there is 3240 / 2 before it.
    assert_eq!([b, c], [1620.0 + 627.0, 1620.0 + 627.0 + 640.0 + 1253.0]);
}

/// The `InlineBox`es of the element `id`.
fn fragments<'a>(t: &'a BoxTree, doc: &Document, id: &str) -> Vec<&'a LayoutBox> {
    let boxes = t.preorder().into_iter().map(|b| t.get(b));
    let is_it = |b: &LayoutBox| doc.get_attribute(b.style.node(), "id") == Some(id);
    boxes
        .filter(|b| b.kind == BoxKind::InlineBox && is_it(b))
        .collect()
}

// From starfish-rs crates/layout/src/lib.rs @ 1a56606. The words are beside the box and not in it, and
// the metrics of `Fixed` are 10 + 2.5.
#[test]
fn inline_box_fragment_per_line_and_padding_takes_space() {
    let (doc, t) = build(
        "<html><body><p id='p'>aa <span id='s'>bb cc dd</span> ee</p></body></html>",
        "body{margin:0} p{margin:0;font-size:10px} \
         #s{padding:0 4px;border:1px solid red;background:#ff0}",
    );
    let root = layout(&doc, &t, 100.0, &Fixed);
    let lines = kids(&root, by_id(&root, &doc, "p"));
    assert_eq!(lines.len(), 2);
    let names = |line: &LayoutBox| -> Vec<String> {
        let boxes = kids(&root, line).into_iter();
        boxes
            .map(|b| b.text.clone().unwrap_or("[".to_string()))
            .collect()
    };
    assert_eq!(names(lines[0]), ["aa", "[", "bb", "cc"]);
    assert_eq!(names(lines[1]), ["[", "dd", "ee"]);
    let rect = |x: f32, y: f32, width: f32, height: f32| starfish_layout::Rect {
        x,
        y,
        width,
        height,
    };
    let boxes = fragments(&root, &doc, "s");
    // First fragment: left padding + border only (slice), around bb cc.
    assert_eq!(boxes[0].dimensions.border_box(), rect(30.0, -1.0, 55.0, 14.5));
    // Last fragment: right padding + border only, around dd.
    assert_eq!(boxes[1].dimensions.border_box(), rect(0.0, 11.5, 25.0, 14.5));
    assert_eq!([boxes[0].ends, boxes[1].ends], [[true, false], [false, true]]);
    assert!(boxes.iter().all(|b| b.children.is_empty()));
    // The right padding + border shift the next word; line height unchanged.
    assert_eq!(kids(&root, lines[1])[2].dimensions.content.x, 35.0);
    assert_eq!(lines[1].dimensions.content.y, 12.5);
}

// From starfish-rs crates/layout/src/boxtree.rs @ 1a56606, with a line of an element that only goes through.
#[test]
fn split_inline_has_start_edge_first_and_end_edge_last() {
    let (doc, t) = build(
        "<body><b id=b><span id=s>aa<div>bb</div>mm<div>dd</div>cc</span>ee</b>",
        "body{margin:0} #s{padding:0 4px;background:#ff0} #b{background:red}",
    );
    let root = layout(&doc, &t, 400.0, &Fixed);
    let ends = |id: &str| -> Vec<(f32, f32, [bool; 2])> {
        let boxes = fragments(&root, &doc, id).into_iter();
        boxes
            .map(|f| {
                (
                    f.dimensions.border_box().width,
                    f.dimensions.content.x,
                    f.ends,
                )
            })
            .collect()
    };
    assert_eq!(
        ends("s"),
        [
            (24.0, 4.0, [true, false]),
            (20.0, 0.0, [false, false]),
            (24.0, 0.0, [false, true]),
        ]
    );
    assert_eq!(
        ends("b"),
        [
            (24.0, 0.0, [true, false]),
            (20.0, 0.0, [false, false]),
            (44.0, 0.0, [false, true]),
        ]
    );
}

/// Where the parts of `#s` are, as `[left right]` of the border box in each line, without the brackets of
/// the ends that are not there.
#[test]
fn parts_of_an_inline_box_go_from_its_start_to_its_end() {
    let css = "body,p{margin:0} p{width:100px;font-size:10px} .e{padding:0 4px} .f{float:left;width:30px;height:5px}
        b{background:red} .r{text-align:right} .c{text-align:center} .i{text-indent:20px} .w{white-space:pre-wrap}
        .k{display:inline-block;width:20px} .n{margin:0 -5px 0 7px} .g{background:none;border-left:3px solid}";
    for (html, want) in [
        ("a <b id=s>bb</b> c", "[20 40]"),
        // With the spaces in it, but not those at the end of a line.
        ("a<b id=s> bb </b>c", "[10 50]"),
        ("a <b id=s>bb </b>", "[20 40]"),
        ("aaaaaa <b id=s>bb ccc</b>", "[70 90, 0 30]"),
        ("aaaaaa <b id=s>bb </b>ccc", "[70 90]"),
        ("aaaaaaaa <b id=s>bb</b>", "[0 20]"),
        ("aaa <b id=s class=e>bbb ccc ddd</b>", "[40 74, 0 74]"),
        // Between the lines of a `<br>`, and around one.
        ("<b id=s>a<br>bb<br><br>c</b>", "[0 10, 0 20, 0 0, 0 10]"),
        ("<b id=s class=e><br></b>a", "[0 8]"),
        // Without anything in it.
        ("a<b id=s class=e></b>b", "[10 18]"),
        ("a<b id=s></b>b", "[10 10]"),
        ("<b id=s></b>", ""),
        ("<b id=s class=e></b>", "[0 8]"),
        // One in another, and atomic boxes in it.
        ("<b id=s class=e>a<b class=e>b</b></b>", "[0 36]"),
        ("<b class=e>a<b id=s class=e>b</b></b>", "[14 32]"),
        ("<b id=s class=e><i class=k></i></b>", "[0 28]"),
        // The rest of the line has room before it.
        ("<p class=r>a <b id=s>bb cc dddd</b></p>", "[50 100, 60 100]"),
        ("<p class=c><b id=s class=e>bb</b></p>", "[36 64]"),
        ("<p class=i><b id=s>bb cccccc</b></p>", "[20 40, 0 60]"),
        // White space that stays, over the end of the line.
        ("<p class=w><b id=s>aaaa   </b></p>", "[0 70]"),
        ("<p class=w><b id=s>aaaaaaaaa   b</b></p>", "[0 120, 0 10]"),
        // Margins are outside of it.
        ("a<b id=s class='e n'>b</b>c", "[17 35]"),
        ("a<b id=s style='margin:0 -9px'></b>", "[1 1]"),
        ("a<b id=s style='margin:0 0 0 7px'><b style='margin-right:-9px'></b></b>", "[17 17]"),
        ("a<b id=s style='position:relative;left:5px'>b</b>", "[15 25]"),
        ("a<b id=s class=e><b style='margin-right:-6px'></b></b>", "[10 12]"),
        // Beside floats, met before it and in it.
        ("<i class=f></i><b id=s>bb</b>", "[30 50]"),
        ("<b id=s>a<i class=f></i>b</b>", "[30 50]"),
        // Only a border.
        ("<b id=s class=g>a</b>", "[0 13]"),
        ("<b id=s class=g style=border-color:transparent>a</b>", ""),
        ("<b id=s class=g style=border-left-width:0>a</b>", ""),
        ("<b id=s class=g style='border:0;box-shadow:1px 1px red'>a</b>", "[0 10]"),
        ("<b id=s style='background:linear-gradient(red,red)'>a</b>", "[0 10]"),
        ("<b id=s style='background:none;padding:9px'>a</b>", ""),
    ] {
        let html = if html.starts_with("<p") { html.to_string() } else { format!("<p>{html}</p>") };
        let (doc, t) = build(&html, css);
        let root = layout(&doc, &t, 400.0, &Fixed);
        let part = |b: &LayoutBox| {
            let r = b.dimensions.border_box();
            let [left, right] = [["", "["], ["", "]"]];
            let [start, end] = b.ends.map(usize::from);
            format!("{}{} {}{}", left[start], r.x, r.x + r.width, right[end])
        };
        let got: Vec<String> = fragments(&root, &doc, "s").into_iter().map(part).collect();
        assert_eq!(got.join(", "), want, "{html}");
    }
}

/// The font of a part gives it its height, and not its line, nor what is in it.
#[test]
fn parts_of_an_inline_box_are_as_high_as_their_font() {
    let tops = |html: &str| -> Vec<(f32, f32)> {
        let css = "body{margin:0;font-size:20px;line-height:35px} b{background:red}";
        let (doc, t) = build(html, css);
        let root = layout(&doc, &t, 400.0, &Fixed);
        let boxes = fragments(&root, &doc, "s").into_iter();
        boxes
            .map(|b| b.dimensions.content)
            .map(|r| (r.y, r.height))
            .collect()
    };
    // 20 + 5 px, and 5 px above.
    assert_eq!(tops("<b id=s>a</b>"), [(5.0, 25.0)]);
    assert_eq!(tops("<b id=s style=line-height:9px>a</b>"), [(5.0, 25.0)]);
    assert_eq!(
        tops("<b id=s>a<i style=font-size:40px;line-height:70px>b</i></b>"),
        [(30.0, 25.0)]
    );
    assert_eq!(tops("a<b id=s style=font-size:12px>b</b>"), [(13.0, 15.0)]);
    // It moves with what is in it, and with what it is in.
    let moved = "<i style=position:relative;top:3px><b id=s style=position:relative;top:1px>a</b></i>";
    assert_eq!(tops(moved), [(9.0, 25.0)]);
    assert_eq!(
        tops("<b id=s>a<i style=position:relative;top:3px>b</i></b>"),
        [(5.0, 25.0)]
    );
}

#[test]
fn inline_box_edges_survive_relayout_in_table_cell() {
    // A table cell is laid out twice (measure, then final): the second pass
    // re-collects the first pass's lines. Edges keep their 4px, a missing
    // space stays missing, and the end edge counts in the cell's width (no
    // wrap of `#t`'s end edge onto a second line).
    let (doc, t) = build(
        "<html><body><table><tr><td id='c'>(<span id='s'>bb</span>) cc \
         <span id='t'>dd</span></td></tr></table></body></html>",
        "body{margin:0} table{border-spacing:0} td{padding:0;font-size:10px} \
         span{padding:0 4px;background:#ff0}",
    );
    let root = layout(&doc, &t, 400.0, &Fixed);
    let c = by_id(&root, &doc, "c");
    assert_eq!(c.children.len(), 1, "one line");
    let run_x = |text: &str| {
        let mut all = root.preorder().into_iter().map(|b| root.get(b));
        let run = all.find(|b| b.text.as_deref() == Some(text));
        run.unwrap().dimensions.content.x
    };
    let x0 = run_x("(");
    assert_eq!(run_x("bb") - x0, 14.0);
    assert_eq!(run_x(")") - x0, 38.0);
    assert_eq!(run_x("cc") - x0, 58.0);
    assert_eq!(run_x("dd") - x0, 92.0);
    // The boxes come before what is in them here.
    let bb = fragments(&root, &doc, "t")[0].dimensions.border_box();
    assert_eq!(bb.x + bb.width - x0, 116.0);
}
