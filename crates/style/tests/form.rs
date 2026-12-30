//! Form controls: their texts and their styles. The numbers are those of Chrome 159.

use starfish_css::{Media, parse_stylesheet};
use starfish_dom::{Document, NodeId, NodeKind};
use starfish_html::parse;
use starfish_style::*;

const EMPTY: &str = "\u{200b}";

fn style(html: &str, css: &str) -> (Document, StyledTree) {
    let mut doc = parse(&format!("<!DOCTYPE html>{html}"));
    let tree = style_page(&mut doc, &[parse_stylesheet(css)], &Media::default());
    (doc, tree)
}

fn find(doc: &Document, tag: &str) -> NodeId {
    let mut all = (0..doc.len()).map(NodeId::from_index);
    all.find(|n| doc.tag_name(*n) == Some(tag)).unwrap_or_else(|| panic!("no <{tag}>"))
}

/// The text in `node`, where a box is `name[` its text `]`.
fn text(doc: &Document, node: NodeId) -> String {
    let mut out = String::new();
    for n in doc.children(node) {
        match doc.kind(n) {
            NodeKind::Text(t) => out.push_str(t),
            _ => out.push_str(&format!("{}[{}]", doc.tag_name(n).unwrap_or("").trim_start_matches(':'), text(doc, n))),
        }
    }
    out
}

fn body(html: &str) -> String {
    let (doc, _) = style(html, "");
    text(&doc, find(&doc, "body"))
}

/// The styles of the control `html` and of the box `name` in it.
fn both(html: &str, css: &str, name: &str) -> (ComputedStyle, ComputedStyle) {
    let (doc, t) = style(html, css);
    let node = doc.first_child(find(&doc, "body")).unwrap();
    (t.computed(node).clone(), t.computed(find(&doc, name)).clone())
}

fn own(html: &str, css: &str) -> ComputedStyle {
    let (doc, t) = style(html, css);
    t.computed(doc.first_child(find(&doc, "body")).unwrap()).clone()
}

fn borders(s: &ComputedStyle) -> [f32; 4] {
    [s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width]
}

#[test]
fn the_text_of_each_type() {
    for (attrs, want) in [
        ("value=abc", "abc"), ("value=\" a  b \"", " a  b "), ("value=\"a\nb\r\nc\"", "abc"), ("placeholder=p", "p"), ("placeholder=p value=v", "v"),
        ("placeholder=p value=\"\"", "p"), ("", EMPTY), ("type=foo value=v", "v"), ("type=email value=a@b", "a@b"),
        ("type=PASSWORD value=\"a\u{ac00}c\"", "\u{2022}\u{2022}\u{2022}"), ("type=password placeholder=pw", "pw"), ("type=number value=5", "5"),
        ("type=date", "mm/dd/yyyy"), ("type=date value=2024-05-06", "2024-05-06"), ("type=time", "--:-- --"),
        ("type=file value=x", "Choose File No file chosen"),
    ] {
        assert_eq!(body(&format!("<input {attrs}>")), format!("input[value[{want}]]"), "{attrs}");
    }
    for (attrs, want) in [
        ("submit", "Submit"), ("submit value=Go", "Go"), ("SUBMIT value=\"a\nb\"", "a\nb"), ("submit value=\"\"", EMPTY), ("reset", "Reset"), ("button", EMPTY),
        ("button value=b", "b"), ("image", "Submit"), ("image alt=pic value=v", "pic"), ("checkbox value=v", ""), ("checkbox checked", ""),
        ("radio", ""), ("radio checked", "dot[]"), ("range value=5", ""), ("color", ""), ("hidden value=v", ""),
    ] {
        assert_eq!(body(&format!("<input type={attrs}>")), format!("input[{want}]"), "{attrs}");
    }
    // Nothing for what has no box.
    assert_eq!(body("<input value=a hidden><textarea hidden>b</textarea>"), "input[]textarea[b]");
}

#[test]
fn a_textarea_shows_its_text() {
    let rows = |n: usize| vec![EMPTY; n].join("\n");
    assert_eq!(body("<textarea>a\n b</textarea>"), format!("textarea[value[a\n b]rows[{}]]", rows(2)));
    assert_eq!(body("<textarea rows=3 placeholder=p></textarea>"), format!("textarea[value[p]rows[{}]]", rows(3)));
    assert_eq!(body("<textarea rows=0></textarea>"), format!("textarea[value[{EMPTY}]rows[{}]]", rows(2)));
}

