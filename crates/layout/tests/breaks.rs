// Ported from starfish-rs crates/layout/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// rattle: a file named `break.rs`, a keyword, cannot be a module of its test harness.
//! Lines that end without white space: `word-break`, `overflow-wrap`, soft hyphens, CJK.

use starfish_css::parse_stylesheet;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, BoxTree, DefaultMeasurer, FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport,
    layout,
};
use starfish_style::style_tree;

/// 10 px per char, but for what takes no room.
struct Fixed;
impl TextMeasurer for Fixed {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        let is_seen = |c: &char| !matches!(c, '\u{ad}' | '\u{200b}' | '\u{300}'..='\u{36f}');
        text.chars().filter(is_seen).count() as f32 * (10.0 + font.letter_spacing)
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

/// `x-Y` is 26, 9, 9 and 8, but `-Y` 14.5 together; `fi` is a ligature of 11, and its letters 7 and 6.
struct Shaped;
impl TextMeasurer for Shaped {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        self.char_widths(text, font).iter().sum()
    }
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        Fixed.line_metrics(font)
    }
    fn char_widths(&self, text: &str, _font: &FontQuery) -> Vec<f32> {
        let mut out = Vec::new();
        let mut before = ' ';
        for c in text.chars() {
            out.push(match (before, c) {
                ('f', 'i') => 0.0,
                (_, 'f') => 7.0,
                (_, 'i') => 6.0,
                (_, 'a') => 9.005,
                (_, '\u{2010}') => 4.005,
                (_, '\u{ad}') => 0.0,
                _ => 9.0,
            });
            let at = out.len() - 1;
            match (before, c) {
                ('f', 'i') => out[at - 1] = 11.0,
                ('-', 'Y') => out[at - 1] = 6.5,
                _ => {}
            }
            before = c;
        }
        out
    }
}

type Line = Vec<(String, f32, f32)>;

/// The text, x and width of each `TextRun` of each line of the page.
fn lines<M: TextMeasurer>(html: &str, css: &str, width: f32, m: &M) -> Vec<Line> {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(
        &doc,
        &[parse_stylesheet("body,p{margin:0}"), parse_stylesheet(css)],
    );
    let tree = layout(
        &doc,
        &styled,
        Viewport::from_width(width),
        &ImageSizes::new(),
        m,
    );
    lines_of(&tree)
}

fn lines_of(tree: &BoxTree) -> Vec<Line> {
    let all = tree.preorder().into_iter().map(|id| tree.get(id));
    let lines = all.filter(|b| b.kind == BoxKind::LineBox);
    let runs = lines.map(|line| {
        let runs = line.children.iter().map(|c| tree.get(*c));
        let runs = runs.filter(|b| b.kind == BoxKind::TextRun);
        let area = |b: &starfish_layout::LayoutBox| {
            let r = b.dimensions.content;
            (b.text.clone().unwrap_or_default(), r.x, r.width)
        };
        runs.map(area).collect()
    });
    runs.collect()
}

fn line_text(line: &Line) -> String {
    line.iter().map(|f| f.0.as_str()).collect()
}

fn texts(text: &str, css: &str, width: f32) -> Vec<String> {
    let html = format!("<p>{text}</p>");
    let css = format!("p{{font-size:10px;{css}}}");
    lines(&html, &css, width, &Fixed)
        .iter()
        .map(line_text)
        .collect()
}

