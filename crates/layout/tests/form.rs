//! Form controls: where they are, how large they are, and where their text is. All was compared with
//! Chrome 159, whose letters have other widths.

use starfish_css::{Media, Stylesheet, parse_stylesheet};
use starfish_dom::Document;
use starfish_html::parse;
use starfish_layout::{
    BoxKind, BoxTree, FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport, layout,
};
use starfish_style::style_page;

/// 10 px per char, but 2.5 for `.`. A line is 16 px high, with the baseline at 13.
struct Fixed;
impl TextMeasurer for Fixed {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        let width = |c: char| match c {
            '\u{200b}' => 0.0,
            '.' => 2.5,
            _ => 10.0,
        };
        text.chars().map(width).sum()
    }
    fn line_metrics(&self, _: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: 13.0,
            descent: 3.0,
            line_gap: 0.0,
            x_height: 0.0,
        }
    }
}

struct Page {
    doc: Document,
    tree: BoxTree,
}

/// 400 px wide, in 14px DejaVu Sans.
fn page(html: &str) -> Page {
    let css = "body, input, button, select, textarea { margin: 0; font: 14px 'DejaVu Sans' }";
    of_sheets(html, &[parse_stylesheet(css)])
}

/// The same with this sheet, in 16px.
fn styled(html: &str, css: &str) -> Page {
    of_sheets(html, &[parse_stylesheet("body { margin: 0; font-size: 16px }"), parse_stylesheet(css)])
}

fn of_sheets(html: &str, sheets: &[Stylesheet]) -> Page {
    let mut doc = parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_page(&mut doc, sheets, &Media::default());
    let view = Viewport::from_width(400.0);
    let tree = layout(&doc, &styled, view, &ImageSizes::new(), &Fixed);
    Page { doc, tree }
}

impl Page {
    /// The border boxes of the elements `tag`: x, y, width and height.
    fn all(&self, tag: &str) -> Vec<[f32; 4]> {
        let mut out = Vec::new();
        for id in self.tree.preorder() {
            let b = self.tree.get(id);
            let is_box = !matches!(
                b.kind,
                BoxKind::TextRun | BoxKind::LineBox | BoxKind::AnonymousBlock
            );
            if is_box && self.doc.tag_name(b.style.node()) == Some(tag) {
                let r = b.dimensions.border_box();
                out.push([r.x, r.y, r.width, r.height]);
            }
        }
        out
    }

    fn one(&self, tag: &str) -> [f32; 4] {
        self.all(tag)[0]
    }

    /// The place of the word `text`.
    fn word(&self, text: &str) -> [f32; 2] {
        for id in self.tree.preorder() {
            let b = self.tree.get(id);
            if b.kind == BoxKind::TextRun && b.text.as_deref() == Some(text) {
                return [b.dimensions.content.x, b.dimensions.content.y];
            }
        }
        panic!("no {text}");
    }
}

/// The border box of the only control in `html`.
fn size(tag: &str, html: &str) -> [f32; 2] {
    let [_, _, w, h] = page(html).one(tag);
    [w, h]
}

#[test]
fn sizes_of_their_own() {
    assert_eq!(size("input", "<input>"), [182.0, 22.0]);
    assert_eq!(size("input", "<input value=long size=1>"), [47.0, 22.0]);
    assert_eq!(size("input", "<input type=submit value=abc>"), [46.0, 22.0]);
    assert_eq!(size("input", "<input type=button>"), [16.0, 22.0]);
    assert_eq!(size("button", "<button></button>"), [16.0, 6.0]);
    assert_eq!(size("button", "<button>a<br>bcd</button>"), [46.0, 38.0]);
    assert_eq!(size("textarea", "<textarea>x</textarea>"), [163.0, 38.0]);
    assert_eq!(
        size("textarea", "<textarea rows=4 cols=10>x</textarea>"),
        [92.0, 70.0]
    );
    let select = |attrs: &str| {
        let html = format!("<select {attrs}><option>a<option>abc<option>ab</select>");
        size("select", &html)
    };
    assert_eq!(select(""), [52.0, 20.0]);
    assert_eq!(select("style='appearance:none'"), [32.0, 18.0]);
    assert_eq!(select("style='padding:5px'"), [62.0, 30.0]);
    // In whole pixels.
    assert_eq!(
        size("select", "<select><option>a.</select>"),
        [35.0, 20.0]
    );
    let [w, h] = select("multiple");
    assert!(w == 36.0 && (h - 73.2).abs() < 0.02, "{w} {h}");
    assert_eq!(size("input", "<input type=checkbox>"), [13.0, 13.0]);
}