#[test]
fn a_select_shows_the_chosen_option() {
    let of = |inner: &str| {
        let all = body(&format!("<select>{inner}</select>"));
        all.split_once("value[").unwrap().1.trim_end_matches(']').to_string()
    };
    assert_eq!(of("<option>a<option>b"), "a");
    assert_eq!(of("<option>a<option selected>b<option>c"), "b");
    assert_eq!(of("<option selected>a<option selected>b<option>c"), "b");
    assert_eq!(of("<option disabled>a<option>b"), "b");
    assert_eq!(of("<option disabled selected>a<option>b"), "a");
    assert_eq!(of("<option> \n a  b\t"), "a b");
    assert_eq!(of("<option label=L>a"), "L");
    assert_eq!(of("<option label=\"\">a"), "a");
    assert_eq!(of("<optgroup label=G><option>a</optgroup><option>b"), "a");
    assert_eq!(of(""), EMPTY);
    // All of them make its width, and those of a group are indented there.
    let html = "<select><option>a<optgroup label=G><option selected>b</optgroup><option>c</select>";
    assert_eq!(body(html), "select[options[a\n    b\nc]value[b]]");
}

#[test]
fn a_list_shows_all_options() {
    let inner = "<option>a<optgroup label=\" G \"><option>b</optgroup></select>";
    let list = "select[value[a\nG\n    b]]";
    assert_eq!(body(&format!("<select multiple>{inner}")), list);
    assert_eq!(body(&format!("<select size=2>{inner}")), list);
    for attrs in ["size=1", "size=0", "size=x", "multiple size=1"] {
        assert!(body(&format!("<select {attrs}>{inner}")).starts_with("select[options["), "{attrs}");
    }
    let height = |attrs: &str| both(&format!("<select {attrs}>{inner}"), "select { font-size: 10px }", "::value").1.height;
    assert_eq!([height("multiple"), height("size=2"), height("multiple size=5")], [52.0, 26.0, 65.0].map(Length::Px));
}

#[test]
fn the_width_of_a_field() {
    let of = |attrs: &str, font: &str| {
        let value = both(&format!("<input {attrs}>"), &format!("input {{ font: {font} }}"), "::value").1;
        let Length::Px(width) = value.width else { panic!("{attrs}") };
        width
    };
    let (arial, dejavu, mono) = ("14px Arial", "14px 'DejaVu Sans'", "14px monospace");
    assert_eq!([of("", arial), of("size=1", arial), of("size=0", arial), of("size=x", arial)], [181.0, 26.0, 181.0, 181.0]);
    assert_eq!([of("", dejavu), of("size=1", dejavu), of("size=10", dejavu), of("size=30", dejavu)], [174.0, 39.0, 103.0, 245.0]);
    assert_eq!([of("", mono), of("size=1", mono), of("size=10", mono)], [179.0, 18.0, 94.0]);
    // Rounded up, but not down.
    assert_eq!([of("", "13.3333px Arial"), of("", "15px Arial"), of("", "16px Arial")], [177.0, 199.0, 207.0]);
    assert_eq!([of("", "bold 14px 'DejaVu Sans'"), of("size=10", "bold 14px 'DejaVu Sans'")], [196.0, 116.0]);
    // The first font that is known.
    assert_eq!([of("", "14px Foo, 'DejaVu Sans', Arial"), of("", "14px Foo"), of("", "14px 'Courier New', Arial")], [174.0, 181.0, 179.0]);
    assert_eq!(of("type=date", dejavu), 129.0);
    let area = |attrs: &str, css: &str| {
        both(&format!("<textarea {attrs}></textarea>"), &format!("textarea {{ font: 14px 'DejaVu Sans'; {css} }}"), "::rows").1.width
    };
    assert_eq!(area("", ""), Length::Px(157.0));
    assert_eq!(area("cols=10", ""), Length::Px(86.0));
    assert_eq!(area("", "overflow: hidden"), Length::Px(142.0));
}