/// The lines are apart by `¦`, with where they start if that is not 0, in chars.
#[rustfmt::skip]
#[test]
fn lines_are_those_of_chrome() {
    let css = ".bw{overflow-wrap:break-word} .any{overflow-wrap:anywhere} .all{word-break:break-all}
        .keep{word-break:keep-all} .nowrap{white-space:nowrap} .pre{white-space:pre-wrap} .p{padding:0 10px}
        .f{float:left;width:20px;height:20px} .g{float:left;height:20px;width:45px} .n{white-space:normal}
        .k{display:inline-block;width:20px;height:5px} .fl{float:left} .fx{display:flex}
        .c{font-size:16px;line-height:20px}";
    let cases = [
        // Between the letters of inline boxes, as within them.
        (30.0, "ab-cd<b>-</b>ef", "ab-¦cd-¦ef"),
        (10.0, "é<b>é</b>-<b>é</b>?<b>.</b>é", "éé-¦é?.é"),
        (10.0, "é…<b>é</b>…é", "é…¦é…¦é"),
        // An opening quote is known by what is after it, also in another text.
        (10.0, "漢“<b>漢</b>”漢", "漢¦“漢”¦漢"),
        (10.0, "漢“<b><i class=fl>x</i></b><i>漢</i>", "漢¦“漢¦x"),
        (10.0, "漢“ 漢", "漢“¦漢"),
        (10.0, "漢“<wbr>漢", "漢“¦漢"),
        (10.0, "漢“<br>漢", "漢“¦漢"),
        (10.0, "漢“<b class=k></b>漢", "漢“¦漢"),
        (10.0, "漢€(<b>1</b>", "漢¦€(1"),
        (10.0, "漢€(<b>é</b>", "漢¦€¦(é"),
        // Each text gets the char after itself, also where a `wbr` has a text in it.
        (10.0, "<math><wbr>x</math>漢“<b>é</b><i>漢</i>", "x¦漢“é¦漢"),
        // Nor is a letter apart from its mark, and what is before a line break or a box does not count.
        (0.0, "<b class=bw>ab<i>&#x301;c</i></b>", "a¦b\u{301}¦c"),
        (10.0, "1<br>-1", "1¦-1"),
        (10.0, "1<b class=k></b>-1", "1¦-1"),
        // Of which element the property counts: that of the char before.
        (30.0, "ab<b class=all>cd</b>ef<b class=all>gh</b><b class=all>ij</b>", "abc¦d¦efg¦hij"),
        (10.0, "é…<b class=nowrap>é…é</b>é…é", "é…¦é…éé…¦é"),
        (10.0, "é<b class=nowrap>…é</b>…<b class=nowrap>é…</b>é", "é…é…¦é…¦é"),
        (10.0, "<b class=nowrap>é<b class=n>…é…é</b>é…</b>é", "é…¦é…¦éé…¦é"),
        (30.0, "<b class=all>ab<b class=nowrap style=word-break:normal>cde</b>fgh</b>", "ab¦cde¦fgh"),
        // What is no text ends the word.
        (30.0, "abcd<b class=k></b>.<b class=k></b>e", "abcd¦.@2¦e@2"),
        (30.0, "ab-<b class=f></b>cd-ef", "ab-¦cd-¦ef"),
        (40.0, "a-<b class=p>b-c</b>-d", "a-¦b-@1¦c-d"),
        // White space.
        (30.0, "<b class=pre>ab-cd  ef</b>", "ab-¦cd¦ef"),
        (30.0, "<b class=pre>ab  -cd</b>", "ab¦-cd"),
        (10.0, "<b class=nowrap>a-b -c</b>-d", "a-b-c-¦d"),
        (30.0, "ab-<br>-cd-<br>e", "ab-¦-¦cd-¦e"),
        // `<wbr>`.
        (30.0, "abc<wbr>defg<wbr>hi", "abc¦defg¦hi"),
        (30.0, "<b class=nowrap>abc<wbr>defg<wbr> hi</b>", "abc¦defg¦hi"),
        (10.0, "a<wbr>.<wbr><b class=k></b>", "a¦."),
        (30.0, "ab<wbr>c", "abc"),
        (30.0, "<b class=nowrap>ab<wbr><b class=k></b>c</b>", "ab¦c@2"),
        // Soft hyphens, which take room where they are seen.
        (40.0, "abc&shy;def&shy;ghij", "abc‐¦def‐¦ghij"),
        (30.0, "ab&shy;cd&shy;e", "ab‐¦cde"),
        (30.0, "abc&shy;de", "abc‐¦de"),
        (30.0, "ab<b>&shy;</b>cd&shy; ef", "ab‐¦cd‐¦ef"),
        (30.0, "ab&shy; cd", "ab‐¦cd"),
        (30.0, "<b>ab&shy;</b> cd", "ab¦cd"),
        (30.0, "ab&shy; <b>cd</b>", "ab¦cd"),
        (30.0, "ab&shy;<b> </b>cd", "ab¦cd"),
        (55.0, "<b style=letter-spacing:5px>a b&shy;cd</b>", "ab‐¦cd"),
        (60.0, "ab&shy;cd ef", "abcd¦ef"),
        (30.0, "ab&shy;<b class=k></b>", "ab‐"),
        // `overflow-wrap`: on a line of its own, as much as there is room for.
        (50.0, "aa aaabbbcccdddeee f", "aa¦aaabbbcccdddeee¦f"),
        (50.0, "<b class=bw>aa aaabbbcccdddeee f</b>", "aa¦aaabb¦bcccd¦ddeee¦f"),
        (50.0, "<b class=any>aa well-knownabcdef-gh</b>", "aa¦well-¦known¦abcde¦f-gh"),
        (0.0, "<b class=bw>a) \"b\"</b>", "a¦)¦\"¦b¦\""),
        (30.0, "<b class=bw>ab&#x301;cde&#x301;&#x301;fg</b>", "ab́c¦dé́f¦g"),
        (30.0, "<b class=bw>abcde&shy;fgh</b>", "abc¦de‐¦fgh"),
        (0.0, "<b class=bw>a&shy;b</b>", "a¦‐¦b"),
        (40.0, "<b class=bw>abcd&shy;ef</b>", "abc¦def"),
        (30.0, "abcd<b class=bw>ef</b>gh", "abcde¦fgh"),
        (30.0, "<b class=bw>ab</b>cdefg", "ab¦cdefg"),
        (30.0, "<b class=bw>ab<b class=nowrap>cdefg</b>hijk</b>", "ab¦cdefg¦hij¦k"),
        (30.0, "<b class=bw>ab<b style=overflow-wrap:normal>cdefg</b>hijk</b>", "ab¦cdefgh¦ijk"),
        (30.0, "<b class=bw><b>a</b><b>b</b><b>c</b><b>d</b><b>e</b></b>", "abc¦de"),
        (30.0, "<b class=bw><b class=nowrap>abcd</b><b class=nowrap>efg</b></b>", "abcd¦efg"),
        (40.0, "<b class=bw><b class=p>abcdefghij</b></b>", "abc@1¦defg¦hij"),
        (40.0, "<b class='bw nowrap'>abcdefg</b>", "abcdefg"),
        (30.0, "<b class='bw pre'>abcd    ef</b>", "abc¦d¦ef"),
        (50.0, "<b class='bw pre'>abcde    f</b>", "abcde¦f"),
        (50.0, "<b class=bw><b class=p>abcd</b></b>", "abc@1¦d"),
        (40.0, "<b class='bw keep'>éé…éééééé</b>", "éé…¦éééé¦éé"),
        // Beside floats, which it goes below only if not even one char fits there.
        (50.0, "<b class=f></b><b class=bw>abcdefghijk</b>", "abc@2¦defgh¦ijk"),
        (50.0, "<b class=g></b><b class=bw>abcdefghijk</b>", "abcde¦fghij¦k"),
        (50.0, "<b class=f></b><b class=bw>a bcdefghijk</b>", "a@2¦bcdef¦ghijk"),
        (50.0, "<b class=f></b>abcd<b class=bw>efg</b>", "abcde¦fg"),
        (50.0, "<b class=bw>a <b class=f></b>bcdefg</b>", "a@2¦bcdef¦g"),
        (50.0, "<p class=bw style='text-indent:30px'>abcdefghijk</p>", "ab@3¦cdefg¦hijk"),
        (50.0, "<p class=bw style='text-indent:30px'>abcd</p>", "ab@3¦cd"),
        (30.0, "<p class=bw style='text-indent:25px'>abcdefg</p>", "a@2.5¦bcd¦efg"),
        (30.0, "<p class=bw style='text-indent:-20px'>abcdefg</p>", "abcde@-2¦fg"),
        // The least width: `anywhere` counts there, `break-word` does not.
        (0.0, "<div class='fl any'>abc <b class=p>de</b></div>", "ab¦c¦d@1¦e"),
        (0.0, "<div class='fl bw'>abc <b class=p>de</b></div>", "abc¦de@1"),
        (0.0, "<div class='fl bw'>ab<b>cd</b></div>", "abcd"),
        (0.0, "<div class='fl all'>abc.de</div>", "ab¦c.¦de"),
        (0.0, "<div class=fl>ab-cdef é…éé</div>", "ab-¦cdef¦é…éé"),
        (0.0, "<div class=fl>ab&shy;c d</div>", "abc¦d"),
        (0.0, "<div class=fl>abc<wbr>de</div>", "abc¦de"),
        (60.0, "<div class=fx><div class=any>abcdefgh</div><div class=bw>ijkl</div></div>", "abijkl¦cd¦ef¦gh"),
        (60.0, "<div class=fx><div class=all>abcdefgh</div><div class=keep>é…éééé</div></div>", "abé…¦cdéééé¦ef¦gh"),
    ];
    for (width, html, want) in cases {
        let html = format!("<div class=c style='width:{width}px'>{html}</div>");
        let doc = parse(&format!("<!DOCTYPE html>{html}"));
        let styled = style_tree(&doc, &[parse_stylesheet("body,p{margin:0}"), parse_stylesheet(css)]);
        let tree = layout(&doc, &styled, Viewport::from_width(800.0), &ImageSizes::new(), &Fixed);
        // Those of all blocks that are at the same height.
        let mut got: Vec<(f32, f32, String)> = Vec::new();
        for b in tree.preorder().into_iter().map(|id| tree.get(id)) {
            let r = b.dimensions.content;
            let text = b.text.as_deref().unwrap_or_default().replace(['\u{ad}', ' '], "");
            if text.is_empty() {
                continue;
            }
            match got.iter_mut().find(|l| l.0 == r.y) {
                Some(line) => line.2.push_str(&text),
                None => got.push((r.y, r.x / 10.0, text)),
            }
        }
        got.sort_by(|a, b| a.0.total_cmp(&b.0));
        let line = |l: &(f32, f32, String)| match l.1 {
            0.0 => l.2.clone(),
            x => format!("{}@{x}", l.2),
        };
        let got: Vec<String> = got.iter().map(line).collect();
        assert_eq!(got.join("¦"), want, "{html}");
    }
}

