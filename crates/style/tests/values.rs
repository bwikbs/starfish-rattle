// Ported from starfish-rs crates/style/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! `calc()` and its relatives, units of the viewport and `@media`.

use starfish_css::{Media, Rgba, parse_stylesheet_for};
use starfish_dom::{Document, NodeId};
use starfish_html::parse;
use starfish_style::Length::{Auto, Calc, Percent, Px};
use starfish_style::*;

const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
const BLACK: Rgba = Rgba { r: 0, g: 0, b: 0, a: 255 };

fn at(width: f32, height: f32) -> Media {
    Media { width, height }
}

/// The style of the `<p>` of a `<div>` whose font size is 10px.
fn p_at(css: &str, media: &Media) -> ComputedStyle {
    let mut doc: Document = parse("<div style='font-size: 10px'><p>x</p></div>");
    let tree = style_page(&mut doc, &[parse_stylesheet_for(css, media)], media);
    let p = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("p"));
    tree.computed(p.unwrap()).clone()
}

fn p(declarations: &str) -> ComputedStyle {
    p_at(&format!("p {{ {declarations} }}"), &Media::default())
}

/// The width that `value` gives, or `Auto` if it is invalid.
fn width(value: &str) -> Length {
    p(&format!("width: {value}")).width
}

fn margin(value: &str) -> Length {
    p(&format!("margin-left: 77px; margin-left: {value}")).margin_left
}

// --- media queries ---

fn color_at(css: &str, width: f32, height: f32) -> Rgba {
    p_at(css, &at(width, height)).color
}

#[test]
fn media_max_width_applies_only_when_narrow() {
    let css = "@media (max-width: 500px) { p { color: red } }";
    assert_eq!([400.0, 500.0, 501.0].map(|w| color_at(css, w, 600.0)), [RED, RED, BLACK]);
}

#[test]
fn media_range_interval_half_open() {
    let css = "@media (400px <= width < 800px) { p { color: red } }";
    assert_eq!([399.0, 400.0, 799.0, 800.0].map(|w| color_at(css, w, 600.0)), [BLACK, RED, RED, BLACK]);
}

#[test]
fn media_source_order_interleave_green_wins() {
    // A block takes the place of its rules, neither before nor after all others.
    let css = "p { color: blue } @media screen { p { color: lime } } p { color: red }";
    assert_eq!(color_at(css, 800.0, 600.0), RED);
    let css = "p { color: blue } @media screen { p { color: red } } @media print { p { color: lime } }";
    assert_eq!(color_at(css, 800.0, 600.0), RED);
}

// --- units ---

#[test]
fn viewport_units_width_height() {
    let s = p("width: 50vw; height: 50vh");
    assert_eq!((s.width, s.height), (Px(400.0), Px(300.0)));
    let s = p_at("p { width: 50vw; height: 50vh; font-size: 5vw; line-height: 2em }", &at(400.0, 300.0));
    assert_eq!((s.width, s.height, s.line_height), (Px(200.0), Px(150.0), LineHeight::Px(40.0)));
}

#[test]
fn viewport_units_vmin_vmax() {
    for (value, want) in [
        ("10vmin", 60.0), ("10vmax", 80.0), ("10vi", 80.0), ("10vb", 60.0), ("10DVH", 60.0), ("10svw", 80.0), ("10lvmin", 60.0),
        ("10dvmax", 80.0),
    ] {
        assert_eq!(width(value), Px(want), "{value}");
    }
    let s = p_at("p { width: 10vmin; height: 10vmax }", &at(300.0, 400.0));
    assert_eq!((s.width, s.height), (Px(30.0), Px(40.0)));
    for bad in ["10xvw", "10ddvh", "10v", "10dem", "10spx"] {
        assert_eq!(width(bad), Auto, "{bad}");
    }
}

#[test]
fn viewport_unit_in_calc() {
    assert_eq!(width("calc(50vw - 10px)"), Px(390.0));
}

#[test]
fn font_size_vw() {
    assert_eq!(p("font-size: 5vw").font_size, 40.0);
}

/// Those of DejaVu Sans in Chrome 159.
#[test]
fn units_of_the_font() {
    for (size, ex) in [
        (0, 0.0), (8, 5.0), (9, 5.0), (10, 6.0), (11, 6.0), (12, 7.0), (13, 7.0), (14, 8.0), (15, 9.0), (16, 9.0), (17, 10.0),
        (18, 10.0), (20, 11.0), (21, 12.0), (24, 14.0), (32, 18.0), (52, 29.0), (64, 35.0), (6, 3.28125),
    ] {
        assert_eq!(p(&format!("font-size: {size}px; width: 1ex")).width, Px(ex), "{size}");
    }
    let Px(ch) = p("font-size: 16px; width: 100ch").width else { panic!() };
    assert!((ch - 1017.97).abs() < 0.01, "{ch}");
}

