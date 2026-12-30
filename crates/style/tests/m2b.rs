// Ported from starfish-rs crates/style/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The properties of M2B: borders of each side, `font`, those of one word, and the words that all
//! properties take.

use std::fmt::Debug;

use starfish_css::{Media, parse_stylesheet};
use starfish_dom::{Document, NodeId};
use starfish_html::parse;
use starfish_style::*;

fn style(html: &str, css: &str) -> (Document, StyledTree) {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let tree = style_tree(&doc, &[parse_stylesheet(css)]);
    (doc, tree)
}

fn first(doc: &Document, is_it: impl Fn(NodeId) -> bool) -> NodeId {
    (0..doc.len()).map(NodeId::from_index).find(|n| is_it(*n)).expect("no such element")
}

/// The style of the first element with this tag.
fn of(html: &str, css: &str, tag: &str) -> ComputedStyle {
    let (doc, t) = style(html, css);
    t.computed(first(&doc, |n| doc.tag_name(n) == Some(tag))).clone()
}

/// The `<p>` of a `<div>`.
fn p(css: &str) -> ComputedStyle {
    of("<div><p>x</p></div>", css, "p")
}

fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
const GREEN: Rgba = Rgba { r: 0, g: 128, b: 0, a: 255 };
const BLUE: Rgba = Rgba { r: 0, g: 0, b: 255, a: 255 };
const BLACK: Rgba = Rgba { r: 0, g: 0, b: 0, a: 255 };

fn border_widths(s: &ComputedStyle) -> [f32; 4] {
    [s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width]
}

// --- of starfish-rs, whose border styles are all `Solid` here ---

#[test]
fn border_side_shorthand_sets_only_that_side() {
    let p = p("p { border-top: 4px solid red }");
    assert_eq!(border_widths(&p), [4.0, 0.0, 0.0, 0.0]);
    assert_eq!(p.border_style[0], BorderStyle::Solid);
    assert_eq!(p.border_style[1..], [BorderStyle::None; 3]);
    assert_eq!(p.border_color[0], RED);
}

#[test]
fn border_style_none_side_has_no_width() {
    let p = p("p { border-width: 2px; border-style: solid none }");
    assert_eq!(border_widths(&p), [2.0, 0.0, 2.0, 0.0]);
}

#[test]
fn border_side_values_and_longhands() {
    let p = p("p { color: red; border: 1px solid; border-color: red green blue black; \
               border-bottom-style: dashed; border-left-width: thick }");
    assert_eq!(p.border_color, [RED, GREEN, BLUE, BLACK]);
    assert_eq!(p.border_style[2], BorderStyle::Solid);
    assert_eq!(border_widths(&p), [1.0, 1.0, 1.0, 5.0]);
}

#[test]
fn border_side_shorthand_resets_omitted_parts() {
    // Omitted width → medium (3px), omitted color → currentColor.
    let p = p("p { color: red; border: 2px dashed blue; border-left: solid }");
    assert_eq!(border_widths(&p), [2.0, 2.0, 2.0, 3.0]);
    assert_eq!(p.border_color, [BLUE, BLUE, BLUE, RED]);
}

#[test]
fn border_side_longhands_take_css_wide_keywords() {
    let p = p("div { color: blue; border-left: 3px solid red } \
               p { color: green; border-left-style: solid; border-left-color: inherit; \
               border-left-width: inherit; border-top: 2px solid blue; border-top-color: initial }");
    assert_eq!(p.border_left_width, 3.0);
    // Inherited left color; the initial top color is currentColor.
    assert_eq!(p.border_color, [GREEN, GREEN, GREEN, RED]);
}

#[test]
fn visibility_keywords() {
    let vis = |decl: &str| p(&format!("p {{ {decl} }}")).visible;
    assert!(vis("color: black"));
    assert!(!vis("visibility: hidden"));
    assert!(!vis("visibility: collapse"));
    assert!(!vis("visibility: HIDDEN"));
    assert!(vis("visibility: hidden; visibility: visible"));
    // Invalid values are ignored: the earlier declaration stands.
    assert!(!vis("visibility: hidden; visibility: none"));
    assert!(!vis("visibility: hidden; visibility: 1"));
    assert!(vis("visibility: hidden visible"));
}

#[test]
fn visibility_inherits_and_overrides() {
    let html = "<div><p><span>x</span><b>y</b><i>z</i></p></div>";
    let css = "div { visibility: hidden } span { visibility: visible } \
               b { visibility: inherit } i { visibility: initial }";
    assert_eq!(["p", "span", "b", "i"].map(|tag| of(html, css, tag).visible), [false, true, false, true]);
}

#[test]
fn visibility_important_beats_higher_specificity() {
    let css = "#m { visibility: visible } .c { visibility: hidden !important }";
    assert!(!of("<p id='m' class='c'>x</p>", css, "p").visible);
}

#[test]
fn visibility_inherit_overrides_a_lower_priority_rule() {
    let css = "div { visibility: hidden } p { visibility: visible } #c { visibility: inherit }";
    assert!(!of("<div><p id='c'>x</p></div>", css, "p").visible);
}

#[test]
fn font_shorthand_sets_every_longhand() {
    let s = p("p { font: italic bold 12px/2 monospace }");
    assert_eq!((s.italic, s.font_weight, s.font_size), (true, FontWeight(700), 12.0));
    assert_eq!(s.line_height, LineHeight::Number(2.0));
    assert_eq!(*s.font_family, ["monospace"]);

    let s = p("p { font: normal small-caps 600 condensed 14px Georgia }");
    assert_eq!((s.italic, s.font_weight, s.font_size), (false, FontWeight(600), 14.0));
    assert_eq!(*s.font_family, ["Georgia"]);

    let s = p("p { font: oblique 10deg 14px x }");
    assert_eq!((s.italic, s.font_size), (true, 14.0));

    let longhand = p("p { font-family: \"Helvetica Neue\", Arial, sans-serif }");
    let s = p("p { font: 12px \"Helvetica Neue\", Arial, sans-serif }");
    assert_eq!(s.font_family.len(), 3);
    assert_eq!(s.font_family, longhand.font_family);
}