/// As a block, too, but not if the page gives them a width.
#[test]
fn blocks_are_as_wide_as_their_content() {
    for (html, tag, width) in [
        ("<input style='display:block'>", "input", 182.0),
        ("<button style='display:block'>abc</button>", "button", 46.0),
        (
            "<button style='display:flex'><b>abc</b></button>",
            "button",
            46.0,
        ),
        (
            "<textarea style='display:block'></textarea>",
            "textarea",
            163.0,
        ),
        (
            "<select style='display:block'><option>abc</select>",
            "select",
            52.0,
        ),
        ("<fieldset><legend>abc</legend></fieldset>", "legend", 34.0),
        (
            "<input style='display:block;width:100%;box-sizing:border-box'>",
            "input",
            400.0,
        ),
        (
            "<input style='display:block;min-width:200px'>",
            "input",
            208.0,
        ),
        (
            "<input style='display:block;max-width:90px'>",
            "input",
            98.0,
        ),
        (
            "<div style='width:50px'><button style='display:block'>abc def</button></div>",
            "button",
            50.0,
        ),
        (
            "<div style='width:20px'><button style='display:block'>abc def</button></div>",
            "button",
            46.0,
        ),
        (
            "<div style='display:flex;flex-direction:column'><input></div>",
            "input",
            400.0,
        ),
    ] {
        assert_eq!(size(tag, html)[0], width, "{html}");
    }
    // They go where a block with a width does, and beside floats.
    let p = page("<button style='display:block;margin:0 auto'>abcd</button>");
    assert_eq!(p.one("button")[0], 172.0);
    let p = page(
        "<i style='float:left;width:50px;height:9px'></i><button style='display:block'>abc</button>",
    );
    assert_eq!(p.one("button"), [50.0, 0.0, 46.0, 22.0]);
}

/// The text of a field is as wide as the field, whatever that is.
#[test]
fn what_is_inside_fills_the_field() {
    let p = page("<input style='width:300px' value=v>");
    assert_eq!(p.one("::value"), [4.0, 3.0, 300.0, 16.0]);
    let p = page("<input style='width:30px' value='a long value'>");
    assert_eq!(p.one("::value"), [4.0, 3.0, 30.0, 16.0]);
    let p = page("<input style='width:100px;text-align:right' value=ab>");
    assert_eq!(p.word("ab"), [84.0, 3.0]);
}

/// A width in percent does not hold the box around open, but that of a button does.
#[test]
fn widths_in_percent_give_way() {
    let table = |inner: &str| {
        let html = format!(
            "<div style='width:50px'><table style='border-spacing:0'><tr><td>{inner}</table></div>"
        );
        size("table", &html)[0]
    };
    assert_eq!(table("<input style='width:100%'>"), 50.0);
    assert_eq!(table("<input style='max-width:100%'>"), 50.0);
    assert_eq!(table("<textarea style='width:100%'></textarea>"), 50.0);
    assert_eq!(table("<input>"), 184.0);
    assert_eq!(
        table("<button style='width:100%'>Search</button>"),
        size("button", "<button>Search</button>")[0] + 2.0
    );
    let flex = |style: &str| {
        let html = format!(
            "<div style='display:flex;width:150px'><input style='{style}'><button>abc</button></div>"
        );
        size("input", &html)[0]
    };
    assert_eq!(
        [
            flex(""),
            flex("flex:1"),
            flex("flex:1;min-width:0"),
            flex("width:100%")
        ],
        [182.0, 182.0, 104.0, 104.0]
    );
}

#[test]
fn text_is_in_the_middle_of_the_height() {
    for (html, y) in [
        ("<input style='height:40px' value=v>", 15.0),
        ("<input style='height:10px' value=v>", 0.0),
        ("<button style='height:40px'>v</button>", 12.0),
        ("<button style='min-height:40px'>v</button>", 12.0),
        // It goes over the bottom only.
        ("<button style='height:10px'>v</button>", 3.0),
        ("<input type=submit style='height:40px' value=v>", 12.0),
        (
            "<button style='height:40px;display:block'><div>v</div></button>",
            12.0,
        ),
        ("<select style='height:40px'><option>v</select>", 12.0),
        // But not here.
        ("<textarea style='height:40px'>v</textarea>", 3.0),
        (
            "<select multiple style='height:80px'><option>v</select>",
            1.0,
        ),
        ("<button style='height:40px;display:flex'>v</button>", 3.0),
        (
            "<div style='display:flex;height:40px'><button>v</button></div>",
            12.0,
        ),
    ] {
        assert!((page(html).word("v")[1] - y).abs() <= 1.0, "{html}");
    }
}

