//! `style=`, the presentational attributes and what the UA sheet has since M2. What a value gives was
//! compared with Chrome 159.

use starfish_css::parse_stylesheet;
use starfish_dom::{Attr, Document, NodeId, NodeKind};
use starfish_html::parse;
use starfish_style::*;

fn style(html: &str, css: &str) -> (Document, StyledTree) {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let tree = style_tree(&doc, &[parse_stylesheet(css)]);
    (doc, tree)
}

/// The style of the last element with the tag.
fn last(html: &str, css: &str, tag: &str) -> ComputedStyle {
    let (doc, t) = style(html, css);
    let n = (0..doc.len()).rev().map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some(tag));
    t.computed(n.unwrap_or_else(|| panic!("no <{tag}>"))).clone()
}

/// The style of `<tag name=value>`, where the value has no quotes in it.
fn with(tag: &str, name: &str, value: &str) -> ComputedStyle {
    assert!(!value.contains('"'));
    last(&format!("<{tag} {name}=\"{value}\"></{tag}>"), "", tag)
}

/// The style of an element without attributes.
fn plain(tag: &str) -> ComputedStyle {
    last(&format!("<{tag}></{tag}>"), "", tag)
}

fn rgb(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgba { r, g, b, a: 255 }
}

fn margins(s: &ComputedStyle) -> [Length; 4] {
    [s.margin_top, s.margin_right, s.margin_bottom, s.margin_left]
}

// --- <svg> ---

#[test]
fn the_size_of_an_svg_is_a_css_length() {
    let width = |value: &str| (with("svg", "width", value).width, svg_length(value, 20.0, 10.0, (400.0, 300.0)));
    let px = |v: f32| (Length::Px(v), Some(v));
    let full = (Length::Percent(100.0), None);
    for (value, want) in [
        ("30", px(30.0)),
        ("+30", px(30.0)),
        (" 30 ", px(30.0)),
        ("30PX", px(30.0)),
        ("1e1", px(10.0)),
        ("1in", px(96.0)),
        ("0", px(0.0)),
        ("-0", px(0.0)),
        ("30/**/", px(30.0)),
        ("calc(10px + 5px)", px(15.0)),
        ("calc(10 + 5)", px(15.0)),
        ("1e38", px(1e9)),
        // The page is 800 px wide, and 16 px large its font.
        ("10vw", (Length::Px(80.0), Some(40.0))),
        ("1em", (Length::Px(16.0), Some(20.0))),
        ("1rem", (Length::Px(16.0), Some(10.0))),
        ("50%", (Length::Percent(50.0), None)),
        ("calc(10px + 5%)", (Length::Calc { percent: 5.0, px: 10.0 }, None)),
        // It counts as 0 where it is `auto`, but does not set it.
        ("-5", (Length::Auto, Some(0.0))),
        ("-5px", (Length::Auto, Some(0.0))),
        ("-5%", (Length::Auto, None)),
        ("calc(5px - 10px)", (Length::Auto, Some(0.0))),
        ("calc(5% - 10%)", (Length::Auto, None)),
        ("-1em", (Length::Auto, Some(0.0))),
        // One that hangs on a unit sets 0.
        ("calc(10px - 1em)", px(0.0)),
        ("calc(1em - 18px)", (Length::Px(0.0), Some(2.0))),
        ("calc(1px - 1vw)", px(0.0)),
        ("", full),
        ("abc", full),
        ("NaN", full),
        ("auto", full),
        ("inherit", full),
        ("30 px", full),
        ("30 40", full),
        ("30;", full),
        ("30foo", full),
        ("30px !important", full),
        ("30px;position:fixed", full),
    ] {
        assert_eq!(width(value), want, "{value}");
    }
    // One that is too long is not read.
    assert_eq!(width(&format!("{}1", "0".repeat(1023))), px(1.0));
    assert_eq!(width(&format!("{}1", "0".repeat(1024))), full);
    assert_eq!(with("svg", "width", "30px;position:fixed").position, Position::Static);
    assert_eq!(with("svg", "height", "30").height, Length::Px(30.0));
}

#[test]
fn an_svg_is_not_hidden() {
    assert_eq!(with("svg", "hidden", "").display, Display::Inline);
    assert_eq!(with("p", "hidden", "").display, Display::None);
}

#[test]
fn a_rule_is_above_the_size_of_an_svg() {
    let width = |css: &str| last("<svg width=50></svg>", css, "svg").width;
    assert_eq!(width("*{width:auto}"), Length::Auto);
    assert_eq!(width("*{width:70px}"), Length::Px(70.0));
    assert_eq!(plain("svg").overflow, Overflow::Hidden);
    assert_eq!(last("<svg></svg>", "*{overflow:visible}", "svg").overflow, Overflow::Visible);
}

// --- the cascade ---