#[test]
fn the_page_wins_over_the_browser() {
    let s = own("<button>b</button>", "body { font: 20px/2 x } button { border: 0; padding: 5px; background: red; font: inherit }");
    assert_eq!((borders(&s), s.padding_left, s.font_size, s.line_height), ([0.0; 4], Length::Px(5.0), 20.0, LineHeight::Number(2.0)));
    assert_eq!(s.background_color, Rgba { r: 255, g: 0, b: 0, a: 255 });
    // Without that, nothing of the text around it.
    let s = own("<button>b</button>", "body { font: bold 20px/2 x; letter-spacing: 1px; text-transform: uppercase; color: red }");
    assert_eq!((s.font_size, s.font_weight.0, s.line_height), (13.3333, 400, LineHeight::Normal));
    assert_eq!((s.letter_spacing, s.text_transform, s.color.r), (0.0, TextTransform::None, 0));
    let s = own("<input type=submit>", "* { box-sizing: content-box } input { text-align: left }");
    assert_eq!((s.box_sizing, s.text_align), (BoxSizing::ContentBox, TextAlign::Left));
    assert_eq!(own("<input type=hidden>", "input { display: block !important }").display, Display::None);
}

/// What the sizes and places hang on. Vertically, and then horizontally.
#[test]
fn the_sheet_of_the_browser() {
    let px = Length::Px;
    use BoxSizing::*;
    for (html, sizing, padding, margin) in [
        ("<input>", ContentBox, [2.0, 3.0], [0.0, 0.0]), ("<input type=search>", BorderBox, [2.0, 3.0], [0.0, 0.0]),
        ("<button>b</button>", BorderBox, [2.0, 7.0], [0.0, 0.0]), ("<input type=RESET>", BorderBox, [2.0, 7.0], [0.0, 0.0]),
        ("<select></select>", BorderBox, [0.0, 0.0], [0.0, 0.0]), ("<textarea></textarea>", ContentBox, [2.0, 2.0], [0.0, 0.0]),
        ("<input type=checkbox>", BorderBox, [0.0, 0.0], [3.0, 4.0]), ("<input type=radio>", BorderBox, [0.0, 0.0], [3.0, 5.0]),
    ] {
        let s = own(html, "");
        assert_eq!((s.box_sizing, [s.padding_top, s.padding_left], [s.margin_top, s.margin_left]), (sizing, padding.map(px), margin.map(px)), "{html}");
    }
    assert_eq!([own("<button>b</button>", "").text_align, own("<input type=button>", "").text_align, own("<input>", "").text_align],
        [TextAlign::Center, TextAlign::Center, TextAlign::Start]);
    let s = own("<fieldset>x</fieldset>", "fieldset { font-size: 20px }");
    assert_eq!([s.padding_top, s.padding_right, s.padding_bottom, s.margin_left], [7.0, 15.0, 12.5, 2.0].map(px));
    assert_eq!(borders(&s), [2.0; 4]);
    let text = both("<textarea>x</textarea>", "", "::value").1;
    assert_eq!((text.white_space, text.overflow_wrap, text.monospace), (WhiteSpace::PreWrap, OverflowWrap::BreakWord, true));
    assert_eq!(both("<textarea>x</textarea>", "textarea { white-space: nowrap }", "::value").1.white_space, WhiteSpace::Nowrap);
}

/// 2px of border count, but only 1px shows of them, until the page changes one of these.
#[test]
fn plain_controls() {
    let gray = Rgba { r: 0x76, g: 0x76, b: 0x76, a: 255 };
    for (html, padding) in [("<input>", 3.0), ("<input type=submit>", 7.0), ("<button>b</button>", 7.0)] {
        let s = own(html, "");
        assert_eq!((borders(&s), s.border_color, s.padding_left), ([1.0; 4], [gray; 4], Length::Px(padding)), "{html}");
        for css in ["border-width: 3px", "border-color: red", "background: red", "background: linear-gradient(red, blue)", "border-radius: 4px", "appearance: none"] {
            let s = own(html, &format!("input, button {{ {css} }}"));
            assert_eq!((borders(&s)[0] >= 2.0, s.padding_left), (true, Length::Px(padding - 1.0)), "{html} {css}");
        }
    }
    let s = own("<input disabled>", "");
    assert_eq!((borders(&s), s.border_color[0].a, s.color.r), ([1.0; 4], 77, 0x54));
    // The line height of an <input> button counts only with the look of the page.
    let line = |css: &str| own("<input type=submit>", &format!("input {{ line-height: 30px; {css} }}")).line_height;
    assert_eq!([line(""), line("border: 0")], [LineHeight::Normal, LineHeight::Px(30.0)]);
}