/// The text beside a control is at the baseline of the text in it.
#[test]
fn baselines() {
    for (html, control, text) in [
        ("<input>", 0.0, 3.0),
        ("<input style='height:50px'>", 0.0, 20.0),
        ("<input style='overflow:hidden'>", 0.0, 3.0),
        ("<button>v</button>", 0.0, 3.0),
        ("<button style='height:40px'>v</button>", 0.0, 12.0),
        ("<button style='overflow:hidden'>v</button>", 0.0, 3.0),
        // Not lower than its edge.
        (
            "<button style='overflow:hidden;height:8px'>v</button>",
            5.0,
            0.0,
        ),
        // Without text: the bottom of the content.
        ("<button></button>", 10.0, 0.0),
        ("<button style='height:30px'></button>", 0.0, 14.0),
        ("<select><option>v</select>", 0.0, 2.0),
        // The bottom.
        ("<textarea>v</textarea>", 0.0, 25.0),
        (
            "<input type=checkbox style='margin:3px 3px 5px'>",
            3.0,
            3.0,
        ),
        // That of any box.
        (
            "<input type=checkbox style='appearance:none;height:13px;margin-bottom:5px'>",
            0.0,
            5.0,
        ),
    ] {
        let p = page(&format!("<div>{html}<b>text</b></div>"));
        let tag = html[1..].split([' ', '>']).next().unwrap();
        assert_eq!([p.one(tag)[1], p.word("text")[1]], [control, text], "{html}");
    }
    // As a block in a box on the line.
    for (tag, text) in [("button", 12.0), ("textarea", 33.0)] {
        let p = page(&format!(
            "<div><div style='display:inline-block'>\
             <{tag} style='display:block;overflow:hidden;height:40px'>v</{tag}></div><b>text</b></div>"
        ));
        assert_eq!(p.word("text")[1], text, "{tag}");
    }
    let row = |html: &str| {
        let p = page(&format!(
            "<div style='display:flex;align-items:baseline'>{html}<b>text</b></div>"
        ));
        p.word("text")[1]
    };
    assert_eq!(row("<button style='height:40px'>v</button>"), 12.0);
    assert_eq!(row("<textarea>v</textarea>"), 3.0);
    // The bottom of the box.
    assert_eq!(row("<button style='height:40px'></button>"), 27.0);
}

#[test]
fn margins_and_floats_stay_inside() {
    let p = page("<button style='display:block;padding:0;border:0'><p>v</p></button>");
    assert_eq!(p.one("button")[3], 44.0);
    let p = page(
        "<fieldset style='margin:0;padding:0;border:0'><i style='float:left;height:30px'>f</i></fieldset>",
    );
    assert_eq!(p.one("fieldset"), [0.0, 0.0, 400.0, 30.0]);
}

#[test]
fn legends() {
    let css = "margin:0;border:2px solid;padding:10px";
    let p = page(&format!(
        "<fieldset style='{css}'><legend>abc</legend><p>v</p></fieldset>"
    ));
    assert_eq!(p.one("legend"), [12.0, 0.0, 34.0, 16.0]);
    // Its margins do not meet those of the text.
    assert_eq!((p.word("v"), p.one("fieldset")[3]), ([12.0, 40.0], 82.0));
    let p = page(&format!(
        "<fieldset style='{css}'><legend style='margin:9px 0 5px'>abc</legend><p>v</p></fieldset>"
    ));
    assert_eq!((p.one("legend")[1], p.word("v")[1]), (0.0, 45.0));
}

#[test]
fn a_fieldset_is_no_narrower_than_its_content() {
    let of = |css: &str| {
        let html = format!(
            "<div style='width:50px'><fieldset style='margin:0;padding:0;border:0;{css}'><input></fieldset></div>"
        );
        size("fieldset", &html)[0]
    };
    assert_eq!(
        [of(""), of("min-width:0"), of("max-width:90px")],
        [182.0, 50.0, 182.0]
    );
}