#[test]
fn six_steps_of_the_cascade() {
    // Each step is stronger than all before it, whatever its specificity and place.
    let list = |rules: &str, attrs: &str| last(&format!("<ul {attrs}></ul>"), rules, "ul").list_style_type;
    assert_eq!(list("", ""), ListStyleType::Disc);
    assert_eq!(list("", "type=circle"), ListStyleType::Circle);
    let rule = "* { list-style-type: square } p { }";
    assert_eq!(list(rule, "type=circle"), ListStyleType::Square);
    let decimal = "list-style-type: decimal";
    let id = "#a#a.b { list-style-type: square }";
    assert_eq!(list(id, &format!("id=a class=b type=circle style='{decimal}'")), ListStyleType::Decimal);
    let important = "* { list-style-type: none !important }";
    assert_eq!(list(important, &format!("type=circle style='{decimal}'")), ListStyleType::None);
    assert_eq!(list(important, &format!("type=circle style='{decimal} !important'")), ListStyleType::Decimal);
}

#[test]
fn style_is_above_any_selector() {
    let html = "<p id=a class=b style='width: 2px'>x</p>";
    let css = "#a#a#a#a#a#a.b.b.b { width: 1px } #a#a#a#a#a#a { width: 1px }";
    assert_eq!(last(html, css, "p").width, Length::Px(2.0));
}

#[test]
fn style_attribute() {
    let p = |css: &str| last(&format!("<p style=\"{css}\">x</p>"), "p { width: 1px }", "p");
    assert_eq!(p("width: 2px; color: red").width, Length::Px(2.0));
    assert_eq!(p("width: 2px; width: 3px").width, Length::Px(3.0));
    assert_eq!(p("width: 3px !important; width: 2px").width, Length::Px(3.0));
    assert_eq!(p("font-size: 20px; width: 2em").width, Length::Px(40.0));
    assert_eq!(p("width: 2em; font-size: 20px").width, Length::Px(40.0));
    for bad in ["", "x", "width: x", "width: 2px}", "p { width: 2px }", "width: 2px !imp"] {
        assert_eq!(p(bad).width, Length::Px(1.0), "{bad}");
    }
    assert_eq!(p("}; width: 2px").width, Length::Px(2.0));
}

#[test]
fn style_font_families_are_not_mixed_up() {
    // A family from a rule is cached by its place, and these have none.
    let html = "<i style='font-family: A'>x</i><b style='font-family: B, C'>x</b><u>x</u>";
    for (tag, want) in [("i", vec!["A"]), ("b", vec!["B", "C"]), ("u", vec!["D"])] {
        assert_eq!(*last(html, "* { font-family: D }", tag).font_family, want);
    }
}

#[test]
fn many_style_attributes() {
    let html: String = (0..10_000).map(|i| format!("<p style='width: {i}px; margin: 1px 2px'>x</p>")).collect();
    assert_eq!(last(&html, "", "p").width, Length::Px(9_999.0));
}

// --- presentational attributes ---

/// Whatever is in a value, it sets no other property.
#[test]
fn values_add_no_declarations() {
    let all = [
        ("img", "width"), ("img", "height"), ("img", "border"), ("img", "hspace"), ("img", "vspace"),
        ("img", "align"), ("div", "align"), ("body", "bgcolor"), ("body", "text"), ("font", "color"),
        ("iframe", "frameborder"), ("iframe", "align"), ("body", "link"),
        ("font", "size"), ("font", "face"), ("ul", "type"), ("li", "type"), ("a", "href"), ("table", "width"),
        ("table", "border"), ("table", "cellspacing"), ("table", "align"), ("td", "valign"), ("td", "bgcolor"),
    ];
    let mut doc = Document::new();
    for (tag, name) in all {
        for start in ["", "1", "1px", "red", "#fff", "left", "disc", "A", "'A'", "/*", "'", "\"", "\\", "rgb(1,2,3)", "url("] {
            for end in [";", "}", "*/;", "';", "\";", ");", "!important;", "\n;", "\u{0};", "};x{", "\\;"] {
                let el = doc.create_element(tag);
                let value = format!("{start}{end}position:fixed;opacity:.5;{name}:9px;position:fixed");
                if let NodeKind::Element(e) = &mut doc.node_mut(el).kind {
                    e.attrs.push(Attr { name: name.to_string(), value });
                }
                doc.append_child(doc.root(), el);
            }
        }
    }
    let t = style_tree(&doc, &[]);
    for el in doc.children(doc.root()) {
        let s = t.computed(el);
        assert_eq!((s.position, s.opacity), (Position::Static, 1.0), "{:?}", doc.kind(el));
    }
}