#[test]
fn font_shorthand_resets_omitted_longhands() {
    let s = p("p { font-weight: bold; font-style: italic; line-height: 3; font: 20px serif }");
    assert_eq!((s.font_weight, s.italic, s.line_height), (FontWeight(400), false, LineHeight::Normal));
    // The parent's values are reset too, not inherited.
    let s = p("div { font-weight: bold; line-height: 3 } p { font: 20px serif }");
    assert_eq!((s.font_weight, s.line_height), (FontWeight(400), LineHeight::Normal));
}

#[test]
fn font_shorthand_size_follows_cascade_order() {
    assert_eq!(p("p { font: 20px serif; font-size: 10px }").font_size, 10.0);
    assert_eq!(p("p { font-size: 10px; font: 20px serif }").font_size, 20.0);
    let s = p("p { font-size: 10px !important; font: 20px serif }");
    assert_eq!((s.font_size, s.font_family[0].as_str()), (10.0, "serif"));
    // A later longhand survives the shorthand's second application.
    let s = p("p { font: bold 20px serif; font-weight: 300; font-size: 10px }");
    assert_eq!((s.font_weight, s.font_size), (FontWeight(300), 10.0));
}

#[test]
fn font_shorthand_size_units_and_em_basis() {
    assert_eq!(p("p { font: 20px serif; width: 2em }").width, Length::Px(40.0));
    assert_eq!(p("div { font-size: 10px } p { font: 2em serif }").font_size, 20.0);
    assert_eq!(p("div { font-size: 10px } p { font: 150% serif }").font_size, 15.0);
    assert_eq!(p("div { font-size: 10px } p { font: larger serif }").font_size, 12.0);
    assert_eq!(p("p { font: x-large serif }").font_size, 24.0);
    // An `em` line-height resolves against the shorthand's size.
    assert_eq!(p("p { font: 20px/1.5em serif }").line_height, LineHeight::Px(30.0));
}

#[test]
fn font_shorthand_invalid_is_ignored() {
    for bad in ["bold", "12px", "serif 12px", "12px/x serif", "12px serif 4px"] {
        let s = p(&format!("p {{ font-size: 30px; font-weight: bold; font-family: Arial; font: {bad} }}"));
        assert_eq!((s.font_size, s.font_weight), (30.0, FontWeight(700)), "{bad}");
        assert_eq!(*s.font_family, ["Arial"], "{bad}");
    }
}

#[test]
fn font_shorthand_system_and_css_wide_keywords() {
    let init = ComputedStyle::initial();
    let s = p("div { font: italic 20px serif } p { font-weight: bold; font: caption }");
    assert_eq!((s.font_size, s.font_weight, s.italic), (init.font_size, init.font_weight, init.italic));
    assert_eq!(s.font_family, init.font_family);

    let s = p("div { font: italic 20px serif } p { font: initial }");
    assert_eq!((s.font_size, s.italic), (init.font_size, init.italic));
    assert_eq!(s.font_family, init.font_family);

    // `font: inherit` undoes a control's own font rules.
    let css = "div { font: italic 20px/2 serif } \
               input { font-size: 13px; font-family: Arial; font-style: normal; font: inherit }";
    let i = of("<div><input></div>", css, "input");
    assert_eq!((i.font_size, i.italic, i.line_height), (20.0, true, LineHeight::Number(2.0)));
    assert_eq!(*i.font_family, ["serif"]);
}

#[test]
fn text_transform_values_and_inherit() {
    for (kw, want) in [
        ("uppercase", TextTransform::Uppercase),
        ("lowercase", TextTransform::Lowercase),
        ("capitalize", TextTransform::Capitalize),
        ("none", TextTransform::None),
    ] {
        assert_eq!(p(&format!("p {{ text-transform: {kw} }}")).text_transform, want);
    }
    assert_eq!(p("div { text-transform: uppercase }").text_transform, TextTransform::Uppercase);
}

#[test]
fn white_space_values_and_inherit() {
    for (kw, want) in [
        ("normal", WhiteSpace::Normal),
        ("pre", WhiteSpace::Pre),
        ("nowrap", WhiteSpace::Nowrap),
        ("pre-wrap", WhiteSpace::PreWrap),
        ("pre-line", WhiteSpace::PreLine),
        // There is no value of its own for it here.
        ("break-spaces", WhiteSpace::PreWrap),
    ] {
        assert_eq!(p(&format!("p {{ white-space: {kw} }}")).white_space, want);
    }
    assert_eq!(p("div { white-space: pre }").white_space, WhiteSpace::Pre);
}

#[test]
fn border_spacing_one_and_two_lengths() {
    assert_eq!(p("p { border-spacing: 4px }").border_spacing, [4.0, 4.0]);
    assert_eq!(p("p { border-spacing: 4px 8px }").border_spacing, [4.0, 8.0]);
}

#[test]
fn border_spacing_inherits_to_descendant() {
    let html = "<table><tr><td>x</td></tr></table>";
    for tag in ["table", "td"] {
        assert_eq!(of(html, "table { border-spacing: 6px }", tag).border_spacing, [6.0, 6.0]);
        assert_eq!(of(html, "", tag).border_spacing, [2.0, 2.0]);
    }
}

#[test]
fn border_collapse_values() {
    assert!(p("p { border-collapse: collapse }").border_collapse);
    // default Separate.
    assert!(!p("p { color: red }").border_collapse);
}

#[test]
fn vertical_align_values_and_ua_defaults() {
    let html = "<table><tr><td id=td>x</td></tr></table><sub id=sub>x</sub>\
                <span id=len>x</span><span id=pct>x</span><img id=mid>";
    let css = "#len{vertical-align:-2px} #pct{vertical-align:50%} #mid{vertical-align:middle}";
    let (doc, t) = style(html, css);
    let s = |id: &str| t.computed(first(&doc, |n| doc.get_attribute(n, "id") == Some(id))).vertical_align;
    // td inherits `middle` from its row (UA).
    assert_eq!(s("td"), VerticalAlign::Middle);
    assert_eq!(s("sub"), VerticalAlign::Sub);
    assert_eq!(s("len"), VerticalAlign::Length(Length::Px(-2.0)));
    assert_eq!(s("pct"), VerticalAlign::Length(Length::Percent(50.0)));
    assert_eq!(s("mid"), VerticalAlign::Middle);
}

// --- values ---