#[test]
fn many_controls_and_large_numbers() {
    // Each has a width that no other has.
    let mut html = String::new();
    for i in 0..3000 {
        html.push_str(&format!(
            "<input size={i}><select><option>{i}</select><button>b</button>"
        ));
    }
    let p = page(&html);
    assert_eq!(p.all("input").len(), 3000);
    let huge = "<input size=4000000000><textarea cols=4000000000 rows=4000000000></textarea>\
        <select size=4000000000></select>";
    let p = page(huge);
    for tag in ["input", "textarea", "select"] {
        assert!(p.one(tag).iter().all(|v| v.is_finite()), "{tag}");
    }
}

/// `content` is all that is heeded of a `::marker`, and Chrome does not heed its `display` either.
#[test]
fn a_marker_without_content_hides_the_triangle() {
    let none = "summary::marker { content: '' }";
    for (css, x) in [
        (none, 0.0),
        ("summary::marker { content: none }", 0.0),
        ("summary::marker { content: '' / 'a' }", 0.0),
        ("summary { --e: '' } summary::marker { content: var(--e) }", 0.0),
        ("summary::marker { content: var(--no) }", 16.9375),
        ("summary::marker { content: normal }", 16.9375),
        ("summary::marker { content: bad }", 16.9375),
        ("::marker { content: '' }", 0.0),
        ("details > summary::marker { content: '' }", 0.0),
        ("summary::marker, summary::-webkit-details-marker { display: none; content: '' }", 0.0),
        ("details::marker { content: '' }", 16.9375),
        ("summary::marker { display: none }", 16.9375),
        ("summary::-webkit-details-marker { display: none; content: '' }", 16.9375),
        (&format!("{none} summary::marker {{ content: normal }}"), 16.9375),
        (&format!("{none} summary::marker {{ all: initial }}"), 16.9375),
        ("summary::marker { content: '' !important } summary::marker { content: normal }", 0.0),
        ("summary::before { content: ''; padding-left: 9px }", 25.9375),
    ] {
        // Two, as the second takes over the style of the first.
        let page = styled("<details><summary>a</summary></details><details><summary>Title</summary></details>", css);
        assert_eq!(page.word("Title")[0], x, "{css}");
    }
}

/// Where the text of a <summary> is in Chrome, which has a triangle before some.
#[test]
fn a_summary_has_room_for_its_triangle() {
    let details = |style: &str, html: &str| {
        format!("<div style='font-size:16px'><details style='{style}'>{html}</details></div>")
    };
    let own = |style: &str| details("", &format!("<summary style='{style}'>Title</summary>x"));
    for (html, x) in [
        (own(""), 16.9375),
        ("<details open style='font-size:16px'><summary>Title</summary>x</details>".to_string(), 16.9375),
        (details("", "<summary>\n Title</summary>"), 16.9375),
        (details("font-size:13px", "<summary>Title</summary>"), 13.765625),
        (details("font-size:20px", "<summary>Title</summary>"), 21.1875),
        (details("font-size:33px", "<summary>Title</summary>"), 34.953125),
        (own("text-indent:20px"), 36.9375),
        (own("float:left"), 16.9375),
        (own("display:block"), 0.0),
        (own("display:flex"), 0.0),
        (own("list-style:none"), 0.0),
        (own("list-style-type:none"), 0.0),
        (own("list-style:outside"), 0.0),
        (own("list-style:outside disclosure-closed"), 0.0),
        (own("list-style:disclosure-closed"), 0.0),
        (own("list-style:inside disclosure-closed"), 16.9375),
        (own("list-style-position:outside"), 0.0),
        (own("list-style-position:outside;list-style-position:inside"), 16.9375),
        (own("list-style-position:bad"), 16.9375),
        (own("list-style-position:unset"), 0.0),
        (details("list-style-position:outside", "<summary>Title</summary>"), 16.9375),
        (details("", "<summary><p>Title</p></summary>"), 0.0),
        (details("width:20px", "<summary>Title</summary>"), 0.0),
        ("<summary>Title</summary>".to_string(), 0.0),
        ("<details open><summary>a</summary><summary>Title</summary></details>".to_string(), 0.0),
        ("<details open><div><summary>Title</summary></div></details>".to_string(), 0.0),
    ] {
        assert_eq!(page(&html).word("Title")[0], x, "{html}");
    }
    // It makes no line higher, and the open one is wider than high.
    let all = page("<details><summary>a</summary></details><details open><summary>b</summary></details>");
    assert_eq!(all.all("summary").iter().map(|b| b[3]).collect::<Vec<f32>>(), [16.0, 16.0]);
    assert_eq!(all.all("::marker"), [[0.0, 3.0, 8.0, 10.0], [0.0, 20.0, 10.0, 8.0]]);
}