#[test]
fn dimensions() {
    let px = |v: f32| Some(Length::Px(v));
    for (value, want) in [
        ("100", px(100.0)), ("100px", px(100.0)), ("100em", px(100.0)), ("1e3", px(1.0)), ("0", px(0.0)),
        ("0x10", px(0.0)), ("1.5", px(1.5)), ("5.", px(5.0)), ("1.5.5", px(1.5)), ("1,5", px(1.0)),
        (" \t\n8", px(8.0)), ("50 %", px(50.0)), ("50%", Some(Length::Percent(50.0))),
        ("5.%x", Some(Length::Percent(5.0))), ("99999999999999999999999999999999999999999999", px(1e9)),
        ("", None), (" ", None), ("-5", None), ("+5", None), (".5", None), ("inf", None), ("NaN", None),
        ("auto", None), ("\u{a0}5", None), ("\u{b}5", None), ("\u{665}", None), ("%", None),
    ] {
        let auto = want.unwrap_or(Length::Auto);
        assert_eq!(with("img", "width", value).width, auto, "{value:?}");
        assert_eq!(with("img", "height", value).height, auto, "{value:?}");
        let [zero, side] = [Length::Px(0.0), want.unwrap_or(Length::Px(0.0))];
        assert_eq!(margins(&with("img", "hspace", value)), [zero, side, zero, side], "{value:?}");
        assert_eq!(margins(&with("img", "vspace", value)), [side, zero, side, zero], "{value:?}");
    }
    assert_eq!(with("div", "width", "5").width, Length::Auto);
}

#[test]
fn image_border_and_align() {
    for (value, want) in [
        ("3", 3.0), (" +3", 3.0), ("4.9", 4.0), ("4px", 4.0), ("50%", 50.0), ("0", 0.0), ("", 0.0), ("-1", 0.0),
        ("x", 0.0), ("99999999999", 0.0),
    ] {
        let s = with("img", "border", value);
        assert_eq!([s.border_top_width, s.border_left_width], [want; 2], "{value:?}");
        assert_eq!(s.border_style, [BorderStyle::Solid; 4], "{value:?}");
    }
    // In the color of the text.
    assert_eq!(last("<body text=red><img border=1>", "", "img").border_color, [rgb(0xff0000); 4]);
    for (value, want) in [
        ("left", Float::Left), ("RIGHT", Float::Right), ("middle", Float::None), (" left", Float::None), ("", Float::None),
    ] {
        assert_eq!(with("img", "align", value).float, want, "{value:?}");
    }
}

#[test]
fn colors() {
    for (value, want) in [
        ("red", 0xff0000), (" RED\n", 0xff0000), ("grey", 0x808080), ("Orange", 0xffa500),
        (" beige ", 0xf5f5dc), ("RebeccaPurple", 0x663399), ("#f0A", 0xff00aa), ("#0a10fF", 0x0a10ff),
        ("0a10ff", 0x0a10ff), ("f00", 0x0f0000), ("#ff", 0x0f0f00), ("#1234", 0x123400), ("#12345", 0x123450),
        ("#1234567", 0x124570), ("#12345678", 0x124578), ("chucknorris", 0xc00000), ("rgb(1,2,3)", 0x001030),
        ("red;position:fixed", 0xed00f0), ("inherit", 0x00e000),
        // System colors and `currentcolor` are no names here.
        ("menu", 0x0e0000), ("canvas", 0xca00a0), ("window", 0x000d00), ("currentcolor", 0xc0e000),
        ("#", 0), ("#zzz", 0), ("12", 0x010200),
        ("\u{1f600}bc", 0x00bc00), ("a\u{1f600}", 0x0a0000), ("0x123456", 0x002356),
    ] {
        assert_eq!(with("font", "color", value).color, rgb(want), "{value:?}");
        assert_eq!(with("body", "text", value).color, rgb(want), "{value:?}");
        assert_eq!(with("body", "bgcolor", value).background_color, rgb(want), "{value:?}");
    }
    // Only the last 8 digits of each third count, and of those the first two.
    assert_eq!(with("font", "color", "ff12000000ff34000000ff56000000").color, rgb(0x123456));
    // A zero in front goes only if all thirds have one.
    assert_eq!(with("font", "color", "012034056").color, rgb(0x123456));
    assert_eq!(with("font", "color", "0121a2034").color, rgb(0x011a03));
    // Only the first 128 characters count, with the `#`, and an astral one is two. The rest here is `f`.
    let zeros = |n: usize| "0".repeat(n);
    assert_eq!(with("font", "color", &format!("{}12{}fff", zeros(41), zeros(84))).color, rgb(0x1200f0));
    assert_eq!(with("font", "color", &format!("#{}fff", zeros(126))).color, rgb(0x0000f0));
    assert_eq!(with("font", "color", &format!("{}\u{1f600}f", zeros(126))).color, rgb(0));
    let long = format!("{}ff{}{}", "0".repeat(30), "1".repeat(32), "7".repeat(32));
    assert_eq!(with("font", "color", &long).color, rgb(0x001177));
    assert_eq!(with("font", "color", &format!("#{}", "a".repeat(100_000))).color, rgb(0xaaaaaa));
    let astral = format!("{}\u{1f600}bb", "a".repeat(127));
    assert_eq!(with("font", "color", &astral).color, rgb(0xaaaaaa));
    for value in ["", "transparent", "Transparent "] {
        assert_eq!(with("body", "bgcolor", value).background_color.a, 0, "{value:?}");
    }
    assert_eq!(with("div", "bgcolor", "red").background_color.a, 0);
}

