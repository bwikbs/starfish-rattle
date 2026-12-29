// Ported from starfish-rs crates/layout/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! `white-space`, tabs, `text-transform`, `text-indent`, and the room that inline boxes take on lines.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, BoxTree, FontQuery, ImageSizes, LayoutBox, LineMetrics, NodeId, TextMeasurer, Viewport,
};
use starfish_style::style_tree;

/// 10 px per char and what `letter-spacing` adds, but for tabs, which are not to be measured.
struct Fixed;
impl TextMeasurer for Fixed {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        assert!(!text.contains(['\t', '\n']));
        text.chars().count() as f32 * (10.0 + font.letter_spacing)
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

const CSS: &str = "body,p,div{margin:0} b{font-weight:normal} .n{white-space:nowrap} .p{white-space:pre}
    .w{white-space:pre-wrap} .l{white-space:pre-line} .o{white-space:normal} .e{padding:0 7px}
    .q{display:inline-block;width:20px;height:9px} .f{float:left;width:30px;height:9px} .a{position:absolute}";

/// `html` in `<p id=p>` with the attributes `attrs`, in a page this wide.
fn page(html: &str, attrs: &str, css: &str, width: f32) -> (BoxTree, NodeId) {
    let doc = parse(&format!("<!DOCTYPE html><div id=p {attrs}>{html}</div>"));
    let styled = style_tree(&doc, &[parse_stylesheet(&format!("{CSS} {css}"))]);
    let tree = starfish_layout::layout(
        &doc,
        &styled,
        Viewport::from_width(width),
        &ImageSizes::new(),
        &Fixed,
    );
    let is_p = |n: &NodeId| doc.get_attribute(*n, "id") == Some("p");
    let p = (0..doc.len()).map(NodeId::from_index).find(is_p).unwrap();
    (tree, p)
}

/// The lines in it, each as its texts and atomic boxes (`#`) with their places. A tab is `>`.
fn lines(html: &str, attrs: &str, width: f32) -> Vec<String> {
    let (tree, _) = page(html, attrs, "", width);
    let mut out = Vec::new();
    for line in tree.preorder().into_iter().map(|b| tree.get(b)) {
        let of = |b: &LayoutBox| {
            let name = match b.text.as_deref() {
                Some("") => ">",
                Some(text) => text,
                None => "#",
            };
            format!("{name}@{}", b.dimensions.content.x)
        };
        if line.kind == BoxKind::LineBox {
            let texts: Vec<String> = line.children.iter().map(|c| of(tree.get(*c))).collect();
            out.push(texts.join(" "));
        }
    }
    out
}

fn height(html: &str, attrs: &str, width: f32) -> f32 {
    let (tree, p) = page(html, attrs, "", width);
    tree.get(tree.box_for(p).unwrap()).dimensions.content.height
}

/// `(html, attributes, width, lines)`. All broken where Chrome 159 breaks the same page.
fn check(cases: &[(&str, &str, f32, &[&str])]) {
    for (html, attrs, width, want) in cases {
        assert_eq!(
            lines(html, attrs, *width),
            *want,
            "{html:?} {attrs} {width}"
        );
    }
}

#[test]
fn nowrap_does_not_wrap() {
    let long = "aaa bbb ccc ddd eee fff ggg";
    assert_eq!(lines(long, "class=n", 120.0).len(), 1);
    assert!(lines(long, "", 120.0).len() > 1);
}

#[test]
fn nowrap_inline_does_not_wrap() {
    check(&[
        // A block in which no line ends has them beside the floats, room or not.
        (
            "<u class=f></u>aaaaaaaa",
            "class=n",
            100.0,
            &["#@0 aaaaaaaa@30"],
        ),
        (
            "<u class=f></u><b class=n>aaaaaaaa</b>",
            "",
            100.0,
            &["#@0 aaaaaaaa@0"],
        ),
        (
            "<span class=n>a b c</span> d",
            "",
            30.0,
            &["a@0 b@20 c@40", "d@0"],
        ),
    ]);
}

#[test]
fn pre_preserves_newline_two_lines() {
    check(&[("a\nb", "class=p", 800.0, &["a@0", "b@0"])]);
}

#[test]
fn pre_no_soft_wrap_even_when_long() {
    // One text for each line: a word of its own for each would take ten times the memory.
    check(&[("aaa bbb  ccc", "class=p", 50.0, &["aaa bbb  ccc@0"])]);
}

#[test]
fn pre_preserves_leading_spaces() {
    // starfish-rs has "ab" at 20. Here the spaces are in the text, as lines are drawn under them.
    check(&[("  ab", "class=p", 800.0, &["  ab@0"])]);
}

#[test]
fn pre_wrap_preserves_and_wraps() {
    check(&[(
        "aa bb cc dd\nee",
        "class=w",
        60.0,
        &["aa @0 bb @30", "cc @0 dd@30", "ee@0"],
    )]);
}

#[test]
fn pre_line_collapses_spaces_keeps_newline() {
    check(&[("a   b\nc", "class=l", 800.0, &["a@0 b@20", "c@0"])]);
}

#[test]
fn pre_wrap_spaces_hang() {
    for (html, want) in [(" XX", 2), ("   X", 2), ("XX   ", 1), ("XX   XX", 2)] {
        assert_eq!(lines(html, "class=w", 20.0).len(), want, "{html:?}");
    }
}

#[test]
fn tab_advances_to_tab_stop_in_pre() {
    // `tab-size` is 8 here.
    check(&[
        ("a\tb", "class=p", 500.0, &["a@0 >@10 b@80"]),
        ("\t\tb", "class=p", 500.0, &[">@0 >@80 b@160"]),
        // The stops are counted from the edge of the block, not from that of the line beside a float.
        (
            "<u class=f></u>a\tb",
            "class=p",
            500.0,
            &["#@0 a@30 >@40 b@80"],
        ),
        (
            "a\tb",
            "class=p style=text-indent:75px",
            500.0,
            &["a@75 >@85 b@160"],
        ),
        // One that is less than half a space away does not count.
        (
            "aaa\tb",
            "class=p style=text-indent:44px",
            500.0,
            &["aaa@44 >@74 b@80"],
        ),
        (
            "aaa\tb",
            "class=p style=text-indent:46px",
            500.0,
            &["aaa@46 >@76 b@160"],
        ),
        // The spaces are those of the block, with its `letter-spacing`.
        (
            "a\tb",
            "class=p style=letter-spacing:5px",
            500.0,
            &["a@0 >@15 b@120"],
        ),
        (
            "<b style=letter-spacing:5px>a\t</b>b",
            "class=p",
            500.0,
            &["a@0 >@15 b@80"],
        ),
        // A line ends after a tab, which can go over its end.
        ("aaa\tbbb", "class=w", 50.0, &["aaa@0 >@30", "bbb@0"]),
        ("a \t b", "class=w", 90.0, &["a @0 >@20  @80", "b@0"]),
        // Its place is the left of the line, not that after `text-align`.
        ("\ta", "class=p align=right", 100.0, &[">@10 a@90"]),
    ]);
}

#[test]
fn text_indent_shifts_first_line_only() {
    check(&[
        (
            "aaa bbb ccc ddd",
            "style=text-indent:20px",
            95.0,
            &["aaa@20 bbb@60", "ccc@0 ddd@40"],
        ),
        (
            "aaa bbb ccc ddd",
            "style=text-indent:-20px",
            95.0,
            &["aaa@-20 bbb@20 ccc@60", "ddd@0"],
        ),
        ("a<br>b", "style=text-indent:10%", 95.0, &["a@9.5", "b@0"]),
        (
            "a<br>b",
            "style=text-indent:20px;text-align:center",
            100.0,
            &["a@55", "b@45"],
        ),
        (
            "a<br>b",
            "style=text-indent:20px align=right",
            100.0,
            &["a@90", "b@90"],
        ),
        // Only that of the block and those in it, not of the text after one.
        (
            "a<p>b</p>c",
            "style=text-indent:20px",
            100.0,
            &["a@20", "b@20", "c@0"],
        ),
        (
            "<i>a<p>b</p>c</i>",
            "style=text-indent:20px",
            100.0,
            &["a@20", "b@20", "c@0"],
        ),
        (
            "<u class=f></u>a",
            "style=text-indent:20px",
            100.0,
            &["#@0 a@50"],
        ),
    ]);
}

#[test]
fn text_transform_uppercase_in_box() {
    check(&[
        ("hi", "style=text-transform:uppercase", 800.0, &["HI@0"]),
        // The width is that of the new text.
        (
            "\u{df} b",
            "style=text-transform:uppercase",
            800.0,
            &["SS@0 B@30"],
        ),
    ]);
}

#[test]
fn capitalize_goes_on_with_the_text_before() {
    for (html, want) in [
        ("a<b>b</b>", "A@0 b@10"),
        ("a <b>b</b>", "A@0 B@20"),
        ("a<b></b>b", "A@0 b@10"),
        // As in Chrome, also over an inline-block with a text in it.
        ("a<b class=q>c</b>d", "A@0 #@10 d@30"),
        ("a<b class=q></b>d", "A@0 #@10 D@30"),
        ("a<br>b", "A@0"),
    ] {
        let lines = lines(html, "style=text-transform:capitalize", 800.0);
        let line = lines.iter().find(|l| l.contains("A@")).unwrap();
        assert_eq!(line, want, "{html}");
        assert!(html != "a<br>b" || lines[1] == "B@0");
    }
}

#[test]
fn inline_box_fragment_per_line_and_padding_takes_space() {
    // The places of the words; the boxes themselves come with the package INLINEBOX.
    let css = "#s{padding:0 4px;border:1px solid red}";
    let (tree, _) = page("aa <span id='s'>bb cc dd</span> ee", "", css, 100.0);
    let texts = tree.preorder().into_iter().map(|b| tree.get(b));
    let texts = texts.filter(|b| b.kind == BoxKind::TextRun);
    let at: Vec<(&str, f32, f32)> = texts
        .map(|b| {
            (
                b.text.as_deref().unwrap(),
                b.dimensions.content.x,
                b.dimensions.content.y,
            )
        })
        .collect();
    let want = [
        ("aa", 0.0, 0.0),
        ("bb", 35.0, 0.0),
        ("cc", 65.0, 0.0),
        ("dd", 0.0, 20.0),
        ("ee", 35.0, 20.0),
    ];
    assert_eq!(at, want);
}

#[test]
fn a_line_ends_at_a_space_if_the_style_of_one_lets_it() {
    check(&[
        ("aa<b class=n> bb</b>", "", 30.0, &["aa@0 bb@30"]),
        ("<b class=n>aa </b>bb", "", 30.0, &["aa@0 bb@30"]),
        (
            "<b class=n>aa</b> <b class=n>bb</b>",
            "",
            30.0,
            &["aa@0", "bb@0"],
        ),
        // Of spaces that meet, any.
        ("<b class=n>aa </b> bb", "", 30.0, &["aa@0", "bb@0"]),
        ("<b class=n>aa <b> </b></b>bb", "", 30.0, &["aa@0 bb@30"]),
        // Those that stay.
        (
            "<b class=p>aa  </b><b class=w>bb</b>",
            "",
            30.0,
            &["aa  @0 bb@40"],
        ),
        (
            "<b class=w>aa  </b><b class=p>bb</b>",
            "",
            30.0,
            &["aa  @0", "bb@0"],
        ),
        ("<b class=p>aa  </b> bb", "", 30.0, &["aa  @0", "bb@0"]),
        ("aa <b class=p>  bb</b>", "", 30.0, &["aa@0", "  bb@0"]),
        // But before them only if they can not go over the end.
        ("aa <b class=w>  bb</b>", "", 30.0, &["aa@0   @30", "bb@0"]),
        // After an inline box where lines end, in one where they do not.
        (
            "a <b class=o>bb</b> cc",
            "class=n",
            40.0,
            &["a@0 bb@20", "cc@0"],
        ),
        (
            "a <b class=o>bb</b>  cc",
            "class=p",
            40.0,
            &["a @0 bb@20", "  cc@0"],
        ),
        (
            "a <b class=o>bb</b>cc",
            "class=n",
            40.0,
            &["a@0 bb@20 cc@40"],
        ),
    ]);
}

#[test]
fn a_line_ends_at_an_atomic_box_if_the_style_around_it_lets_it() {
    let (q, n) = ("<b class=q></b>", "<b class=n><b class=q></b></b>");
    check(&[
        (&format!("<b class=n>aa</b>{n}"), "", 30.0, &["aa@0", "#@0"]),
        (&format!("<b class=n>aa{q}</b>"), "", 30.0, &["aa@0 #@20"]),
        (&format!("aa{q}bb"), "class=n", 30.0, &["aa@0 #@20 bb@40"]),
        (
            &format!("<b class=o>aa</b>{q}"),
            "class=n",
            30.0,
            &["aa@0", "#@0"],
        ),
        (
            &format!("aa<b class=o>{q}</b>bb"),
            "class=n",
            30.0,
            &["aa@0 #@20", "bb@0"],
        ),
        // A space next to it decides alone, but one after it does not keep the line from ending.
        (&format!("<b class=n>aa </b>{q}"), "", 40.0, &["aa@0 #@30"]),
        (
            &format!("{q}<b class=n> aa</b>"),
            "",
            40.0,
            &["#@0", "aa@0"],
        ),
        (&format!("{q} aa"), "class=n", 40.0, &["#@0 aa@30"]),
    ]);
}

#[test]
fn spaces_that_stay_go_over_the_end_of_a_line() {
    check(&[
        ("aa   bb", "class=w", 30.0, &["aa   @0", "bb@0"]),
        // They do not count for `text-align`, but before the end of a text as far as there is room.
        (
            "aa   bb ",
            "class=w align=right",
            60.0,
            &["aa   @40", "bb @30"],
        ),
        // They do if a space after them is dropped.
        (
            "<b class=w>aa  </b> bb",
            "align=right",
            50.0,
            &["aa  @10", "bb@30"],
        ),
        // A space before them that is dropped does not.
        (
            "aa <b class=w>  </b>bb",
            "align=right",
            40.0,
            &["aa@20   @50", "bb@20"],
        ),
        (
            "aaa   \nbbb",
            "class=w align=right",
            40.0,
            &["aaa   @0", "bbb@10"],
        ),
        (
            "aa  <br>b",
            "class=w align=center",
            60.0,
            &["aa  @10", "b@25"],
        ),
        (
            "aa  \nb",
            "class=p align=center",
            60.0,
            &["aa  @10", "b@25"],
        ),
    ]);
}

#[test]
fn newlines_that_stay_end_their_line() {
    for (html, class, want) in [
        ("\na\n", "p", 1),
        ("\n\n\n", "p", 2),
        ("\na\n ", "p", 2),
        ("\n ", "p", 1),
        (" \n ", "l", 1),
        (" a \n b \n\n c d ", "l", 4),
        (" ", "l", 0),
        ("<p>a</p>\n<p>b</p>", "l", 3),
        ("<p>a</p>\n<p>b</p>", "o", 2),
    ] {
        // The parser drops a newline at the start of a `<pre>` alone.
        let html = if class == "p" {
            format!("<pre style=margin:0;font-size:16px>{html}</pre>")
        } else {
            html.to_string()
        };
        let want = want as f32 * 20.0;
        assert_eq!(
            height(&html, &format!("class={class}"), 100.0),
            want,
            "{html:?} {class}"
        );
    }
}

#[test]
fn the_edges_of_an_inline_box_take_room() {
    check(&[
        ("aa<b class=e></b> b", "", 100.0, &["aa@0 b@44"]),
        ("aa <b class=e></b>b", "", 100.0, &["aa@0 b@44"]),
        ("a<b class=e>b</b>c", "", 100.0, &["a@0 b@17 c@34"]),
        (
            "a<b style='margin:0 -5px 0 3px'>b</b>c",
            "",
            100.0,
            &["a@0 b@13 c@18"],
        ),
        (
            "a<b style='padding:0 10%'>b</b>c",
            "",
            100.0,
            &["a@0 b@20 c@40"],
        ),
        // They have to fit with the word they are at,
        ("a <b class=e>bb</b> c", "", 53.0, &["a@0", "bb@7", "c@0"]),
        ("a <b class=e>bb</b> c", "", 54.0, &["a@0 bb@27", "c@0"]),
        ("a bb<b class=e> c</b>", "", 46.0, &["a@0", "bb@0", "c@0"]),
        ("a bb<b class=e></b> cc", "", 53.0, &["a@0", "bb@0", "cc@0"]),
        // but not after a space, or if a box begins there that nothing follows.
        ("a <b class=e>bb </b>c", "", 47.0, &["a@0 bb@27", "c@0"]),
        ("a <b class=e>bb </b>", "", 47.0, &["a@0", "bb@7"]),
        ("a bb<b class=e></b>", "", 40.0, &["a@0 bb@20"]),
        (
            "a <b class=q></b><b class=e></b> c",
            "",
            40.0,
            &["a@0 #@20", "c@0"],
        ),
        // One that starts before a space goes to the next line if it alone does not fit.
        ("aaa<b class=e> b</b>", "", 36.0, &["aaa@0", "b@7"]),
        ("aaa<b class=e> b</b>", "", 38.0, &["aaa@0", "b@0"]),
        (
            "<b class=e>aaa</b><b class=e> b</b>",
            "",
            40.0,
            &["aaa@7", "b@7"],
        ),
        // What ends right after a line break does so before it.
        ("<b class=e>a<br> </b>b", "", 100.0, &["a@7", "b@0"]),
        // With the space over the end, all boxes that end before the word stay.
        ("aaa <b class=e><b></b>b</b>", "", 35.0, &["aaa@0", "b@0"]),
        ("aaa <b class=e><b></b>b</b>", "", 41.0, &["aaa@0", "b@7"]),
        (
            "aaa <b class=e> <b class=e>b</b></b>",
            "",
            35.0,
            &["aaa@0", "b@7"],
        ),
        ("aaa <b class=e> b</b>", "", 35.0, &["aaa@0", "b@7"]),
        (
            "aaa <b class=e> <b class=e>b</b></b>",
            "",
            41.0,
            &["aaa@0", "b@14"],
        ),
        // A line that has one before its first float does not go below that.
        (
            "<b class=e></b><u class=f></u>aaaaaaaa",
            "",
            100.0,
            &["#@0 aaaaaaaa@44"],
        ),
        (
            "<u class=f></u><b class=e>aaaaaaaa</b>",
            "",
            100.0,
            &["#@0 aaaaaaaa@7"],
        ),
    ]);
}

#[test]
fn an_empty_inline_box_that_takes_room_makes_a_line() {
    for (html, want) in [
        ("<b class=e></b>", 20.0),
        ("<b class=e> </b>", 20.0),
        ("<b style=margin-left:5px></b>", 20.0),
        ("<b style=padding-right:10%></b>", 20.0),
        ("<b style='padding:5px 0;border-top:1px solid'></b>", 0.0),
        ("<b style='margin:0 5px 0 -5px'></b>", 20.0),
        // Also at the ends of one that a block splits.
        ("<b class=e><p>a</p></b>", 60.0),
        ("<b style=margin-left:5px><p>a</p></b>", 40.0),
        ("<b style=background:red><p>a</p></b>", 20.0),
    ] {
        assert_eq!(height(html, "", 100.0), want, "{html}");
    }
    // Then the margin of a block after it is not that of the block around both.
    let html = "<b class=e></b><p style=margin-top:30px>a</p>";
    let (tree, p) = page(html, "", "", 100.0);
    let r = tree.get(tree.box_for(p).unwrap()).dimensions.content;
    assert_eq!((r.y, r.height), (0.0, 70.0));
    // Then margins do not go through the block it is in.
    let of = |inside: &str| {
        height(
            &format!("<div style=margin-top:10px>{inside}</div><p>a</p>"),
            "style=border-top-width:0",
            100.0,
        )
    };
    assert_eq!((of(""), of("<b class=e></b>")), (20.0, 40.0));
}

#[test]
fn a_split_inline_box_has_its_edges_at_its_ends() {
    check(&[
        (
            "<b class=e>a<p>b</p>c</b>d",
            "",
            100.0,
            &["a@7", "b@0", "c@0 d@17"],
        ),
        (
            "<b class=e>a <b class=e>b<p>c</p> d</b> e</b> f",
            "",
            100.0,
            &["a@7 b@34", "c@0", "d@0 e@27 f@54"],
        ),
        (
            "<b class=e>a<p>b</p>c<p>d</p></b>e",
            "",
            100.0,
            &["a@7", "b@0", "c@0", "d@0", "e@7"],
        ),
    ]);
}

#[test]
fn a_text_of_negative_width_takes_no_room() {
    // As in Chrome: what follows it is not left of it.
    check(&[(
        "aaa<b style=letter-spacing:0>b</b>",
        "style=letter-spacing:-12px",
        100.0,
        &["aaa@0 b@0"],
    )]);
    check(&[(
        "aaa<b class=q></b>",
        "style=letter-spacing:-12px",
        100.0,
        &["aaa@0 #@0"],
    )]);
}

#[test]
fn hostile_texts_take_little_time() {
    // In debug builds, too, which take some 20 times as long.
    let big = "x y\t".repeat(100_000);
    assert_eq!(lines(&big, "class=p", 100.0).len(), 1);
    let html = "<b class=e>".to_string() + &"a<p>b</p>".repeat(20_000);
    assert_eq!(lines(&html, "", 100.0).len(), 40_001);
    assert_eq!(lines(&"<b class=e></b>".repeat(50_000), "", 100.0).len(), 1);
    assert_eq!(lines(&"\n".repeat(50_000), "class=w", 100.0).len(), 50_000);
    // A word for each of them, all on one line.
    assert_eq!(
        lines(&"<b class=n>a </b>".repeat(50_000), "class=n", 100.0).len(),
        1
    );
}

#[test]
fn what_a_line_ends_before_as_its_white_space_or_edges_do_not_fit() {
    check(&[
        // The edge after white space over the end does not count, and that before does.
        (
            "a <b class='e w'>aa  </b>b",
            "",
            50.0,
            &["a@0 aa  @27", "b@0"],
        ),
        // What has no width does not go over the end with it.
        (
            "<b class=w>aa   </b><b class=q style=width:0></b>b",
            "",
            30.0,
            &["aa   @0", "#@0 b@0"],
        ),
        // If the word before does not fit either, the start of a box stays with it.
        ("aaaa<b class=e> b</b>", "", 36.0, &["aaaa@0", "b@0"]),
        // The tab goes to 80 whether there is a float or not.
        (
            "<u class=f></u>aa <b class=p>b\tc</b>",
            "",
            95.0,
            &["#@0 aa@30 b@60 >@70 c@80"],
        ),
    ]);
    // Each text in a flex container is a block, and has the indent.
    let html = "<p>a</p>b<p>c</p>";
    let attrs = "style=display:flex;text-indent:20px";
    assert_eq!(lines(html, attrs, 200.0), ["a@20", "b@50", "c@80"]);
}
