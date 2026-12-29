// Ported from starfish-rs crates/style/src/lib.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Custom properties and `var()`. The values wanted are those of Chrome 159.

use starfish_css::{Media, Rgba, parse_stylesheet, parse_stylesheet_for};
use starfish_dom::{Document, NodeId};
use starfish_html::parse;
use starfish_style::Length::{Auto, Calc, Percent, Px};
use starfish_style::*;

const BLACK: Rgba = Rgba { r: 0, g: 0, b: 0, a: 255 };
const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
const GREEN: Rgba = Rgba { r: 0, g: 128, b: 0, a: 255 };
const BLUE: Rgba = Rgba { r: 0, g: 0, b: 255, a: 255 };

/// The styles of all elements that have an `id`, in document order.
fn ids(html: &str, css: &str) -> Vec<ComputedStyle> {
    let doc: Document = parse(&format!("<!DOCTYPE html>{html}"));
    let tree = style_tree(&doc, &[parse_stylesheet(css)]);
    let nodes = (0..doc.len()).map(NodeId::from_index);
    nodes.filter(|n| doc.get_attribute(*n, "id").is_some()).map(|n| tree.computed(n).clone()).collect()
}

/// The style of the `<p>` in a `<div>` with an indent of 9px and the variable `--p` of 7px.
fn p(declarations: &str) -> ComputedStyle {
    let css = format!("div {{ --p: 7px; text-indent: 9px }} p {{ text-indent: 3px; {declarations} }}");
    ids("<div><p id=a>x</p></div>", &css).remove(0)
}

fn check_indents(cases: &[(&str, f32)]) {
    for (css, want) in cases {
        assert_eq!(p(css).text_indent, Px(*want), "{css}");
    }
}

// --- from starfish-rs ---

#[test]
fn var_cycles_names_empty_nested_and_keywords() {
    // A cycle (also through a fallback) takes the outer fallback; `--\30` is `--0`; an empty custom property
    // is a value; a var() in a function's arguments; a var() that gives `initial`.
    let css = "p { color: red } \
        #a { --x: var(--x, red); color: var(--x, blue) } \
        #b { --0: blue; color: var(--\\30) } \
        #c { --e: ; color: var(--e) blue } \
        #d { --g: 128; color: rgb(0, var(--g), 0) } \
        #e { color: var(--none, initial) }";
    let html = "<p id=a>a</p><p id=b>b</p><p id=c>c</p><p id=d>d</p><p id=e>e</p>";
    let colors: Vec<Rgba> = ids(html, css).iter().map(|s| s.color).collect();
    assert_eq!(colors, [BLUE, BLUE, BLUE, GREEN, BLACK]);
}

#[test]
fn css_wide_keywords_on_custom_properties() {
    let css = "div { --x: red; color: blue } \
               p { --x: green; --x: inherit; color: var(--x) } \
               span { --x: initial; color: var(--x) }";
    let s = ids("<div><p id=p>x</p><span id=s>y</span></div>", css);
    assert_eq!(s[0].color, RED);
    // `--x` is undefined on the span → `var(--x)` is invalid → inherited.
    assert_eq!(s[1].color, BLUE);
}

#[test]
fn var_holding_calc() {
    assert_eq!(p("--w: calc(50% + 10px); width: var(--w)").width, Calc { px: 10.0, percent: 50.0 });
}

// --- new ---

#[test]
fn a_var_takes_the_value_or_the_fallback() {
    check_indents(&[
        ("text-indent: var(--p)", 7.0),
        ("text-indent: VAR( --p )", 7.0),
        ("text-indent: var(--\\70)", 7.0),
        ("text-indent: var(--p, red)", 7.0),
        ("text-indent: var(--p,,,)", 7.0),
        ("text-indent: calc(var(--p, [;] (!) {} f(,)) + 1px)", 8.0),
        // Names have a case.
        ("text-indent: var(--P, 4px)", 4.0),
        ("text-indent: var(--no, var(--no2, 4px))", 4.0),
        ("text-indent: var(--no, var(--no2, var(--p)))", 7.0),
        ("text-indent: var(--no,) 4px", 4.0),
        ("--n: 4px !important; --n: 5px; text-indent: var(--n)", 4.0),
        ("--n: ; text-indent: var(--n) 4px var(--n)", 4.0),
        ("--n: 4; text-indent: calc(var(--n) * 1px)", 4.0),
        ("--n: 9px +; text-indent: calc(var(--n) 1px)", 10.0),
        ("--n: var(--p) + 1px; text-indent: calc(var(--n))", 8.0),
        ("--n: calc(var(--p) * 2); text-indent: calc(var(--n) * 2 + var(--p))", 35.0),
        ("--n: 5px; text-indent: calc((var(--n) + 1px) * 2)", 12.0),
        ("--n: 5px; text-indent: calc(max(var(--no, var(--n)), 1px) + 1px)", 6.0),
    ]);
}