#[test]
fn font_size_and_face() {
    for (value, want) in [
        ("1", 10.0), ("2", 13.0), ("3", 16.0), ("4", 18.0), ("5", 24.0), ("6", 32.0), ("7", 48.0), ("0", 10.0),
        ("8", 48.0), ("-1", 13.0), ("-9", 10.0), ("+1", 18.0), ("+9", 48.0), (" 5x", 24.0), ("5.9", 24.0),
        ("+4294967295", 48.0), ("", 16.0), ("+", 16.0), ("+-1", 16.0), ("+ 1", 16.0), ("large", 16.0),
        ("99999999999", 16.0),
    ] {
        assert_eq!(with("font", "size", value).font_size, want, "{value:?}");
    }
    for (value, want) in [
        ("Arial", vec!["Arial"]), ("Red  Hat, serif", vec!["Red Hat", "serif"]), ("'x;y', B/**/", vec!["x;y", "B"]),
        ("'A", vec!["A"]), ("", vec![]), ("Arial;color:red", vec![]), ("Arial}", vec![]), ("Arial,", vec![]),
        ("Arial !important", vec![]), ("var(--x)", vec![]),
    ] {
        assert_eq!(*with("font", "face", value).font_family, want, "{value:?}");
    }
    let both = last("<font face=A size=5 color=red>x</font>", "", "font");
    assert_eq!((both.font_size, both.color, both.font_family.len()), (24.0, rgb(0xff0000), 1));
}

#[test]
fn align_of_blocks() {
    use TextAlign::{Center, CenterBlocks, Justify, Left, LeftBlocks, Right, RightBlocks};
    for tag in ["div", "p", "h1", "h2", "h3", "h4", "h5", "h6"] {
        // The blocks in a heading stay where they are.
        let [left, right, center] =
            if tag.len() == 2 { [Left, Right, Center] } else { [LeftBlocks, RightBlocks, CenterBlocks] };
        for (value, want) in
            [("left", left), ("Right", right), (" center ", center), ("middle", center), ("justify", Justify)]
        {
            assert_eq!(with(tag, "align", value).text_align, want, "<{tag} align={value:?}>");
        }
        for bad in ["", "top", "inherit", "center;color:red"] {
            let s = last(&format!("<div align=right><{tag} align='{bad}'></{tag}></div>"), "", tag);
            assert_eq!(s, last(&format!("<div align=right><{tag}></{tag}></div>"), "", tag), "<{tag} align={bad:?}>");
        }
    }
    assert_eq!(with("span", "align", "center"), plain("span"));
}

#[test]
fn text_align_of_tables() {
    let align = |html: &str, css: &str, tag: &str| last(html, css, tag).text_align;
    // <center> and `align` are not for what is in a table, but the property is.
    for (around, want) in [
        ("<center>", TextAlign::Start), ("<div align=right>", TextAlign::Start), ("<div align=left>", TextAlign::Start),
        ("<div style='text-align:right'>", TextAlign::Right), ("<div style='text-align:left'>", TextAlign::Left),
        ("<div style='text-align:center'>", TextAlign::Center), ("", TextAlign::Start),
    ] {
        let cell = align(&format!("{around}<table><tr><td>x</table>"), "", "td");
        assert_eq!(cell, want, "{around}");
        let header = align(&format!("{around}<table><tr><th>x</table>"), "", "th");
        assert_eq!(header, if want == TextAlign::Start { TextAlign::Center } else { want }, "{around}");
    }
    assert_eq!(align("<center><table>", "table { text-align: inherit }", "table"), TextAlign::Start);
    assert_eq!(align("<center><p>", "p { display: table }", "p"), TextAlign::CenterBlocks);
    // In the row, all count but the initial one.
    let header = |row: &str, css: &str| align(&format!("<table><tr {row}><th>x</table>"), css, "th");
    assert_eq!(header("style='text-align:start'", ""), TextAlign::Center);
    assert_eq!(header("style='text-align:right'", ""), TextAlign::Right);
    assert_eq!(header("align=left", ""), TextAlign::LeftBlocks);
    assert_eq!(header("", "th { text-align: start }"), TextAlign::Start);
    assert_eq!(header("align=right", "th { text-align: left }"), TextAlign::Left);
}