#[test]
fn boxes_to_check() {
    let blue = Rgba { r: 0, g: 0x75, b: 0xff, a: 255 };
    let css = "input { border: 5px solid red; padding: 9px; background: red; box-sizing: content-box }";
    for (attrs, color) in [("checkbox", 255), ("checkbox checked", 0), ("radio", 255), ("radio checked", 255)] {
        let s = own(&format!("<input type={attrs}>"), css);
        assert_eq!((borders(&s), s.padding_top, s.width, s.height), ([1.0; 4], Length::Px(0.0), Length::Px(13.0), Length::Px(13.0)), "{attrs}");
        assert_eq!((s.background_color.r, s.box_sizing), (color, BoxSizing::BorderBox), "{attrs}");
        assert_eq!(s.border_color[0] == blue, attrs.contains("checked"), "{attrs}");
        assert_eq!(s.border_radius[0] == Length::Percent(50.0), attrs.starts_with("radio"), "{attrs}");
    }
    assert_eq!(own("<input type=checkbox>", "input { width: 20px }").width, Length::Px(20.0));
    // Then it looks as the page says.
    for word in ["appearance: none", "-webkit-appearance: NONE", "appearance: unset"] {
        let s = own("<input type=radio checked>", &format!("{css} input {{ {word} }}"));
        assert_eq!((borders(&s), s.width, s.control), ([5.0; 4], Length::Auto, Control::None), "{word}");
    }
    assert!(own("<input type=radio>", "input { appearance: none; appearance: button }").native);
}

#[test]
fn styles_of_what_is_inside() {
    let gray = Rgba { r: 0x75, g: 0x75, b: 0x75, a: 255 };
    let css = "input, textarea { color: red; text-indent: 3px }";
    for (html, is_gray) in [("<input value=v>", false), ("<input placeholder=p>", true), ("<input type=date>", false), ("<textarea>x</textarea>", false), ("<textarea placeholder=p></textarea>", true)] {
        let value = both(html, css, "::value").1;
        assert_eq!((value.color == gray, value.text_indent), (is_gray, Length::Px(3.0)), "{html}");
    }
    let of = |css: &str| both("<input value=v>", &format!("input {{ font-size: 16px; {css} }}"), "::value").1;
    assert_eq!((of("").white_space, of("").overflow), (WhiteSpace::Pre, Overflow::Hidden));
    // No lower than the size of the font and one pixel.
    assert_eq!(["1", "16.9px", "1.07", "17px"].map(|l| of(&format!("line-height: {l}")).line_height),
        [LineHeight::Normal, LineHeight::Normal, LineHeight::Number(1.07), LineHeight::Px(17.0)]);
    // The field itself cuts nothing, for its baseline is that of the text.
    assert_eq!(own("<input>", "input { overflow: hidden }").overflow, Overflow::Visible);
    let arrow = |css: &str| both("<select><option>a</select>", css, "::value").1;
    assert_eq!((arrow("").padding_left, arrow("").padding_right), (Length::Px(4.0), Length::Px(16.0)));
    let none = arrow("select { appearance: none; line-height: 30px }");
    assert_eq!((none.padding_right, none.line_height), (Length::Px(0.0), LineHeight::Px(30.0)));
    assert_eq!(arrow("select { line-height: 30px }").line_height, LineHeight::Normal);
}

#[test]
fn the_first_legend_is_on_the_border() {
    let of = |html: &str, css: &str| {
        let (doc, t) = style(html, css);
        let all: Vec<_> = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("legend")).collect();
        all.iter().map(|n| (t.computed(*n).control, t.computed(*n).margin_top, t.computed(*n).margin_bottom)).collect::<Vec<_>>()
    };
    let px = Length::Px;
    let css = "fieldset { border: 3px solid; padding: 10px } legend { margin: 7px }";
    let plain = (Control::None, px(7.0), px(7.0));
    assert_eq!(of("<fieldset><b></b><legend></legend><legend></legend></fieldset>", css), [(Control::Legend, px(-13.0), px(17.0)), plain]);
    assert_eq!(of("<legend></legend><fieldset><div><legend></legend></div></fieldset>", css), [plain; 2]);
    for more in ["legend { float: left }", "legend { position: absolute }", "fieldset { display: flex }", "fieldset { display: inline-grid }"] {
        assert_eq!(of("<fieldset><legend></legend></fieldset>", &format!("{css} {more}")), [plain], "{more}");
    }
}