/// Checks what `property` gives in `read` after `before`, which stays if a value is invalid. What is valid
/// is what Chrome 159 says, but for the values named as not supported.
fn check<T: PartialEq + Debug>(
    property: &str,
    before: &str,
    read: impl Fn(&ComputedStyle) -> T,
    valid: &[(&str, T)],
    invalid: &[&str],
) {
    let with = |css: &str| read(&p(&format!("p {{ font-size: 20px; border: 1px solid; {property}: {before}; {css} }}")));
    let old = with("");
    for (value, want) in valid {
        assert_eq!(with(&format!("{property}: {value}")), *want, "{property}: {value}");
        assert_ne!(*want, old, "{property}: {value} would not show");
    }
    for value in invalid {
        assert_eq!(with(&format!("{property}: {value}")), old, "{property}: {value}");
    }
}

#[test]
fn values_of_one_word() {
    check("font-style", "normal", |s| s.italic, &[
        ("ITALIC", true), ("oblique", true), ("oblique 10deg", true), ("oblique -90deg", true),
    ], &["bold", "italic 10deg", "oblique 10", "oblique 91deg", "italic italic"]);
    check("font-style", "italic", |s| s.italic, &[("normal", false), ("oblique 0deg", false)], &["normal italic"]);
    let weight = [("1", FontWeight(1)), ("1000", FontWeight(1000)), ("450.5", FontWeight(450)), ("bold", FontWeight(700))];
    check("font-weight", "300", |s| s.font_weight, &weight, &["0", "1001", "-1", "1px", "bold bold"]);
    check("word-break", "break-all", |s| s.word_break, &[
        ("normal", WordBreak::Normal), ("keep-all", WordBreak::KeepAll), ("break-word", WordBreak::Normal),
    ], &["break", "auto-phrase" /* Not supported. */]);
    assert_eq!(p("p { word-break: break-word }").overflow_wrap, OverflowWrap::Anywhere);
    for name in ["overflow-wrap", "word-wrap"] {
        let words = [("break-word", OverflowWrap::BreakWord), ("anywhere", OverflowWrap::Anywhere)];
        check(name, "normal", |s| s.overflow_wrap, &words, &["any", "normal normal"]);
    }
    check("letter-spacing", "7px", |s| s.letter_spacing, &[("normal", 0.0), ("-1px", -1.0), (".1em", 2.0), ("0", 0.0)], &[
        "2", "1px 2px", "none", "auto", "5%", // Not supported.
    ]);
    let indents = [("0", Length::Px(0.0)), ("-10px", Length::Px(-10.0)), ("5%", Length::Percent(5.0))];
    let bad = ["10", "10px 5px", "hanging", "auto", "10px hanging" /* Not supported. */];
    check("text-indent", "7px", |s| s.text_indent, &indents, &bad);
    check("table-layout", "auto", |s| s.table_fixed, &[("FIXED", true)], &["none", "fixed fixed"]);
    let looks = [("button", true), ("textfield", true), ("AUTO", true)];
    check("appearance", "none", |s| s.native, &looks, &["5px", "auto auto"]);
    check("-webkit-appearance", "none", |s| s.native, &looks, &["5px", "auto auto"]);
    check("border-collapse", "collapse", |s| s.border_collapse, &[("separate", false)], &["none"]);
    check("border-spacing", "7px", |s| s.border_spacing, &[("0", [0.0; 2]), ("1em 2px", [20.0, 2.0])], &[
        "5%", "-1px", "4px -1px", "4", "1px 2px 3px", "4px, 8px", "auto",
    ]);
    check("text-transform", "uppercase", |s| s.text_transform, &[], &["full-width", "lowercase uppercase"]);
    // Not supported: two words, and `preserve`.
    check("white-space", "pre", |s| s.white_space, &[], &["pre pre", "wrap", "preserve nowrap"]);
    let aligns = [
        ("start", TextAlign::Start), ("END", TextAlign::Right), ("-webkit-left", TextAlign::LeftBlocks),
        ("-webkit-right", TextAlign::RightBlocks), ("-webkit-center", TextAlign::CenterBlocks),
    ];
    check("text-align", "justify", |s| s.text_align, &aligns, &["middle", "match-parent", "left right"]);
    let words = [
        ("sub", VerticalAlign::Sub), ("super", VerticalAlign::Super), ("text-top", VerticalAlign::TextTop),
        ("text-bottom", VerticalAlign::TextBottom), ("top", VerticalAlign::Top), ("bottom", VerticalAlign::Bottom),
        ("baseline", VerticalAlign::Baseline), ("1em", VerticalAlign::Length(Length::Px(20.0))),
    ];
    check("vertical-align", "middle", |s| s.vertical_align, &words, &["5", "center", "top bottom", "auto"]);
}

#[test]
fn table_displays() {
    use Display::*;
    check("display", "none", |s| s.display, &[
        ("table", Table), ("inline-table", InlineTable), ("table-caption", TableCaption),
        ("table-header-group", TableHeaderGroup), ("table-row-group", TableRowGroup),
        ("table-footer-group", TableFooterGroup), ("table-row", TableRow), ("TABLE-CELL", TableCell),
        ("table-column-group", TableColumnGroup), ("table-column", TableColumn),
    ], &["table table", "list-item" /* Not supported. */]);
}

#[test]
fn z_index_values() {
    check("z-index", "7", |s| s.z_index, &[
        ("auto", None), ("0", Some(0)), ("-5", Some(-5)), ("+3", Some(3)), ("99999999999", Some(i32::MAX)),
        ("-99999999999", Some(i32::MIN)), ("2147483647", Some(i32::MAX)),
    ], &["1.5", "5px", "1 2", "none", "50%"]);
}

#[test]
fn order_values() {
    check("order", "7", |s| s.order, &[
        ("0", 0), ("-5", -5), ("+3", 3), ("99999999999", i32::MAX), ("-99999999999", i32::MIN), ("calc(1 + 1)", 2),
        ("var(--no, 4)", 4),
    ], &["1.5", "5px", "1 2", "auto", "none", "50%", "calc(1px)"]);
    let order = |css: &str| p(&format!("div {{ order: 5 }} p {{ order: 7; {css} }}")).order;
    assert_eq!(["", "order: inherit", "order: initial", "order: unset", "all: initial"].map(order), [7, 5, 0, 0, 0]);
    assert_eq!(p("div { order: 5 }").order, 0);
}

#[test]
fn numbers_too_large_for_a_float() {
    assert_eq!(p(&format!("p {{ z-index: {} }}", "9".repeat(50))).z_index, Some(i32::MAX));
}