// --- math functions ---

#[test]
fn calc_width_percent_minus_px() {
    assert_eq!(width("calc(100% - 20px)"), Calc { percent: 100.0, px: -20.0 });
    // Even 0% needs a size around it, and 0px is there too.
    assert_eq!(width("calc(0% + 50px)"), Calc { percent: 0.0, px: 50.0 });
    assert_eq!(width("calc(50% + 0px)"), Calc { percent: 50.0, px: 0.0 });
}

#[test]
fn calc_nested() {
    assert_eq!(width("calc(calc(50% - 10px) + 5px)"), Calc { percent: 50.0, px: -5.0 });
    assert_eq!(width("calc((1px + 2px) * 2 - (3px - 1px) / 4)"), Px(5.5));
    let nested = |n: usize| format!("{}1px{}", "calc(".repeat(n), ")".repeat(n));
    assert_eq!(width(&nested(32)), Px(1.0));
    for n in [33, 100_000] {
        assert_eq!(width(&nested(n)), Auto, "{n}");
    }
    assert_eq!(width(&format!("calc({}1px{})", "(".repeat(31), ")".repeat(31))), Px(1.0));
    assert_eq!(width(&format!("calc({}1px{})", "(".repeat(32), ")".repeat(32))), Auto);
    // A long one is dropped whole.
    assert_eq!(width(&format!("calc(1px{})", " + 1px".repeat(100))), Px(101.0));
    assert_eq!(width(&format!("calc(1px{})", " + 1px".repeat(100_000))), Auto);
}

#[test]
fn calc_pure_percent_normalizes() {
    assert_eq!(width("calc(100% / 2)"), Percent(50.0));
    assert_eq!(margin("calc(-10% * 2)"), Percent(-20.0));
}

#[test]
fn calc_em_folds_to_px() {
    assert_eq!(p("font-size: 16px; width: calc(1em + 10px)").width, Px(26.0));
    assert_eq!(width("calc(1em + 1rem + 1in)"), Px(122.0));
}

#[test]
fn calc_font_size_percent_plus_px() {
    for (value, want) in [
        ("calc(100% + 10px)", 20.0), ("calc(1em + 100%)", 20.0), ("calc(-5px)", 0.0), ("calc(-50%)", 0.0),
        ("calc(5% - 50px)", 0.0), ("min(50%, 200%)", 5.0), ("calc(1px / 0)", 1e9), ("calc(0px / 0)", 0.0),
        // Invalid, so it is that of the parent.
        ("calc(1)", 10.0), ("-5px", 10.0),
    ] {
        assert_eq!(p(&format!("font-size: {value}")).font_size, want, "{value}");
    }
    let kind = |value: &str| p(&format!("font-size: {value}")).font_size_kind;
    let of_word = kind("medium");
    // `<html>` has `medium`, and what is relative to it stays so.
    let body = |value: &str| {
        let mut doc = parse("<p>x</p>");
        let css = format!("p {{ font-size: {value}; font-family: monospace }}");
        let tree = style_page(&mut doc, &[parse_stylesheet_for(&css, &Media::default())], &Media::default());
        let p = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("p"));
        tree.computed(p.unwrap()).font_size
    };
    assert_ne!(of_word, FontSizeKind::Absolute);
    assert_eq!(["1em", "100%", "calc(100%)", "calc(1em)", "calc(100% + 0px)"].map(body), [13.0, 13.0, 13.0, 16.0, 16.0]);
    for unit in ["ex", "ch"] {
        assert_eq!(body(&format!("2{unit}")), body(&format!("calc(2{unit})")) * 13.0 / 16.0, "{unit}");
    }
}