/// Equal controls share the styles in them, too.
#[test]
fn equal_controls_share_their_styles() {
    let (doc, t) = style(&"<input value=a><input value=b><input value=c size=5>".repeat(2), "");
    let of = |tag: &str| -> Vec<&ComputedStyle> {
        (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some(tag)).map(|n| t.computed(n)).collect()
    };
    let (inputs, values) = (of("input"), of("::value"));
    assert!(inputs.iter().all(|s| std::ptr::eq(*s, inputs[0])));
    assert!(std::ptr::eq(values[0], values[1]) && std::ptr::eq(values[2], values[5]));
    assert_ne!(values[1].width, values[2].width);
    // But not with those of another style.
    let (_, t) = style("<input><input class=a>", ".a { font-size: 30px }");
    assert_ne!(t.computed(NodeId::from_index(4)).font_size, t.computed(NodeId::from_index(5)).font_size);
}

#[test]
fn texts_of_empty_controls() {
    for (html, want) in [
        ("<input>", "input[value[\u{200b}]]"), ("<input type=text>", "input[value[\u{200b}]]"), ("<input type=submit value=\"\">", "input[\u{200b}]"),
        ("<input type=button>", "input[\u{200b}]"), ("<button></button>", "button[]"), ("<select></select>", "select[options[\u{200b}]value[\u{200b}]]"),
        ("<select multiple></select>", "select[value[\u{200b}]]"), ("<textarea rows=1></textarea>", "textarea[value[\u{200b}]rows[\u{200b}]]"),
        ("<input type=checkbox>", "input[]"), ("<input type=radio>", "input[]"), ("<img>", "img[]"),
    ] {
        assert_eq!(body(html), want, "{html}");
    }
}

/// `appearance` is `none` at first, so they look as the page says, but they are controls all the same.
#[test]
fn all_unset() {
    for (html, control) in [
        ("<button>b</button>", Control::Button), ("<input value=v>", Control::Field), ("<input placeholder=p>", Control::Field), ("<input type=submit>", Control::Button),
        ("<select><option>a</select>", Control::Field), ("<textarea>x</textarea>", Control::Area), ("<input type=checkbox>", Control::None),
    ] {
        let s = own(html, "body { font: 20px/2 x } body * { all: unset; padding: 6px 12px }");
        assert_eq!((s.native, s.control, s.display), (false, control, Display::InlineBlock), "{html}");
        assert_eq!((borders(&s), s.padding_left, s.font_size, s.line_height), ([0.0; 4], Length::Px(12.0), 20.0, LineHeight::Number(2.0)), "{html}");
    }
}

/// Of siblings that have one style, each is the control that it is.
#[test]
fn twins_are_the_controls_they_are() {
    let html = "<button>a</button><button>b</button><input><input size=9><select></select><select></select><input type=submit><input type=submit>";
    let (doc, t) = style(html, "* { all: unset }");
    let of: Vec<Control> = doc.children(find(&doc, "body")).into_iter().map(|n| t.computed(n).control).collect();
    use Control::*;
    assert_eq!(of, [Button, Button, Field, Field, Field, Field, Button, Button]);
    let (doc, t) = style("<fieldset><legend>a</legend><legend>b</legend></fieldset>", "");
    let of: Vec<Control> = doc.children(find(&doc, "fieldset")).into_iter().map(|n| t.computed(n).control).collect();
    assert_eq!(of, [Legend, None]);
}

#[test]
fn long_texts_are_cut() {
    let len = |html: String| {
        let (doc, _) = style(&html, "");
        let value = find(&doc, "::value");
        text(&doc, value).len()
    };
    let long = "x".repeat(1_000_000);
    assert_eq!(len(format!("<input value={long}>")), 64 * 1024);
    // Three bytes for each point.
    assert_eq!(len(format!("<input type=password value={long}>")), 64 * 1024 - 1);
    assert_eq!(len(format!("<textarea>{long}</textarea>")), 64 * 1024);
    assert_eq!(len(format!("<select><option>{long}</select>")), 64 * 1024);
    // All of a page.
    let (doc, _) = style(&format!("<input value={}>", &long[..60_000]).repeat(100), "");
    let all: usize = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("::value")).map(|n| text(&doc, n).len()).sum();
    assert!((1 << 20..(1 << 20) + 400).contains(&all), "{all}");
    let (doc, _) = style(&"<textarea rows=999999999></textarea>".repeat(1000), "");
    let lines: usize = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("::rows")).map(|n| text(&doc, n).matches(EMPTY).count()).sum();
    assert!((65_000..67_000).contains(&lines), "{lines}");
}