#[test]
fn an_inherited_shadow_keeps_its_color() {
    let s = p("div { box-shadow: 2px 2px red } p { color: blue; box-shadow: 1px 1px; box-shadow: inherit }");
    assert_eq!(s.box_shadow.map(|b| (b.offset_x, b.color)), Some((2.0, RED)));
}

#[test]
fn overflow_values() {
    let read = |s: &ComputedStyle| s.overflow == Overflow::Hidden;
    for cut in ["hidden", "SCROLL", "auto", "clip", "overlay", "hidden visible", "visible hidden"] {
        check("overflow", "visible", read, &[(cut, true)], &["none", "hidden hidden hidden"]);
    }
    check("overflow", "hidden", read, &[("visible", false), ("visible visible", false)], &["none"]);
    for (css, cuts) in [
        ("overflow-x: hidden", true),
        ("overflow-y: auto", true),
        ("overflow-x: hidden; overflow-y: visible", true),
        ("overflow-x: hidden; overflow-x: visible", false),
        ("overflow: hidden; overflow-x: visible", true),
        ("overflow: hidden; overflow-x: visible; overflow-y: visible", false),
        ("overflow-x: hidden hidden", false),
    ] {
        assert_eq!(read(&p(&format!("p {{ {css} }}"))), cuts, "{css}");
    }
}

#[test]
fn border_values() {
    let read = |s: &ComputedStyle| (s.border_top_width, s.border_style[0], s.border_color[0], s.border_right_width);
    let solid = BorderStyle::Solid;
    check("border-top", "7px solid blue", read, &[
        ("4px solid red", (4.0, solid, RED, 1.0)), ("solid", (3.0, solid, BLACK, 1.0)),
        ("red solid", (3.0, solid, RED, 1.0)), ("none", (0.0, BorderStyle::None, BLACK, 1.0)),
        ("red", (0.0, BorderStyle::None, RED, 1.0)), ("0", (0.0, BorderStyle::None, BLACK, 1.0)),
        ("dashed thick #010203", (5.0, solid, rgb(1, 2, 3), 1.0)),
        // A color that is not known must not cost the border.
        ("1px solid oklch(1 0 0)", (1.0, solid, BLACK, 1.0)),
    ], &[
        "2px 3px solid", "solid dashed", "solid red blue", "bogus", "-1px solid", "5% solid", "solid, red", "1 solid",
    ]);
    let styles = |s: &ComputedStyle| s.border_style.map(|line| line == solid);
    check("border-style", "none", styles, &[
        ("solid none", [true, false, true, false]), ("none dotted hidden", [false, true, false, true]),
        ("none none none ridge", [false, false, false, true]),
    ], &["solid none none none none", "solid bogus", "solid, none"]);
    let colors = |s: &ComputedStyle| s.border_color;
    check("border-color", "lime", colors, &[
        ("red green", [RED, GREEN, RED, GREEN]), ("red currentcolor blue", [RED, BLACK, BLUE, BLACK]),
    ], &["red green blue black white", "red bogus", "red, blue", "none", "oklch(1 0 0)" /* Not supported. */]);
    for (i, side) in ["top", "right", "bottom", "left"].into_iter().enumerate() {
        let widths = |v: f32| std::array::from_fn(|j| if i == j { v } else { 1.0 });
        let bad = ["1", "-1px", "5%", "1px 2px", "red"];
        check(&format!("border-{side}-width"), "7px", border_widths, &[("1em", widths(20.0)), ("0", widths(0.0))], &bad);
        check(&format!("border-{side}-style"), "solid", border_widths, &[("none", widths(0.0))], &["solid solid", "wavy"]);
        let want = std::array::from_fn(|j| if i == j { RED } else { BLACK });
        check(&format!("border-{side}-color"), "blue", colors, &[("red", want)], &["red blue", "none", "1px"]);
    }
    // These are not sides.
    assert_eq!(border_widths(&p("p { border-blocks: 1px solid; border-tops: 1px solid; border-top-: 1px solid }")), [0.0; 4]);
}

#[test]
fn font_values() {
    let read = |s: &ComputedStyle| (s.italic, s.font_weight.0, s.font_size, s.line_height, s.font_family.join("|"));
    let (normal, number) = (LineHeight::Normal, LineHeight::Number(2.0));
    let a = || "a".to_string();
    check("font", "italic 7px kept", read, &[
        ("12px a", (false, 400, 12.0, normal, a())),
        ("normal normal normal normal 12px a", (false, 400, 12.0, normal, a())),
        ("italic normal bold 12px a", (true, 700, 12.0, normal, a())),
        ("1000 12px / 2 a", (false, 1000, 12.0, number, a())),
        ("12px/normal a", (false, 400, 12.0, normal, a())),
        ("12px/150% a", (false, 400, 12.0, LineHeight::Px(18.0), a())),
        ("12pt/1 a", (false, 400, 16.0, LineHeight::Number(1.0), a())),
        ("0 a", (false, 400, 0.0, normal, a())),
        ("12px/2 bold a", (false, 400, 12.0, number, "bold a".to_string())),
        // Words that are colors elsewhere.
        ("12px Red Hat, 'b, c',d", (false, 400, 12.0, normal, "Red Hat|b, c|d".to_string())),
        ("calc(100 * 7) calc(10px + 2px)/calc(1 + 1) a", (false, 700, 12.0, number, a())),
        ("MENU", (false, 400, 16.0, normal, String::new())),
    ], &[
        "normal normal normal normal normal 12px a", "italic italic 12px a", "bold 600 12px a", "oblique 100deg 14px x",
        "-1px a", "12 a", "1001 12px a", "0 12px a", "12px/-1 a", "12px a,", "12px 'a' b", "12px inherit",
        "12px a, inherit", "all-small-caps 12px a", "50% 12px a", "12px 2", "caption a", "12px/2,a", "12px/", "12px/2",
        "italic a", "italic", "12px,a", "x", "calc(10px + 5) a",
    ]);
}