#[test]
fn a_wrong_result_is_unset() {
    // All but the last have won over the 3px, so the indent is that of the parent.
    check_indents(&[
        ("text-indent: var(--no)", 9.0),
        ("text-indent: var(--no,)", 9.0),
        ("text-indent: var(--no, 1px, 2px)", 9.0),
        ("text-indent: var(--no, inherit)", 9.0),
        ("text-indent: var(--no, unset)", 9.0),
        ("text-indent: var(--no, initial)", 0.0),
        ("text-indent: var(--p) 5px", 9.0),
        ("text-indent: foo(var(--p))", 9.0),
        ("text-indent: [var(--p)]", 9.0),
        ("--n: ; text-indent: var(--n, 8px)", 9.0),
        // Two tokens never become one.
        ("--n: 4; text-indent: var(--n)px", 9.0),
        ("--n: 4; text-indent: var(--n)var(--n)", 9.0),
        ("--n: 4; text-indent: var(--no, 1)var(--n)px", 9.0),
        ("--n: 4; text-indent: 1var(--n)px", 3.0),
        ("--f: calc; text-indent: var(--f)(4px)", 9.0),
        ("--f: +; text-indent: var(--f)4px", 9.0),
        ("--n: 4px; text-indent: +var(--n)", 9.0),
        ("text-indent: var(--no, 4)px", 9.0),
        ("text-indent: calc(9px v\\61r(--no))", 9.0),
        ("text-indent: 4px !important; text-indent: var(--no)", 4.0),
    ]);
    // Not inherited, so it is the initial value.
    let s = p("width: 5px; width: var(--c); --c: red; color: red; color: var(--w); --w: 10px");
    assert_eq!((s.width, s.color), (Auto, BLACK));
    let s = p("margin: 5px; margin: 1px var(--no); margin-left: var(--no, 2px)");
    assert_eq!([s.margin_top, s.margin_right, s.margin_left], [Px(0.0), Px(0.0), Px(2.0)]);
}

#[test]
fn a_malformed_var_drops_its_declaration() {
    for bad in [
        "var()", "var( )", "var(x)", "var(--)", "var(--, 4px)", "var(--p 4px)", "var('--p')", "var(--p) var()",
        "var(--p, var())", "var(--p, !)", "var(--p, ;)", "var(--p) !", "var(--p)]", "var(--p, ])", "url(var(--p))",
        "'var(--p)'", "foo('var(--p)')",
    ] {
        check_indents(&[(&format!("text-indent: {bad}"), 3.0)]);
    }
    for bad in ["a)b", "a !b", "!", "[)]", "var()", "f(var(x))"] {
        check_indents(&[(&format!("--n: 4px; --n: {bad}; text-indent: var(--n)"), 4.0)]);
    }
    // These are values, but not of an indent.
    for good in ["(!)", "(;)", "{a: b}"] {
        check_indents(&[(&format!("--n: 4px; --n: {good}; text-indent: var(--n)"), 9.0)]);
    }
}