/// The style of a cell in `<table TABLE>`.
fn cell(table: &str, cell: &str) -> ComputedStyle {
    last(&format!("<table {table}><tr><td {cell}>x</table>"), "", "td")
}

#[test]
fn tables() {
    let table = |name, value| with("table", name, value);
    assert_eq!(table("width", "50%").width, Length::Percent(50.0));
    assert_eq!(table("height", "0").height, Length::Px(0.0));
    for zero in ["0", "0%", "x"] {
        assert_eq!(table("width", zero).width, Length::Auto, "{zero}");
        assert_eq!(cell("", &format!("width={zero} height={zero}")).width, Length::Auto, "{zero}");
        assert_eq!(cell("", &format!("width={zero} height={zero}")).height, Length::Auto, "{zero}");
    }
    assert_eq!(with("table", "bgcolor", "red").background_color, rgb(0xff0000));
    assert_eq!(table("cellspacing", "3").border_spacing, [3.0, 3.0]);
    assert_eq!(table("cellspacing", "").border_spacing, [2.0, 2.0]);
    assert_eq!(table("align", " Right").float, Float::Right);
    let center = table("align", "center");
    assert_eq!([center.margin_left, center.margin_right], [Length::Auto; 2]);
    assert_eq!(center.float, Float::None);
    for (tag, name) in [("tr", "height"), ("tbody", "height"), ("col", "width"), ("colgroup", "width")] {
        let s = last(&format!("<table><{tag} {name}=30></table>"), "", tag);
        assert!([s.width, s.height].contains(&Length::Px(30.0)), "{tag}");
    }
}

#[test]
fn borders_and_padding_of_cells() {
    // The attributes of the nearest table count. The one of a table in a cell is another one.
    let sides = |s: &ComputedStyle| [s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width];
    for (value, table, cells) in [("", 1.0, 1.0), ("x", 1.0, 1.0), ("4", 4.0, 1.0), ("0", 0.0, 0.0), ("3%", 3.0, 1.0)] {
        assert_eq!(sides(&with("table", "border", value)), [table; 4], "{value}");
        assert_eq!(sides(&cell(&format!("border='{value}'"), "")), [cells; 4], "{value}");
    }
    assert_eq!(cell("", "").padding_left, Length::Px(1.0));
    for (value, padding) in [("7", 7.0), ("0", 0.0), ("x", 0.0), ("5%", 5.0)] {
        assert_eq!(cell(&format!("cellpadding='{value}'"), "").padding_top, Length::Px(padding), "{value}");
    }
    for (value, [across, down]) in [("ALL", [1.0; 2]), ("rows", [1.0, 0.0]), ("cols", [0.0, 1.0]), ("none", [0.0; 2]), ("groups", [0.0; 2])] {
        for border in ["", "border=1"] {
            assert_eq!(sides(&cell(&format!("{border} rules='{value}'"), "")), [across, down, across, down], "{value}");
        }
        assert!(with("table", "rules", value).border_collapse, "{value}");
    }
    assert_eq!(sides(&cell("border=1 rules=x", "")), [1.0; 4]);
    assert!(!with("table", "rules", "x").border_collapse);
    let nested = last("<table border=1 cellpadding=9><tr><td><table><tr><td>x</table></table>", "", "td");
    assert_eq!((sides(&nested), nested.padding_left), ([0.0; 4], Length::Px(1.0)));
    let direct = last("<table border=1><thead><tr><th>x</table>", "", "th");
    assert_eq!(sides(&direct), [1.0; 4]);
    // Rules of the page are above these.
    let html = "<table border=1 cellpadding=9><tr><td>x</table>";
    let s = last(html, "td { padding: 2px; border: 0 }", "td");
    assert_eq!((sides(&s), s.padding_left), ([0.0; 4], Length::Px(2.0)));
}

#[test]
fn cells_that_share_a_style() {
    // Rows that are alike share theirs; the attributes of a table around them make a difference.
    let row = "<tr><td width=9>x</td></tr>";
    let html = format!("<div><table border=1>{row}{row}</table><table>{row}</table></div>");
    let (doc, t) = style(&html, "");
    let cells = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("td"));
    let widths: Vec<f32> = cells.map(|n| t.computed(n).border_top_width).collect();
    assert_eq!(widths, [1.0, 1.0, 0.0]);
}