#[test]
fn calc_type_error_is_noop() {
    for bad in [
        "calc(50% * 50%)", "calc(1px * 1px)", "calc(1 / 1px)", "calc(10px + 5)", "calc(5 + 10%)", "calc(5)", "calc(0)",
        "calc(1px + 1deg)", "calc(1px + 1foo)", "calc(1px + red)", "min(1px, 2)", "max(0, 5px)", "clamp(1px, 2, 3px)",
        // A lone 1px is no sum with what follows, and a sign needs whitespace on both sides.
        "calc(10px+5px)", "calc(10px +5px)", "calc(10px+ 5px)", "calc(1px -(2px))", "calc(1px - )", "calc(- 1px)", "calc(-(1px))",
        "calc()", "calc( )", "calc(1px 2px)", "calc(1px, 2px)", "calc(1px * )", "calc(* 1px)", "calc(1px + 2px 3px)",
        "calc([1px])", "calc({1px})", "calc((1px, 2px))", "calc(1px !important)", "calc(1px) 1px", "calc(foo(1px))",
        "min()", "min(1px,)", "min(,1px)", "min(1px 2px)", "clamp(1px)", "clamp(1px, 2px)", "clamp(1px, 2px, 3px, 4px)",
        "foo(1px)", "-webkit-min(1px, 2px)", "-moz-calc(1px)", "calc(1px)px",
        // Chrome takes these.
        "min(1%, 2px)", "clamp(1px, 2%, 3px)", "max(1% + 1px, 2%)", "calc(1px * (2px / 1px))", "abs(-1px)", "clamp(none, 1px, 2px)",
    ] {
        assert_eq!(width(bad), Auto, "{bad}");
        assert_eq!(margin(bad), Px(77.0), "{bad}");
    }
}

#[test]
fn calc_div_by_zero_is_noop() {
    // Not in Chrome, and not here: it is infinity, and `0 / 0` is 0 (CSS Values 4, 10.9.1).
    for (value, want) in [
        ("calc(10px / 0)", 1e9), ("calc(-10px / 0)", -1e9), ("calc(0px / 0)", 0.0), ("calc(1px * (0 / 0))", 0.0),
        ("calc(1e38px * 1e38)", 1e9), ("calc(1e38px * 1e38 - 1e38px * 1e38)", 0.0), ("calc(1e999px - 1e999px)", 0.0),
        ("calc(infinity * 1px)", 1e9), ("calc(-Infinity * 1px)", -1e9), ("calc(NaN * 1px)", 0.0),
        ("min(1px, 1px * NaN)", 0.0), ("max(NaN * 1px, 1px)", 0.0), ("clamp(1px, infinity * 1px, 3px)", 3.0),
    ] {
        assert_eq!(margin(value), Px(want), "{value}");
    }
    assert_eq!(margin("calc(1% / 0 + 0px / 0)"), Calc { percent: 1e9, px: 0.0 });
    assert_eq!(p("line-height: calc(1 / 0)").line_height, LineHeight::Number(1e9));
    assert_eq!(p("opacity: calc(0 / 0)").opacity, 0.0);
}

#[test]
fn calc_products_and_signs() {
    for (value, want) in [
        ("calc(2*3px)", 6.0), ("calc(3px*2)", 6.0), ("calc(1px*-2)", -2.0), ("calc(6px/-2)", -3.0), ("calc(1px - -2px)", 3.0),
        ("calc(+1px + +2px)", 3.0), ("calc(10px - 2px - 3px)", 5.0), ("calc(1px + 2px * 3)", 7.0), ("calc(12px / 2 / 3)", 2.0),
        ("calc(12px / 2 * 3)", 18.0), ("calc( 1px  +\n2px )", 3.0), ("CALC(1PX + 2Px)", 3.0), ("-webkit-calc(1px + 2px)", 3.0),
        ("calc(1px /* a */ + 2px)", 3.0), ("calc(100px / 0.5)", 200.0), ("calc(pi * 100px)", 314.15927), ("calc(1px * (1 + 2))", 3.0),
        ("calc(e * 1000px)", 2718.2817),
    ] {
        assert_eq!(margin(value), Px(want), "{value}");
    }
    // The end of the text closes what is open.
    let doc = parse("<p style='width: calc((1px + 2px'>");
    let tree = style_tree(&doc, &[]);
    let p = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("p"));
    assert_eq!(tree.computed(p.unwrap()).width, Px(3.0));
}

#[test]
fn smallest_and_largest() {
    for (value, want) in [
        ("min(5px)", Px(5.0)), ("min(3px, 1px, 2px)", Px(1.0)), ("max(3px,1px , 5px, 2px)", Px(5.0)), ("min(1em, 11px)", Px(10.0)),
        ("clamp(10px, 5px, 30px)", Px(10.0)), ("clamp(10px, 20px, 30px)", Px(20.0)), ("clamp(10px, 50px, 30px)", Px(30.0)),
        // The first wins over the last.
        ("clamp(30px, 20px, 10px)", Px(30.0)), ("clamp(30%, 10%, 90%)", Percent(30.0)), ("max(10%, 20%)", Percent(20.0)),
        ("calc(MIN(10px, 20px) + max(1px, 2px))", Px(12.0)), ("min(1px + 2px, 2 * 4px)", Px(3.0)),
        ("calc(100% - min(10px, 5px))", Calc { percent: 100.0, px: -5.0 }), ("calc(1px * max(1, 3))", Px(3.0)),
    ] {
        assert_eq!(margin(value), want, "{value}");
    }
}