#[test]
fn custom_properties_have_keywords_and_cycles() {
    check_indents(&[
        ("--p: 1px; --p: INHERIT; text-indent: var(--p, 2px)", 7.0),
        ("--p: unset; text-indent: var(--p, 2px)", 7.0),
        ("--p: revert; text-indent: var(--p, 2px)", 7.0),
        ("--p: revert-layer; text-indent: var(--p, 2px)", 7.0),
        ("--p: initial; text-indent: var(--p, 2px)", 2.0),
        ("--p: \\69nitial; text-indent: var(--p, 2px)", 2.0),
        ("--p: var(--no); text-indent: var(--p, 2px)", 2.0),
        ("--p: var(--no, inherit); text-indent: var(--p, 2px)", 7.0),
        ("--p: var(--no, revert-layer); text-indent: var(--p, 2px)", 7.0),
        ("--p: var(--no, initial); text-indent: var(--p, 2px)", 2.0),
        ("--p: inherit 1px; text-indent: var(--p, 2px)", 9.0),
        ("--x: inherit; text-indent: var(--x, 2px)", 2.0),
        // A cycle, whatever fallbacks are in it.
        ("--p: var(--p); text-indent: var(--p, 2px)", 2.0),
        ("--a: var(--b, 1px); --b: var(--a); text-indent: var(--a, 2px)", 2.0),
        ("--a: var(--b, 1px); --b: var(--a); text-indent: var(--b, 2px)", 2.0),
        ("--a: var(--b); --b: var(--c); --c: var(--a, 1px); text-indent: var(--b, 2px)", 2.0),
        ("--a: 1px var(--a); --b: var(--a, var(--b)); text-indent: var(--b, 2px)", 2.0),
        ("--a: var(--no, var(--b)); --b: var(--a); text-indent: var(--a, 2px)", 2.0),
        // `--b` asks for itself last, but is in the cycle with `--a` too.
        ("--a: var(--b, 3px); --b: var(--a) var(--b); --c: var(--a, 5px); text-indent: var(--c, 2px)", 5.0),
        // One that only asks for a cycle is not in it.
        ("--a: var(--b); --b: var(--a); --c: var(--a, 5px); text-indent: var(--c, 2px)", 5.0),
        ("--a: var(--b, 5px); --b: var(--b); text-indent: var(--a, 2px)", 5.0),
        // Nor is one whose fallback is not used, and a cycle stops the look at its own.
        ("--a: 1px; --b: var(--a, var(--b)); text-indent: var(--b, 2px)", 1.0),
        ("--a: var(--a, var(--b)); --b: var(--a, 5px); text-indent: var(--b, 2px)", 5.0),
    ]);
}

#[test]
fn shorthands_and_functions_take_vars() {
    let s = p("--s: 1px 2px; --c: blue; margin: var(--s) 3px; border: var(--no, 4px solid) var(--c); \
               padding: var(--p) 0 var(--p, 1px)");
    assert_eq!([s.margin_top, s.margin_right, s.margin_bottom, s.margin_left], [Px(1.0), Px(2.0), Px(3.0), Px(2.0)]);
    assert_eq!((s.border_top_width, s.border_color[3], s.border_style[0]), (4.0, BLUE, BorderStyle::Solid));
    assert_eq!([s.padding_top, s.padding_right, s.padding_bottom], [Px(7.0), Px(0.0), Px(7.0)]);

    let s = p("--rgb: 0, 0, 255; --at: 30%; color: rgba(var(--rgb), 1); box-shadow: 1px var(--p) var(--no, 0) var(--no, red); \
               background: linear-gradient(90deg, rgb(var(--rgb)) var(--at), red var(--at)) var(--c, green)");
    assert_eq!((s.color, s.background_color), (BLUE, GREEN));
    assert_eq!(s.box_shadow.map(|b| (b.offset_y, b.color)), Some((7.0, RED)));
    let stops = &s.background_image.unwrap().stops;
    assert_eq!((stops.len(), stops[0].color), (2, BLUE));

    let s = p("--w: 50%; width: calc(var(--w) - var(--p)); flex: var(--no, 2) 0 var(--w)");
    assert_eq!((s.width, s.flex_grow, s.flex_basis), (Calc { px: -7.0, percent: 50.0 }, 2.0, Percent(50.0)));
    let s = p("--e: ; flex: 2 3 1px; flex: var(--e)");
    assert_eq!((s.flex_grow, s.flex_shrink, s.flex_basis), (0.0, 1.0, Auto));
}

#[test]
fn fonts_take_vars() {
    let font = |css: &str| {
        let s = p(&format!("font: 11px Before; {css}"));
        (s.font_size, s.font_family.to_vec().join("|"), s.line_height, s.font_weight.0)
    };
    let of = |size: f32, family: &str, line: LineHeight, weight: u16| (size, family.to_string(), line, weight);
    let normal = LineHeight::Normal;
    // `Red` is a font here, not a color.
    assert_eq!(font("--f: Red, 'A B'; font-family: var(--f), serif"), of(11.0, "Red|A B|serif", normal, 400));
    assert_eq!(font("--s: 2em; font-size: var(--s)"), of(32.0, "Before", normal, 400));
    assert_eq!(font("--s: 20px; font: bold var(--s)/1.5 var(--no, Red)"), of(20.0, "Red", LineHeight::Number(1.5), 700));
    assert_eq!(font("font: bold 20px/2 var(--no)"), of(16.0, "", normal, 400));
    assert_eq!(font("font: var(--no, inherit)"), of(16.0, "", normal, 400));
    assert_eq!(font("font-size: var(--no)"), of(16.0, "Before", normal, 400));
    assert_eq!(font("font-size: var(--c); --c: red"), of(16.0, "Before", normal, 400));
    assert_eq!(font("font-family: var(--no)"), of(11.0, "", normal, 400));
    // A name, but not from a `var()`.
    assert_eq!(font("--f: initial x; font-family: var(--f)"), of(11.0, "", normal, 400));
    assert_eq!(font("--f: x initial; font-family: var(--f)"), of(11.0, "x initial", normal, 400));
    assert_eq!(font("font-family: var(--p)"), of(11.0, "", normal, 400));
    // The size counts for the lengths in `em` that come from variables too, on the element that uses them.
    let html = "<div id=a><p id=b>x</p></div>";
    let s = ids(html, "div { --l: 2em; font-size: 10px; width: var(--l) } p { font-size: 20px; width: var(--l) }");
    assert_eq!([s[0].width, s[1].width], [Px(20.0), Px(40.0)]);
}