#[test]
fn alignment_in_tables() {
    let align = |html: &str| last(html, "", "td").vertical_align;
    assert_eq!(align("<table><tr><td>x</table>"), VerticalAlign::Middle);
    for (value, want) in [
        ("TOP", VerticalAlign::Top), (" bottom", VerticalAlign::Bottom), ("center", VerticalAlign::Middle),
        ("baseline", VerticalAlign::Baseline), ("x", VerticalAlign::Middle),
    ] {
        for (tr, td) in [("", value), (value, "")] {
            assert_eq!(align(&format!("<table><tr valign='{tr}'><td valign='{td}'>x</table>")), want, "{value}");
        }
    }
    assert_eq!(align("<table><tbody valign=top><tr><td>x</table>"), VerticalAlign::Top);
    for (value, want) in [
        ("right", TextAlign::RightBlocks), ("middle", TextAlign::CenterBlocks), ("justify", TextAlign::Justify),
        ("char", TextAlign::Start),
    ] {
        assert_eq!(cell("", &format!("align={value}")).text_align, want, "{value}");
        let row = last(&format!("<table><tr align={value}><td>x</table>"), "", "td");
        assert_eq!(row.text_align, want, "{value}");
    }
    assert_eq!(cell("", "nowrap=no").white_space, WhiteSpace::Nowrap);
    assert_eq!(last("<table><caption>x</table>", "", "caption").text_align, TextAlign::CenterBlocks);
}

#[test]
fn list_types() {
    use ListStyleType::{Circle, Decimal, Disc, None, Square};
    for (value, ul, ol, li) in [
        ("disc", Disc, Decimal, Disc), ("CIRCLE", Circle, Decimal, Circle), ("square", Square, Decimal, Square),
        ("none", None, Decimal, None), ("1", Disc, Decimal, Decimal), ("decimal", Disc, Decimal, Disc),
        (" square", Disc, Decimal, Disc), ("", Disc, Decimal, Disc), ("inherit", Disc, Decimal, Disc),
        // Letters and roman numbers are not there yet.
        ("a", Disc, Decimal, Disc), ("I", Disc, Decimal, Disc),
    ] {
        assert_eq!(with("ul", "type", value).list_style_type, ul, "{value:?}");
        assert_eq!(with("ol", "type", value).list_style_type, ol, "{value:?}");
        let html = format!("<ul><li type='{value}'>x</ul>");
        assert_eq!(last(&html, "", "li").list_style_type, li, "{value:?}");
    }
    assert_eq!(last("<ol><li type=square>x</ol>", "", "li").list_style_type, Square);
}

#[test]
fn links() {
    let look = |html: &str, css: &str| {
        let s = last(html, css, "a");
        (s.color, s.text_decoration_line)
    };
    let underline = TextDecorationLine::UNDERLINE;
    for href in ["href=x", "href", "href='' name=x"] {
        assert_eq!(look(&format!("<a {href}>x</a>"), ""), (rgb(0x0000ee), underline), "{href}");
    }
    assert_eq!(look("<a name=x>x</a>", ""), (rgb(0), TextDecorationLine::NONE));
    // Every rule of the page is stronger, but what it inherits is not.
    assert_eq!(look("<a href=x>x</a>", "* { color: red }"), (rgb(0xff0000), underline));
    assert_eq!(look("<font color=red><a href=x>x</a></font>", ""), (rgb(0x0000ee), underline));
}

// --- `inherit`, `initial` and `unset` over the UA sheet and the attributes ---

#[test]
fn link_colors_of_the_page() {
    let gray = rgb(0x333333);
    let color = |rule: &str, attrs: &str| {
        last(&format!("<a href=x {attrs}>x</a>"), &format!("body {{ color: #333 }} {rule}"), "a").color
    };
    assert_eq!(color("a { color: inherit }", ""), gray);
    assert_eq!(color("a { color: UNSET }", ""), gray);
    assert_eq!(color("a { color: initial }", ""), rgb(0));
    assert_eq!(color("", "style='color: inherit'"), gray);
    // In the order of the cascade.
    assert_eq!(color("a { color: inherit } a { color: red }", ""), rgb(0xff0000));
    assert_eq!(color("a { color: red } a { color: inherit }", ""), gray);
    assert_eq!(color("a { color: inherit !important }", "style='color: red'"), gray);
    assert_eq!(color("a { color: red }", "style='color: inherit !important'"), gray);
    // Not a value of its own.
    assert_eq!(color("a { color: inherit red }", ""), rgb(0x0000ee));
}