/// A property with a value that is not the initial one.
const ALL: &[(&str, &str)] = &[
    ("display", "table-cell"), ("box-sizing", "border-box"), ("width", "1px"), ("height", "1px"), ("min-width", "1px"),
    ("min-height", "1px"), ("max-width", "1px"), ("max-height", "1px"), ("position", "relative"), ("float", "left"),
    ("clear", "both"), ("top", "1px"), ("right", "1px"), ("bottom", "1px"), ("left", "1px"),
    ("flex-direction", "column"), ("flex-wrap", "wrap"), ("justify-content", "center"), ("align-items", "center"),
    ("align-self", "center"), ("flex-grow", "2"), ("flex-shrink", "2"), ("flex-basis", "1px"), ("flex", "2 3 1px"), ("order", "1"),
    ("row-gap", "1px"), ("column-gap", "1px"), ("gap", "1px 2px"), ("margin-top", "1px"), ("margin-right", "1px"),
    ("margin-bottom", "1px"), ("margin-left", "1px"), ("margin", "1px 2px 3px 4px"), ("padding-top", "1px"),
    ("padding-right", "1px"), ("padding-bottom", "1px"), ("padding-left", "1px"), ("padding", "1px 2px 3px 4px"),
    ("border-top-width", "1px"), ("border-right-width", "1px"), ("border-bottom-width", "1px"),
    ("border-left-width", "1px"), ("border-width", "1px 2px 4px 5px"), ("border-top-style", "none"),
    ("border-right-style", "none"), ("border-bottom-style", "none"), ("border-left-style", "none"),
    ("border-style", "none solid"), ("border-top-color", "red"), ("border-right-color", "red"),
    ("border-bottom-color", "red"), ("border-left-color", "red"), ("border-color", "red green blue lime"),
    ("border-top", "1px solid red"), ("border-right", "1px solid red"), ("border-bottom", "1px solid red"),
    ("border-left", "1px solid red"), ("border", "1px solid red"), ("border-radius", "1px 2px"), ("color", "red"),
    ("background", "linear-gradient(red, blue) red"), ("background-color", "red"),
    ("background-image", "linear-gradient(red, blue)"), ("box-shadow", "1px 1px red"), ("opacity", ".5"),
    ("font-size", "10px"), ("font", "italic bold 10px/2 a"), ("font-style", "italic"), ("font-weight", "bold"),
    ("line-height", "2"), ("font-family", "a, b"), ("text-align", "right"), ("text-decoration", "underline"),
    ("text-decoration-line", "underline"), ("list-style", "square"), ("list-style-type", "square"),
    ("visibility", "hidden"), ("white-space", "pre"), ("text-transform", "uppercase"), ("word-break", "break-all"),
    ("overflow-wrap", "anywhere"), ("word-wrap", "anywhere"), ("letter-spacing", "1px"), ("text-indent", "1px"),
    ("vertical-align", "top"), ("z-index", "1"), ("overflow", "hidden"), ("overflow-x", "hidden"),
    ("overflow-y", "hidden"), ("table-layout", "fixed"), ("appearance", "auto"),
    ("-webkit-appearance", "auto"), ("border-collapse", "collapse"), ("border-spacing", "1px 2px"),
    ("fill", "red"), ("fill-opacity", ".5"), ("fill-rule", "evenodd"), ("transform", "scale(2)"), ("-webkit-transform", "translateX(2px)"),
    ("stroke", "red"), ("stroke-opacity", ".5"), ("stroke-width", "2"), ("stroke-linecap", "round"),
    ("stroke-linejoin", "bevel"), ("stroke-miterlimit", "2"),
];

#[test]
fn the_color_can_be_currentcolor() {
    let color = |css: &str| of("<div><a href=x>x</a></div>", &format!("div {{ color: red }} {css}"), "a").color;
    assert_eq!(color(""), rgb(0, 0, 238));
    assert_eq!(color("a { color: currentcolor }"), RED);
    assert_eq!(color("a { color: blue; color: CurrentColor }"), RED);
    assert_eq!(color("a { color: currentcolor !important; color: blue }"), RED);
    assert_eq!(color("a { color: blue; color: currentcolor red }"), BLUE);
    assert_eq!(color("a { color: blue; color: var(--no) }"), RED);
    assert_eq!(color("a { color: blue; color: var(--no, 1px) }"), RED);
    assert_eq!(color("a { color: var(--no, currentcolor) }"), RED);
}

/// The child has its own currentColor, not that of the parent.
#[test]
fn a_border_inherits_currentcolor() {
    let colors = |css: &str| {
        let css = format!("div {{ color: red }} b {{ color: blue }} {css}");
        of("<div><p><b>x</b></p></div>", &css, "b").border_color
    };
    assert_eq!(colors("div, p, b { border: inherit } div { border: 1px solid }"), [BLUE; 4]);
    let css = "p { border: 1px solid; border-left-color: lime } b { border-style: solid; border-color: inherit }";
    assert_eq!(colors(css), [BLUE, BLUE, BLUE, rgb(0, 255, 0)]);
    let css = "p { border: 1px solid red; border-top-color: currentcolor } b { border: inherit }";
    assert_eq!(colors(css), [BLUE, RED, RED, RED]);
}

/// `all` is as each property on its own.
#[test]
fn all_sets_every_property() {
    let html = "<div><h2 style='--x: 5px'>x</h2></div>";
    let parent = "div { color: red; font: italic 20px monospace; letter-spacing: 3px; border: 2px solid; overflow: hidden; \
                  background: currentcolor; width: 50px; text-decoration: underline; line-height: 2; box-shadow: 1px 1px lime; \
                  fill: lime; fill-opacity: .2; fill-rule: evenodd; transform: scale(3); \
                  stroke: lime; stroke-opacity: .2; stroke-width: 3; stroke-linecap: square; stroke-linejoin: round; \
                  stroke-miterlimit: 3 }";
    let values: String = ALL.iter().map(|(name, value)| format!("{name}: {value};")).collect();
    let own = format!("h2 {{ --y: 1; {values} }}");
    for word in ["inherit", "initial", "unset"] {
        let each: String = ALL.iter().map(|(name, _)| format!("{name}: {word};")).collect();
        let want = of(html, &format!("{parent} {own} h2 {{ {each} }}"), "h2");
        for all in [word, &word.to_uppercase(), &format!("var(--no, {word})")] {
            assert_eq!(of(html, &format!("{parent} {own} h2 {{ all: {all} }}"), "h2"), want, "{all}");
        }
        assert_eq!(want.custom.as_ref().and_then(|c| c.get("--y")), Some("1"));
        assert_eq!(want.decorations.map_or(0, |d| d.len()), if word == "inherit" { 2 } else { 1 });
    }
    // The same for a `var()` without a value, or with one that is no keyword.
    let unset = of(html, &format!("{parent} {own} h2 {{ all: unset }}"), "h2");
    for all in ["var(--no)", "var(--x)", "var(--no, currentcolor)"] {
        assert_eq!(of(html, &format!("{parent} {own} h2 {{ all: {all} }}"), "h2"), unset, "{all}");
    }
    // Without one these are invalid.
    let without = of(html, &format!("{parent} {own}"), "h2");
    for all in ["red", "currentcolor", "1px", "unset unset", "none"] {
        assert_eq!(of(html, &format!("{parent} {own} h2 {{ all: {all} }}"), "h2"), without, "{all}");
    }
}