/// The same declaration with other variables, one after the other and nested.
#[test]
fn each_element_has_its_own_values() {
    let css = ":root { --c: red; --d: var(--c) } .b { --c: blue } i { color: var(--c) } \
               u { color: var(--d) }";
    let html = "<i id=1></i><i id=2 class=b></i><i id=3></i><div class=b><i id=4></i><b><i id=5></i></b><u id=6></u></div>\
                <i id=7 style='--c: green'></i><i id=8 style='--c: red'></i>";
    let s = ids(html, css);
    // `--d` is resolved on the root.
    let colors: Vec<Rgba> = s.iter().map(|s| s.color).collect();
    assert_eq!(colors, [RED, BLUE, RED, BLUE, BLUE, RED, GREEN, RED]);
    // The same rule on a list that is another.
    let html = "<div style='--b: 1px'><p id=1></p></div><div style='--b: 2px'><p id=2></p></div>";
    let s = ids(html, "p { --a: var(--b); width: var(--a) }");
    assert_eq!([s[0].width, s[1].width], [Px(1.0), Px(2.0)]);
}

/// The same for the families, which are remembered on their own.
#[test]
fn each_element_has_its_own_fonts() {
    let css = ":root { --f: One } .b { --f: Two } i { font: 5px var(--f) }";
    let html = "<i id=1></i><i id=2 class=b></i><i id=3></i><div class=b><i id=4></i></div><i id=5></i>";
    let s = ids(html, css);
    let fonts: Vec<&str> = s.iter().map(|s| s.font_family[0].as_str()).collect();
    assert_eq!(fonts, ["One", "Two", "One", "Two", "One"]);
}

#[test]
fn equal_values_are_not_kept_again() {
    let css = "* { --a: 1px; --b: var(--a) } .c { --a: 2px } #d { --a: 1px; --z: initial } #e { --a: inherit }";
    let html = "<div id=1><p id=2><b id=3></b></p><p id=d></p><p id=e></p><p id=4 class=c><b id=5></b></p><p id=6 class=c></p></div>";
    let s = ids(html, css);
    let list = |i: usize| s[i].custom.as_ref().unwrap();
    let same = |i: usize, j: usize| std::rc::Rc::ptr_eq(list(i), list(j));
    assert!([1, 2, 3, 4].iter().all(|i| same(0, *i)));
    assert!(!same(0, 5));
    // The one of the class is made once.
    assert!(same(5, 7));
    assert_eq!((list(5).get("--b"), list(6).get("--b")), (Some("2px"), Some("1px")));
}

#[test]
fn media_queries_and_levels_change_vars() {
    let css = ":root { --w: 1px } @media (min-width: 500px) { :root { --w: 2px } } p { width: calc(var(--w) * 10) }";
    for (width, want) in [(400.0, 10.0), (600.0, 20.0)] {
        let media = Media { width, height: 300.0 };
        let mut doc = parse("<p>x</p>");
        let tree = style_page(&mut doc, &[parse_stylesheet_for(css, &media)], &media);
        let p = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("p")).unwrap();
        assert_eq!(tree.computed(p).width, Px(want));
    }
    let mut html = String::new();
    for i in 0..300 {
        html.push_str(&format!("<div style='--x{i}: {i}px; --last: {i}px'>"));
    }
    html.push_str("<p id=a></p>");
    let s = ids(&html, "p { margin: var(--x0) var(--x299) var(--last) var(--x300, 5px) }").remove(0);
    assert_eq!([s.margin_top, s.margin_right, s.margin_bottom, s.margin_left], [Px(0.0), Px(299.0), Px(299.0), Px(5.0)]);
}