#[test]
fn wide_keywords() {
    // The <div> has another value of each property than the initial one, and the element another than both.
    let around = "display: block; width: 1px; height: 2px; float: right; margin: 1px 2px 3px 4px; \
        padding: 5px 6px 7px 8px; border: 9px solid red; color: #010203; background: blue; font-size: 20px; \
        font-weight: 300; font-family: A; text-align: right; text-decoration: overline; list-style: square";
    let own = "display: flex; width: 11px; height: 12px; float: left; margin: 13px; padding: 14px; \
        border: 15px solid lime; color: aqua; background: teal; font-size: 30px; font-weight: 800; \
        font-family: B; text-align: center; text-decoration: underline; list-style: circle";
    // An inherited color is not one of its own, whatever it is.
    let with = |css: &str| ComputedStyle {
        own_color: false,
        ..last("<div><p>x</p></div>", &format!("div {{ {around} }} p {{ {own}; {css} }}"), "p")
    };
    // What a declaration that changes nothing else would give.
    let agree = |css: &str, plain: &str| assert_eq!(with(css), with(plain), "{css}");
    for (name, parent, initial, inherited) in [
        ("display", "block", "inline", false), ("width", "1px", "auto", false), ("height", "2px", "auto", false),
        ("float", "right", "none", false), ("margin", "1px 2px 3px 4px", "0", false),
        ("margin-top", "1px", "0", false), ("margin-right", "2px", "0", false),
        ("margin-bottom", "3px", "0", false), ("margin-left", "4px", "0", false),
        ("padding", "5px 6px 7px 8px", "0", false), ("padding-top", "5px", "0", false),
        ("padding-right", "6px", "0", false), ("padding-bottom", "7px", "0", false),
        ("padding-left", "8px", "0", false), ("border", "9px solid red", "medium none", false),
        ("border-width", "9px", "medium", false), ("border-style", "solid", "none", false),
        ("border-color", "red", "currentcolor", false), ("border-top-width", "9px", "medium", false),
        ("border-right-width", "9px", "medium", false), ("border-bottom-width", "9px", "medium", false),
        ("border-left-width", "9px", "medium", false), ("color", "#010203", "black", true),
        ("background", "blue", "transparent", false), ("background-color", "blue", "transparent", false),
        ("font-size", "20px", "medium", true), ("font-weight", "300", "400", true),
        ("text-align", "right", "start", true), ("text-decoration", "overline", "none", false),
        ("text-decoration-line", "overline", "none", false), ("list-style", "square", "disc", true),
        ("list-style-type", "square", "disc", true),
    ] {
        agree(&format!("{name}: inherit"), &format!("{name}: {parent}"));
        agree(&format!("{name}: initial"), &format!("{name}: {initial}"));
        agree(&format!("{name}: unset"), &format!("{name}: {}", if inherited { parent } else { initial }));
        agree(&format!("{name}: inherit 1"), "");
    }
    assert_eq!(*with("font-family: inherit").font_family, vec!["A"]);
    assert_eq!(*with("font-family: unset").font_family, vec!["A"]);
    assert_eq!(with("font-family: initial").font_family.len(), 0);
    // An `em` is of the size that the word gives.
    assert_eq!(with("width: 2em; font-size: inherit").width, Length::Px(40.0));
    // A name that only starts like one of these is nothing.
    agree("margin-topx: initial; marginx: initial; margin-: initial; padding-x: initial", "");
}

// --- the UA sheet ---

#[test]
fn ua_margins() {
    let (zero, em) = (Length::Px(0.0), Length::Px(16.0));
    for tag in ["blockquote", "figure"] {
        assert_eq!(margins(&plain(tag)), [em, Length::Px(40.0), em, Length::Px(40.0)], "{tag}");
    }
    // `monospace` alone is 13px.
    let small = Length::Px(13.0);
    for (tag, em) in [("dl", em), ("pre", small), ("listing", small), ("xmp", small), ("plaintext", small)] {
        assert_eq!(margins(&last(&format!("<{tag}>"), "", tag)), [em, zero, em, zero], "{tag}");
    }
    assert_eq!(margins(&plain("dd")), [zero, zero, zero, Length::Px(40.0)]);
    let hr = last("<hr>", "", "hr");
    assert_eq!(margins(&hr), [Length::Px(8.0), Length::Auto, Length::Px(8.0), Length::Auto]);
    assert_eq!((hr.border_top_width, hr.border_style[0], hr.border_color[0]), (1.0, BorderStyle::Solid, rgb(0x808080)));
}

#[test]
fn ua_lines() {
    for (tag, want) in [
        ("u", TextDecorationLine::UNDERLINE), ("ins", TextDecorationLine::UNDERLINE),
        ("s", TextDecorationLine::LINE_THROUGH), ("strike", TextDecorationLine::LINE_THROUGH),
        ("del", TextDecorationLine::LINE_THROUGH), ("b", TextDecorationLine::NONE),
    ] {
        assert_eq!(plain(tag).text_decoration_line, want, "{tag}");
    }
}