#[test]
fn a_word_that_is_not_broken_stays_one_text() {
    let one = |text: &str, x: f32, width: f32| vec![(text.to_string(), x, width)];
    let html = "<p>x-Y</p>";
    // With the kerning between the parts.
    assert_eq!(lines(html, "", 25.0, &Shaped), [one("x-Y", 0.0, 24.5)]);
    // Without it at the end of a line, which is where `text-align` has it.
    let css = "p{text-align:right}";
    let want = [one("x-", 6.0, 18.0), one("Y", 15.0, 9.0)];
    assert_eq!(lines(html, css, 24.0, &Shaped), want);
    // A hyphen is a text of its own: 9.005 and 4.005 px each take whole 1/64 px.
    let hyphen = lines("<p>a&shy;a</p>", "p{text-align:right}", 17.0, &Shaped);
    assert_eq!(hyphen[0][0].1, 17.0 - 9.015625 - 4.015625);
    // The least width has it (as in Chrome), and the longest part is `x-`, of 15.5 px.
    let narrow = "<div style='width:0'><p style='float:left;text-align:right'>x-Y</p></div>";
    assert_eq!(lines(narrow, "", 100.0, &Shaped)[1], one("Y", 6.5, 9.0));
    // `x-` has room only with it, so it is cut, too.
    let css = "p{overflow-wrap:break-word}";
    let texts: Vec<String> = lines(html, css, 17.0, &Shaped)
        .iter()
        .map(line_text)
        .collect();
    assert_eq!(texts, ["x", "-Y"]);
}