/// What the source ends in is closed, so that text after it does not become a part of it.
#[test]
fn a_value_open_at_the_end_is_closed() {
    let html = "<p id=a style='text-indent: calc(var(--n) * 3); --n: calc(1px + 1px'></p>\
                <p id=b style='--n: 2px; text-indent: calc((1px + var(--n, 5px'></p>";
    let s = ids(html, "");
    assert_eq!([s[0].text_indent, s[1].text_indent], [Px(6.0), Px(3.0)]);
}

#[test]
fn values_have_a_limit() {
    // Doubles 30 times. `--a15` has 65,535 bytes.
    let mut css = String::from("p { --a0: a ;");
    for i in 1..30 {
        css.push_str(&format!("--a{i}: var(--a{0}) var(--a{0});", i - 1));
    }
    css.push('}');
    for i in 0..30 {
        css.push_str(&format!("#i{i} {{ width: 1px; margin-left: var(--a{i}, 2px) }}"));
    }
    let html: String = (0..30).map(|i| format!("<p id=i{i}></p>")).collect();
    // One with a value is `unset`, as that is no margin.
    let margins: Vec<Length> = ids(&html, &css).iter().map(|s| s.margin_left).collect();
    assert!(margins[..16].iter().all(|m| *m == Px(0.0)) && margins[16..].iter().all(|m| *m == Px(2.0)));

    // To the byte.
    for (len, kept) in [(64 * 1024, true), (64 * 1024 + 1, false)] {
        let family = p(&format!("--f: {}; font-family: var(--f)", "x".repeat(len))).font_family;
        assert_eq!(family.first().map(|f| f.len()), kept.then_some(len));
    }
}

#[test]
fn long_chains_and_cycles_need_no_stack() {
    let n = 10_000;
    let mut chain = String::from("--v0: 5px;");
    let mut cycle = String::new();
    for i in 1..n {
        chain.push_str(&format!("--v{i}: var(--v{});", i - 1));
    }
    for i in 0..n {
        cycle.push_str(&format!("--c{i}: var(--c{});", (i + 1) % n));
    }
    let nested = "var(--no,".repeat(n) + "6px" + &")".repeat(n);
    let s = p(&format!("{chain} {cycle} margin: var(--v{}) var(--c7, 4px) {nested}", n - 1));
    assert_eq!([s.margin_top, s.margin_right, s.margin_bottom], [Px(5.0), Px(4.0), Px(6.0)]);
}

/// Chrome 159 on a desktop has 0px for the insets, and none of the others.
#[test]
fn env_is_the_value_or_the_fallback() {
    check_indents(&[
        ("text-indent: env(safe-area-inset-top)", 0.0),
        ("text-indent: env(safe-area-inset-left, 20px)", 0.0),
        ("text-indent: calc(1px + env(safe-area-max-inset-bottom, 20px))", 1.0),
        ("text-indent: env(keyboard-inset-height, 20px)", 0.0),
        ("text-indent: calc(2px * env(preferred-text-scale, 5))", 2.0),
        ("text-indent: ENV( x , 20px )", 20.0),
        ("text-indent: env(SAFE-AREA-INSET-TOP, 20px)", 20.0),
        ("text-indent: env(safe-area-inset-width, 20px)", 20.0),
        ("text-indent: env(titlebar-area-width, 20px)", 20.0),
        ("text-indent: env(safe-area-inset-top 1, 20px)", 20.0),
        ("text-indent: env(x 1 2, 20px)", 20.0),
        ("text-indent: env(--x, 20px)", 20.0),
        ("text-indent: env(x, env(y, 20px))", 20.0),
        ("text-indent: env(x, var(--p))", 7.0),
        ("text-indent: var(--none, env(x, 20px))", 20.0),
        ("--q: env(x, 20px); text-indent: var(--q)", 20.0),
        ("--q: env(x); text-indent: var(--q, 20px)", 20.0),
        // Invalid when it is computed: what is inherited.
        ("text-indent: env(x)", 9.0),
        ("text-indent: env(x, y)", 9.0),
        ("text-indent: env(x,)", 9.0),
        // Invalid when it is parsed: the one before it.
        ("text-indent: env()", 3.0),
        ("text-indent: env(1px, 2px)", 3.0),
        ("text-indent: env(x y, 2px)", 3.0),
        ("text-indent: env(x -1, 2px)", 3.0),
        ("text-indent: env(x 1.5, 2px)", 3.0),
        ("text-indent: env(x 2px)", 3.0),
        ("text-indent: env(x, 1px !important)", 3.0),
    ]);
}