/// Every list in every list, in no or in every other one.
#[test]
fn ua_lists_in_lists() {
    let tags = ["ul", "ol", "menu", "dir", "dl"];
    for outer in ["", "ul", "ol", "menu", "dir", "dl"] {
        for around in tags {
            for tag in tags {
                let mut doc = Document::new();
                let mut at = doc.root();
                for name in [outer, "li", around, "li", tag] {
                    if !name.is_empty() {
                        let el = doc.create_element(name);
                        doc.append_child(at, el);
                        at = el;
                    }
                }
                let t = style_tree(&doc, &[]);
                let s = t.computed(at);
                let path = format!("{outer} {around} {tag}");
                assert_eq!([s.margin_top, s.margin_bottom], [Length::Px(0.0); 2], "{path}");
                // A <dl> neither has markers nor counts as a level of them.
                let level = [outer, around].iter().filter(|t| !matches!(**t, "" | "dl")).count();
                let want = match tag {
                    "ol" => ListStyleType::Decimal,
                    "dl" => continue,
                    _ => [ListStyleType::Disc, ListStyleType::Circle, ListStyleType::Square][level],
                };
                assert_eq!(s.list_style_type, want, "{path}");
            }
        }
    }
}

/// Sizes of <small> and <big>, and of the keywords, are those of Chrome.
#[test]
fn font_size_keywords() {
    for (parent, smaller, larger) in [(10.0, 10.0 / 1.2, 12.0), (16.0, 16.0 / 1.2, 19.2), (24.0, 20.0, 28.8)] {
        let css = format!("p {{ font-size: {parent}px }} i {{ font-size: SMALLER }} b {{ font-size: larger }}");
        for (tag, want) in [("small", smaller), ("i", smaller), ("big", larger), ("b", larger)] {
            let size = last(&format!("<p><{tag}>x"), &css, tag).font_size;
            assert!((size - want).abs() < 0.01, "{tag} in {parent}: {size}");
        }
        let twice = last("<p><small><small>x", &css, "small").font_size;
        assert!((twice - smaller / 1.2).abs() < 0.01, "{twice}");
        for (word, want) in [
            ("xx-small", 9.0),
            ("x-small", 10.0),
            ("small", 13.0),
            ("medium", 16.0),
            ("large", 18.0),
            ("x-large", 24.0),
            ("xx-large", 32.0),
            ("xxx-large", 48.0),
            ("huge", parent),
        ] {
            assert_eq!(last("<p><i>x", &format!("{css} i {{ font-size: inherit; font-size: {word} }}"), "i").font_size, want);
        }
    }
}

/// The color of the element `a`, as Chrome 159 computes it, and the page.
const LINKS: &str = r##"
rgb(0, 0, 238) | <a id=a href=x>
rgb(255, 0, 0) | <body link=#ff0000 vlink=lime alink=blue text=#123456><a id=a href=x>
rgb(15, 0, 0) | <body link=f00><a id=a href=x>
rgb(192, 0, 0) | <body link=chucknorris><a id=a href=x>
rgb(255, 0, 0) | <body link=' Red '><a id=a href=x>
rgb(0, 0, 238) | <body link=''><a id=a href=x>
rgb(0, 0, 238) | <body link=transparent><a id=a href=x>
rgb(0, 0, 255) | <body link=red text=blue><a id=a>
rgb(255, 0, 0) | <body link=red text=blue><a href=x><b id=a>
rgb(255, 0, 0) | <body link=red text=blue><font color=lime><a id=a href=x>
rgb(0, 128, 0) | <style>a{color:green}</style><body link=red><a id=a href=x>
rgb(0, 128, 0) | <style>:where(a){color:green}</style><body link=red><a id=a href=x>
rgb(0, 128, 0) | <style>*{color:green}</style><body link=red><a id=a href=x>
rgb(0, 0, 255) | <style>a{color:inherit}</style><body link=red text=blue><a id=a href=x>
rgb(0, 0, 0) | <style>a{color:initial}</style><body link=red text=blue><a id=a href=x>
rgb(255, 0, 0) | <style>body{color:green}</style><body link=red text=blue><a id=a href=x>
rgb(0, 0, 238) | <div link=red><a id=a href=x>
rgb(255, 0, 0) | <body link=red><p><body link=blue><a id=a href=x>
rgb(255, 0, 0) | quirks:<body link=ff0000 text=lime><table><tr><td><a id=a href=x>
"##;

#[test]
fn body_has_the_color_of_links() {
    for case in LINKS.trim().lines() {
        let (color, page) = case.split_once(" | ").unwrap();
        let page = match page.strip_prefix("quirks:") {
            Some(page) => page.to_string(),
            None => format!("<!DOCTYPE html>{page}"),
        };
        let doc = starfish_html::parse(&page);
        let css = page.split_once("<style>").and_then(|(_, s)| s.split_once("</style>"));
        let tree = style_tree(&doc, &[parse_stylesheet(css.map_or("", |(css, _)| css))]);
        let mut nodes = (0..doc.len()).map(NodeId::from_index);
        let a = nodes.find(|n| doc.get_attribute(*n, "id") == Some("a")).unwrap();
        let Rgba { r, g, b, .. } = tree.computed(a).color;
        assert_eq!(format!("rgb({r}, {g}, {b})"), color, "{case}");
    }
}