/// As in Chrome: the first line has only the height of what it keeps, and the box around a hyphen holds it.
#[test]
fn a_cut_word_is_measured_again() {
    let page = |html: &str| {
        let doc = parse(&format!("<!DOCTYPE html>{html}"));
        let css = "p{margin:0;font-size:16px;line-height:20px;overflow-wrap:break-word}
            i{line-height:40px} b{padding:0 10px;background:#aaa}";
        let sheets = [parse_stylesheet("body{margin:0}"), parse_stylesheet(css)];
        let styled = style_tree(&doc, &sheets);
        let images = ImageSizes::new();
        layout(&doc, &styled, Viewport::from_width(50.0), &images, &Fixed)
    };
    let sizes = |tree: &BoxTree, kind: BoxKind| -> Vec<(f32, f32)> {
        let all = tree.preorder().into_iter().map(|id| tree.get(id));
        let all = all.filter(|b| b.kind == kind);
        all.map(|b| (b.dimensions.content.width, b.dimensions.content.height))
            .collect()
    };
    let tall = page("<p>abcde<i>fg</i></p>");
    assert_eq!(sizes(&tall, BoxKind::LineBox), [(50.0, 20.0), (50.0, 40.0)]);
    let hyphen = page("<p><b>ab&shy;</b>cdef</p>");
    assert_eq!(sizes(&hyphen, BoxKind::InlineBox)[0].0, 30.0);
    assert_eq!(sizes(&hyphen, BoxKind::TextRun)[0].0, 30.0);
}

#[test]
fn a_line_can_end_in_a_ligature() {
    let css = "p{word-break:break-all}";
    let of = |width: f32| lines("<p>xfix</p>", css, width, &Shaped);
    assert_eq!(of(40.0), [[("xfix".to_string(), 0.0, 29.0)]]);
    // 9, and 7 of the glyph of its own, not the half of 11.
    let texts = |width: f32| of(width).iter().map(line_text).collect::<Vec<_>>();
    assert_eq!(texts(16.0), ["xf", "ix"]);
    assert_eq!(texts(15.0), ["x", "fi", "x"]);
    // At the end of a word there is room for all of it.
    let css = "p{overflow-wrap:break-word}";
    let lines = lines("<p>xxfi<b>x</b></p>", css, 29.0, &Shaped);
    assert_eq!(
        lines.iter().map(line_text).collect::<Vec<_>>(),
        ["xxfi", "x"]
    );
}

#[test]
fn texts_of_a_line_are_not_joined_over_a_tab_or_an_element() {
    let runs = |html: &str| -> Vec<Vec<String>> {
        let lines = lines(html, "p{white-space:pre-wrap}", 400.0, &Fixed);
        let of = |l: &Line| l.iter().map(|f| f.0.clone()).collect();
        lines.iter().map(of).collect()
    };
    assert_eq!(runs("<p>a-b\tc-d  e-f</p>"), [["a-b", "", "c-d  ", "e-f"]]);
    assert_eq!(runs("<p>a-<b>b-c</b>-d</p>"), [["a-", "b-c", "-d"]]);
    assert_eq!(runs("<p>a-<!-- -->b-c</p>")[0].concat(), "a-b-c");
}

#[test]
fn long_words_are_cut_in_time() {
    for (text, css) in [
        ("abcdefgh".repeat(20_000), "word-break:break-all"),
        ("abcdefgh".repeat(20_000), "overflow-wrap:break-word"),
        ("<b>a</b>".repeat(20_000), "overflow-wrap:break-word"),
        ("a-".repeat(80_000), ""),
        ("\u{ad}".repeat(80_000), "overflow-wrap:anywhere"),
        (
            format!("a{}", "\u{301}".repeat(80_000)),
            "word-break:break-all",
        ),
        ("\u{1f1f0}".repeat(80_000), "overflow-wrap:anywhere"),
        ("한글".repeat(40_000), ""),
    ] {
        for width in [1.0, 300.0] {
            // The marks take no room, and a flag stays whole.
            let got = texts(&text, css, width);
            let chars = got.iter().map(|l| l.chars().count()).sum::<usize>();
            assert!(chars >= 20_000 && !got.is_empty(), "{css}");
        }
    }
}

#[test]
fn word_break_break_all_splits_word() {
    // 10-char word, avail 50, font 10px → each line holds 5 chars max.
    let lines = lines(
        "<html><body><p id='p'>aaaaaaaaaa</p></body></html>",
        "p{font-size:10px;word-break:break-all}",
        50.0,
        &Fixed,
    );
    assert_eq!(lines.len(), 2);
    for frag in lines.iter().flatten() {
        assert!(frag.2 <= 50.0);
    }
}

#[test]
fn overflow_wrap_break_word_breaks_overlong() {
    // 10-char word alone = 100px > avail 50 → emergency break across lines.
    let lines = lines(
        "<html><body><p id='p'>aaaaaaaaaa</p></body></html>",
        "p{font-size:10px;overflow-wrap:break-word}",
        50.0,
        &Fixed,
    );
    assert!(lines.len() >= 2);
    for frag in lines.iter().flatten() {
        assert!(frag.2 <= 50.0);
    }
}

/// `break-all` of an inline box splits its words, not before `.` nor around a no-break space; a space
/// alone in a span separates words.
#[test]
fn break_all_rules_and_a_space_in_a_span() {
    let all = "<span style='word-break:break-all'>bbbbbb</span>";
    assert_eq!(texts(&format!("aaaa{all}"), "", 60.0), ["aaaabb", "bbbb"]);
    assert_eq!(
        texts("XXX...", "word-break:break-all", 40.0),
        ["XX", "X..."]
    );
    assert_eq!(
        texts("XXXX\u{A0}XXXX", "word-break:break-all", 40.0)[..2],
        ["XXX", "X\u{A0}XX"]
    );
    let spaced = lines("<p>XXX<span> </span>X", "p{font-size:10px}", 60.0, &Fixed);
    assert_eq!(spaced.len(), 1);
    assert_eq!(spaced[0].last().unwrap().1, 40.0);
}

#[test]
fn cjk_sentence_wraps_without_spaces() {
    // 20px font → 10px per char + 2px letter-spacing = 12px; 120px box → 10
    // chars per line. The sentence has no spaces, yet wraps.
    let s = "该域名仅用于文档示例，无需获得许可。这并非一项服务，请勿将其用于测试和监控目的。";
    let lines = lines(
        &format!("<p>{s}</p>"),
        "p{font-size:20px;letter-spacing:2px}",
        120.0,
        &DefaultMeasurer,
    );
    assert!(lines.len() >= 4, "{lines:?}");
    // Nothing inserted or lost; no line wider than the box; fragments abut
    // (zero-width break) and each line's width is the sum of its advances.
    assert_eq!(lines.iter().map(line_text).collect::<String>(), s);
    for l in &lines {
        let (first, last) = (&l[0], l.last().unwrap());
        assert!(last.1 + last.2 <= 120.0, "{l:?}");
        for w in l.windows(2) {
            assert_eq!(w[0].1 + w[0].2, w[1].1);
        }
        assert_eq!(
            last.1 + last.2 - first.1,
            line_text(l).chars().count() as f32 * 12.0
        );
        assert!(!line_text(l).starts_with(['。', '，']), "{l:?}");
    }
}

// Without the parts of the reference's test for `line-break`, which is not in M2B.
#[test]
fn cjk_kinsoku_closing_and_opening_punctuation() {
    // 5 chars fit; `。` would start line 2 → `五` moves down with it.
    assert_eq!(texts("一二三四五。六", "", 50.0), ["一二三四", "五。六"]);
    // `「` would end line 1 → it moves down with `五`.
    assert_eq!(texts("一二三四「五」", "", 50.0), ["一二三四", "「五」"]);
    assert_eq!(
        texts("あいうえおっかきくーけ", "", 50.0),
        ["あいうえお", "っかきくー", "け"]
    );
}

#[test]
fn cjk_mixed_scripts_break_between_scripts() {
    assert_eq!(texts("abc中文def", "", 40.0), ["abc中", "文def"]);
    // Latin-only text is untouched: one overflowing word on one line.
    let lines = lines("<p>abcdefgh</p>", "p{font-size:10px}", 40.0, &Fixed);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].len(), 1);
}