/// As in Chrome, where they have a size without `display: inline-block`.
#[test]
fn an_inline_control_is_an_inline_block() {
    let display = |html: &str, css: &str, tag: &str| of(html, css, tag).display;
    for tag in ["button", "input", "select", "textarea"] {
        let html = format!("<u><{tag}>");
        for css in ["all: unset", "all: initial", "all: inherit", "display: inline"] {
            assert_eq!(display(&html, &format!("{tag} {{ {css} }}"), tag), Display::InlineBlock, "{tag} {css}");
        }
        for (css, want) in [("block", Display::Block), ("none", Display::None), ("inline-flex", Display::InlineFlex)] {
            assert_eq!(display(&html, &format!("{tag} {{ all: unset; display: {css} }}"), tag), want, "{tag} {css}");
        }
        // The line of the <u> goes into it, but not into a real inline-block.
        let lines = |css: &str| of(&html, &format!("{tag} {{ {css} }}"), tag).decorations.map_or(0, |d| d.len());
        assert_eq!((lines("all: unset"), lines("")), (1, 0), "{tag}");
    }
    assert_eq!(display("<label>x", "label { all: unset }", "label"), Display::Inline);
    let css = "button { all: unset } button::before { content: 'a'; display: inline }";
    let mut doc = parse("<button>x</button>");
    let t = style_page(&mut doc, &[parse_stylesheet(css)], &Media::default());
    assert_eq!(t.computed(first(&doc, |n| doc.tag_name(n) == Some("::before"))).display, Display::Inline);
}

#[test]
fn all_has_a_place_in_the_cascade() {
    let p = |css: &str| {
        let css = format!("div {{ color: red; font-size: 20px }} {css}");
        let s = of("<div><p id=a class=b align=right style='top: 5px'>x</p></div>", &css, "p");
        (s.width, s.margin_left, s.font_size, s.color, s.top)
    };
    let (px, zero) = (Length::Px, Length::Px(0.0));
    let auto = Length::Auto;
    // What comes after it, in any of the ways, stays.
    for (css, want) in [
        ("p { width: 1px; all: unset; margin: 1em; color: blue }", (auto, px(20.0), 20.0, BLUE, px(5.0))),
        ("p { all: initial; margin: 1em }", (auto, px(16.0), 16.0, BLACK, px(5.0))),
        (".b { font-size: 10px } p { all: unset; margin: 1em }", (auto, px(10.0), 10.0, RED, px(5.0))),
        ("#a { all: unset } p { margin: 1em; color: blue }", (auto, zero, 20.0, RED, px(5.0))),
        ("p { margin: 1em !important; width: 1px } #a { all: unset }", (auto, px(20.0), 20.0, RED, px(5.0))),
        ("p { all: unset !important }", (auto, zero, 20.0, RED, auto)),
    ] {
        assert_eq!(p(css), want, "{css}");
    }
    let s = of("<p style='width: 1px; all: unset; height: 2px'>x", "p { padding: 3px }", "p");
    assert_eq!((s.width, s.height, s.padding_top, s.display), (Length::Auto, px(2.0), zero, Display::Inline));
    // Also of the UA sheet and of attributes.
    let s = of("<div><h2 align=right>x</h2></div>", "div { font-size: 20px } h2 { all: unset }", "h2");
    assert_eq!((s.font_size, s.font_weight.0, s.margin_top, s.text_align), (20.0, 400, zero, TextAlign::Start));
    let family = |css: &str| of("<p>x", css, "p").font_family;
    assert_eq!(family("p { all: unset; font-family: monospace }"), family("p { font-family: monospace }"));
    // An `overflow` or a border after it is only what it says.
    let css = "div { overflow: hidden; border: 5px solid red } \
               p { all: inherit; overflow: visible; border-top: 1px solid }";
    let s = of("<div><p>x", css, "p");
    assert_eq!((s.overflow, s.border_top_width, s.border_left_width), (Overflow::Visible, 1.0, 5.0));
    assert_eq!((s.border_color[0], s.border_color[3]), (BLACK, RED));
}

/// It resets `content` too.
#[test]
fn all_can_take_the_box_of_a_pseudo_element() {
    let boxes = |css: &str| {
        let mut doc = parse("<p id=a class=b style='all: unset'>x</p>");
        style_page(&mut doc, &[parse_stylesheet(css)], &Media::default());
        (0..doc.len()).filter(|i| doc.tag_name(NodeId::from_index(*i)) == Some("::before")).count()
    };
    for (css, want) in [
        ("p::before { content: 'a' }", 1),
        ("p::before { content: 'a'; all: unset }", 0),
        ("p::before { all: unset; content: 'a' }", 1),
        ("p::before { content: 'a'; all: inherit }", 0),
        ("p::before { content: 'a'; all: INITIAL }", 0),
        ("p::before { content: 'a'; all: red }", 1),
        ("p::before { content: 'a'; all: var(--no) }", 0),
        ("p::before { all: var(--no); content: 'a' }", 1),
        ("p::before { content: 'a' !important; all: unset }", 1),
        ("p::before { all: unset !important; content: 'a' }", 0),
        ("#a::before { content: 'a' } p::before { all: unset }", 1),
        ("p::before { content: 'a' } .b::before { all: unset }", 0),
        ("p::before { content: 'a' } p { all: unset }", 1),
        ("p::before { all: unset }", 0),
    ] {
        assert_eq!(boxes(css), want, "{css}");
    }
    // The rest of the box is as that of an element.
    let mut doc = parse("<p>x</p>");
    let css = "p { color: red } p::before { color: blue; width: 1px; content: 'a'; all: unset; content: 'b'; height: 2px }";
    let t = style_page(&mut doc, &[parse_stylesheet(css)], &Media::default());
    let s = t.computed(first(&doc, |n| doc.tag_name(n) == Some("::before")));
    assert_eq!((s.color, s.width, s.height), (RED, Length::Auto, Length::Px(2.0)));
}