#[test]
fn calc_gives_numbers() {
    assert_eq!(p("line-height: calc(1 + .5)").line_height, LineHeight::Number(1.5));
    assert_eq!(p("line-height: calc(-1)").line_height, LineHeight::Number(0.0));
    assert_eq!(p("line-height: calc(100% + 4px)").line_height, LineHeight::Px(14.0));
    assert_eq!(p("line-height: calc(1% - 4px)").line_height, LineHeight::Px(0.0));
    assert_eq!(p("line-height: calc(-4px)").line_height, LineHeight::Px(0.0));
    assert_eq!(p("flex-grow: calc(6 / 2)").flex_grow, 3.0);
    assert_eq!(p("flex-grow: 5; flex-grow: calc(-1)").flex_grow, 0.0);
    assert_eq!(p("flex-grow: 5; flex-grow: calc(1px)").flex_grow, 5.0);
    let s = p("flex: calc(2) calc(3) calc(4px)");
    assert_eq!((s.flex_grow, s.flex_shrink, s.flex_basis), (2.0, 3.0, Px(4.0)));
    assert_eq!(p("flex: calc(2px)").flex_basis, Px(2.0));
    assert_eq!(p("flex: 1 1 5px; flex: 1 1 calc(0)").flex_basis, Px(5.0));
    // Halves go up.
    for (value, want) in [("1 + 1", 2), ("1.5", 2), ("2.4", 2), ("-1.5", -1), ("-2.6", -3), ("0 / 0", 0)] {
        assert_eq!(p(&format!("z-index: calc({value})")).z_index, Some(want), "{value}");
    }
    assert_eq!(p("z-index: 7; z-index: calc(1px)").z_index, Some(7));
    for (value, want) in [("1 / 2", 0.5), ("25%", 0.25), ("2", 1.0), ("-1", 0.0), ("1px", 0.75), (".5 + 10%", 0.75)] {
        assert_eq!(p(&format!("opacity: .75; opacity: calc({value})")).opacity, want, "{value}");
    }
    for (value, want) in [("100 * 7", 700), ("2000", 1000), ("-5", 1), ("1px", 300)] {
        assert_eq!(p(&format!("font-weight: 300; font-weight: calc({value})")).font_weight.0, want, "{value}");
    }
}

/// A negative value is 0 where one is not allowed, and does not drop the declaration.
#[test]
fn calc_can_be_negative() {
    let s = p("width: calc(-5px); padding: calc(1px - 1em) calc(-5%); min-height: calc(-1px); max-width: calc(-1px); \
               flex-basis: calc(-1px); gap: calc(-1px); border: calc(-9px) solid; border-spacing: calc(1px * -1)");
    assert_eq!((s.width, s.padding_top, s.padding_left), (Px(0.0), Px(0.0), Percent(0.0)));
    assert_eq!((s.min_height, s.max_width, s.flex_basis), (Px(0.0), Px(0.0), Px(0.0)));
    assert_eq!((s.row_gap, s.border_top_width, s.border_spacing), (Px(0.0), 0.0, [0.0; 2]));
    let s = p("margin: calc(-5px); text-indent: calc(-5%); top: calc(1px - 3px); letter-spacing: calc(-1px); vertical-align: calc(-2px)");
    assert_eq!((s.margin_top, s.text_indent, s.top), (Px(-5.0), Percent(-5.0), Px(-2.0)));
    assert_eq!((s.letter_spacing, s.vertical_align), (-1.0, VerticalAlign::Length(Px(-2.0))));
}

/// Where a percentage means nothing, one in a sum drops the declaration.
#[test]
fn calc_without_percentages() {
    let s = p("border: 5px solid; border-top-width: calc(1px + 0%); border-spacing: 5px; border-spacing: calc(0%); \
               letter-spacing: 5px; letter-spacing: calc(1px + 1%); box-shadow: 1px 1px; box-shadow: 2px calc(1% + 2px)");
    assert_eq!((s.border_top_width, s.border_spacing, s.letter_spacing), (5.0, [5.0; 2], 5.0));
    assert_eq!(s.box_shadow.map(|b| b.offset_x), Some(1.0));
    let s = p("border-width: calc(1px + 1px) calc(1.6px); border-style: solid; text-decoration: underline calc(1px)");
    assert_eq!((s.border_top_width, s.border_right_width), (2.0, 1.0));
    assert_eq!(s.text_decoration_line, TextDecorationLine::UNDERLINE);
}