#[test]
fn cjk_keep_all_wraps_korean_only_at_spaces() {
    let s = "안녕하세요 반갑습니다 세계";
    let html = format!("<p>{s}</p>");
    let keep = "p{font-size:10px;word-break:keep-all}";
    let kept = lines(&html, keep, 80.0, &Fixed);
    let texts: Vec<String> = kept.iter().map(line_text).collect();
    assert_eq!(texts, ["안녕하세요", "반갑습니다세계"]);
    let words = ["안녕하세요", "반갑습니다", "세계"];
    assert!(kept.iter().flatten().all(|f| words.contains(&f.0.as_str())));
    // `normal` breaks Korean between syllables: line 1 fills to 80px.
    let lines = lines(&html, "p{font-size:10px}", 80.0, &Fixed);
    assert_eq!(line_text(&lines[0]), "안녕하세요반갑");
}

#[test]
fn cjk_lines_right_aligned() {
    let lines = lines(
        "<p>一二三四五六七八九十一二三</p>",
        "p{font-size:10px;text-align:right}",
        45.0,
        &Fixed,
    );
    assert_eq!(lines.len(), 4);
    for l in &lines {
        let last = l.last().unwrap();
        assert_eq!(last.1 + last.2, 45.0);
    }
}

/// The line may break before the span.
#[test]
fn overflow_wrap_anywhere_span_breaks_where_it_starts() {
    let html = "<html><body><p id='p'>1234<span>56</span></p></body></html>";
    let css = "p{width:30px} span{overflow-wrap:anywhere}";
    assert_eq!(lines(html, css, 400.0, &Fixed).len(), 2);
}