#[test]
fn every_property_takes_the_wide_keywords() {
    // What an element inherits of `fill` and the like is not in its style: `fills` and `strokes` in svg.rs have their words.
    for (name, value) in ALL.iter().filter(|(name, _)| !name.starts_with("fill") && !name.starts_with("stroke")) {
        // Of the three parts of a border, two show only with the third.
        let base = if name.starts_with("border") && !name.ends_with("radius") && !name.ends_with("collapse") {
            "border: 3px solid;"
        } else {
            ""
        };
        let child = |parent: &str, own: &str| {
            let css = format!("div {{ {base} {parent} }} span {{ {base} {own} }}");
            // What is inherited is not its own, whatever it is.
            ComputedStyle { own_color: false, own_visible: false, ..of("<div><span>x</span></div>", &css, "span") }
        };
        let set = format!("{name}: {value};");
        let without = child("", "");
        assert_ne!(child("", &set), without, "{set} does nothing");
        let border = matches!(*name, "border" | "border-top" | "border-right" | "border-bottom" | "border-left");
        assert_eq!(child(&set, &format!("{name}: inherit")), child(&set, &set), "{name}: inherit");
        assert_eq!(child(&set, &format!("{name}: INHERIT")), child(&set, &set), "{name}: inherit");
        // Without what `base` has, for the shorthands reset all of it, and the initial style is `none`.
        if !border && !name.ends_with("style") || *name == "list-style" || *name == "font-style" {
            assert_eq!(child("", &format!("{set} {name}: initial")), without, "{name}: initial");
            assert_eq!(child(&set, &format!("{set} {name}: unset")), child(&set, ""), "{name}: unset");
        } else {
            let none = child("", &format!("{name}: none"));
            assert_eq!(child("", &format!("{set} {name}: initial")), none, "{name}: initial");
            assert_eq!(child("", &format!("{set} {name}: unset")), none, "{name}: unset");
        }
        assert_eq!(child("", &format!("{set} {name}: inherit 1")), child("", &set), "{name}: inherit 1");
        assert_eq!(child("", &format!("{set} {name}: revert, 1")), child("", &set), "{name}: revert, 1");
    }
}

#[test]
fn ua_text_elements() {
    let ua = |tag: &str| of(&format!("<{tag}>x</{tag}>"), "body { font-size: 24px }", tag);
    for tag in ["i", "em", "cite", "var", "dfn", "address"] {
        assert!(ua(tag).italic, "{tag}");
    }
    for tag in ["code", "kbd", "samp", "tt", "pre", "listing", "xmp"] {
        assert_eq!(*ua(tag).font_family, ["monospace"], "{tag}");
        assert_eq!(ua(tag).white_space == WhiteSpace::Pre, matches!(tag, "pre" | "listing" | "xmp"), "{tag}");
    }
    assert_eq!((ua("sub").font_size, ua("sub").vertical_align), (20.0, VerticalAlign::Sub));
    assert_eq!((ua("sup").font_size, ua("sup").vertical_align), (20.0, VerticalAlign::Super));
    assert_eq!((ua("mark").background_color, ua("mark").color), (rgb(255, 255, 0), BLACK));
    assert_eq!(ua("center").text_align, TextAlign::CenterBlocks);
    assert_eq!(ua("nobr").white_space, WhiteSpace::Nowrap);
    // An ordinary value of the page puts an end to it.
    assert_eq!(of("<center><div>x", "div { text-align: center }", "div").text_align, TextAlign::Center);
}

#[test]
fn hostile_fonts_and_borders() {
    let many = |s: &str| s.repeat(100_000);
    for (name, value) in [
        ("font", many("normal ")), ("font", many("12px ")), ("font", many("(")), ("font", many("f(") + " a"),
        ("font", many("1px/")), ("border", many("1px ")), ("border-width", many("1px ")), ("border-top", many("(")),
        ("overflow", many("hidden ")), ("border-spacing", many("1px ")),
    ] {
        let s = p(&format!("p {{ {name}: {value}"));
        assert_eq!(s, p(""), "{name}: {}", &value[..20]);
    }
    // The families are read once for all elements.
    let html = "<p>".repeat(20_000);
    let s = of(&html, &format!("p {{ font: 12px {} }}", many("a, ") + "b"), "p");
    assert_eq!(s.font_family.len(), 100_001);
}

/// Sizes that Chrome 159 computes. Each part is the style of a <div> in the one before.
#[test]
fn font_size_of_monospace_alone() {
    let check = |html: &str, want: f32| {
        let size = of(&format!("{html}<u>"), "", "u").font_size;
        assert!((size - want).abs() < 1e-3, "{html}: {size} instead of {want}");
    };
    const M: &str = "font-family: monospace";
    const S: &str = "font-family: serif";
    for (parts, want) in [
        // What is no size in px fits the family, there and back.
        (&[M][..], 13.0), (&[M, M], 13.0), (&[M, S], 16.0), (&[M, S, M, S], 16.0),
        (&["font-size: 1em; font-family: monospace"], 13.0), (&["font-size: 150%", M], 19.5),
        (&["font-size: 1.5em; font-family: monospace", S], 24.0), (&[M, "font-size: 1.5em"], 19.5),
        (&["font-size: smaller", M], 10.8333), (&[M, "font-size: larger; font-family: serif"], 19.2),
        // The keywords have sizes of their own, which a part of them has not.
        (&["font-size: xx-small", M], 9.0), (&["font-size: x-small", M], 10.0), (&["font-size: small", M], 12.0),
        (&["font-size: medium", M], 13.0), (&["font-size: large", M], 16.0), (&["font-size: x-large", M], 20.0),
        (&["font-size: xx-large", M], 26.0), (&["font-size: xxx-large", M], 39.0),
        (&["font-size: small; font-family: monospace", S], 13.0), (&["font-size: small", "font-size: 1em", M], 10.5625),
        (&["font-size: small; font-family: monospace", "font-size: 100%", S], 14.7692),
        (&["font-size: small", "font-size: inherit; font-family: monospace"], 12.0),
        (&["font-size: 20px", "font-size: initial", M], 13.0), (&["font-size: small", "font-size: unset", M], 12.0),
        // px, and all that has it in it, stays.
        (&["font-size: 20px", M], 20.0), (&["font-size: 20px; font-family: monospace", S], 20.0),
        (&["font-size: 20px", "font-size: 1.5em", M], 30.0), (&["font-size: 20px", "font-size: smaller", M], 16.6667),
        (&["font-size: 20px", "font-size: medium", M], 13.0), (&["font-size: 20px", "font-size: inherit", M], 20.0),
        (&["font-size: 12pt", M], 16.0), (&["font-size: 1rem", M], 16.0), (&["font-size: 5vw", M], 40.0),
        (&["font-size: 0", M], 0.0),
        // `font`, and the last family wins, wherever the size is.
        (&["font: 1.5em monospace"], 19.5), (&["font: 1.5em monospace", S], 24.0), (&["font: 20px monospace"], 20.0),
        (&["font: 2em serif; font-family: monospace"], 26.0), (&["font-family: monospace; font: 1em serif"], 16.0),
        (&["font-family: monospace; font: inherit"], 16.0), (&[M, "font: inherit"], 13.0), (&[M, "font: initial"], 16.0),
        (&[M, "font: caption"], 16.0), (&["font: caption", M], 16.0), (&[M, "font: inherit; font-family: serif"], 16.0),
        (&[M, "font-family: inherit"], 13.0), (&[M, "font-family: initial"], 16.0), (&[M, "font-family: unset"], 13.0),
        // Not alone, or a name.
        (&["font-family: MONOSPACE/**/"], 13.0), (&["font-family: 'monospace'"], 16.0),
        (&["font-family: monospace, monospace"], 16.0), (&["font-family: monospace, serif"], 16.0),
        (&["font-family: serif, monospace"], 16.0), (&["font-family: ui-monospace"], 16.0),
        (&["font-family: Menlo, Consolas, monospace"], 16.0), (&["font-family: Courier"], 16.0),
    ] {
        check(&parts.iter().map(|css| format!("<div style=\"{css}\">")).collect::<String>(), want);
    }
    for (html, want) in [
        ("<code>", 13.0), ("<pre>", 13.0), ("<h1><code>", 26.0), ("<code><h2>", 19.5), ("<small><code>", 10.8333),
        ("<div style='font-size: 20px'><code>", 20.0), ("<pre><code style='font-size: 85%'>", 11.05),
        ("<font size=1><code>", 10.0), ("<font size=2><code>", 12.0), ("<font size=3 face=monospace>", 13.0),
        ("<font size=4 face=monospace>", 16.0), ("<code><font size=5>", 20.0), ("<font size=6><code>", 26.0),
        ("<font size=7><code>", 39.0), ("<font size=2>", 13.0),
    ] {
        check(html, want);
    }
}

#[test]
fn em_is_that_of_the_fitted_font_size() {
    let s = p("p { width: 2em; line-height: 2em; font: italic 1em/2em monospace; text-indent: 1em }");
    assert_eq!((s.width, s.line_height, s.text_indent), (Length::Px(26.0), LineHeight::Px(26.0), Length::Px(13.0)));
    // The root's own is what `rem` is.
    let s = of("<html style='font-family: monospace'><p style='font: 2rem serif'>x", "", "p");
    assert_eq!(s.font_size, 26.0);
    // Growing to and fro has an end.
    let html = "<code><div style='font: 9e9% serif'>".repeat(100);
    assert!(of(&format!("{html}<u>"), "", "u").font_size <= 1e9);
}

/// Siblings with equal attributes share a style, whatever the parent's family is.
#[test]
fn shared_styles_have_the_size_of_their_parent() {
    let (doc, t) = style("<code><b>x</b><b>x</b></code><p><b>x</b><b>x</b></p>", "");
    let sizes: Vec<f32> = (0..doc.len())
        .map(NodeId::from_index)
        .filter(|n| doc.tag_name(*n) == Some("b"))
        .map(|n| t.computed(n).font_size)
        .collect();
    assert_eq!(sizes, [13.0, 13.0, 16.0, 16.0]);
}

/// `text-wrap` is a half of `white-space`, and the last of the two counts for that half (Chrome 159).
#[test]
fn text_wrap_and_white_space() {
    use WhiteSpace::*;
    for (css, want) in [
        ("text-wrap: nowrap", Nowrap),
        ("text-wrap-mode: nowrap", Nowrap),
        ("text-wrap: balance nowrap", Nowrap),
        ("text-wrap: NOWRAP pretty", Nowrap),
        ("text-wrap: nowrap; text-wrap: wrap", Normal),
        ("text-wrap: nowrap; text-wrap-mode: wrap", Normal),
        ("text-wrap: nowrap; text-wrap: balance", Normal),
        ("text-wrap: nowrap; text-wrap: pretty", Normal),
        ("text-wrap: nowrap; text-wrap: stable", Normal),
        ("text-wrap: nowrap; text-wrap: auto", Normal),
        ("white-space: nowrap; text-wrap: wrap", Normal),
        ("white-space: pre; text-wrap: wrap", PreWrap),
        ("white-space: pre-wrap; text-wrap: nowrap", Pre),
        ("white-space: pre-line; text-wrap: nowrap", PreLineNowrap),
        ("white-space: pre-line; text-wrap: nowrap; text-wrap: wrap", PreLine),
        ("text-wrap: nowrap; white-space: normal", Normal),
        ("text-wrap: nowrap; white-space: pre-wrap", PreWrap),
        ("text-wrap: nowrap !important; white-space: pre-wrap", Pre),
        ("white-space: pre; text-wrap: initial", PreWrap),
        ("white-space: pre; text-wrap-mode: unset", PreWrap),
        ("text-wrap: env(x, nowrap)", Nowrap),
        // Not valid.
        ("text-wrap: nowrap; text-wrap: wrap wrap", Nowrap),
        ("text-wrap: nowrap; text-wrap: balance pretty", Nowrap),
        ("text-wrap: nowrap; text-wrap: avoid-orphans", Nowrap),
        ("text-wrap: nowrap; text-wrap-mode: balance", Nowrap),
        ("text-wrap: nowrap; text-wrap-mode: wrap balance", Nowrap),
    ] {
        assert_eq!(p(&format!("p {{ {css} }}")).white_space, want, "{css}");
    }
    // Each half is inherited alone.
    assert_eq!(p("div { white-space: pre-line } p { text-wrap: nowrap }").white_space, PreLineNowrap);
    assert_eq!(p("div { text-wrap: nowrap } p { white-space: pre-wrap; text-wrap: inherit }").white_space, Pre);
}
