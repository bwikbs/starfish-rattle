// Ported from starfish-rs crates/style/src/lib.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The background, `border-radius`, `box-shadow`, and `transform` for HTML boxes. The tables agree with the computed values of Chrome 159
//! except where they say so.

use starfish_css::parse_stylesheet;
use starfish_dom::{Document, NodeId};
use starfish_html::parse;
use starfish_style::*;

/// The first element with the tag.
fn find(doc: &Document, tag: &str) -> NodeId {
    (0..doc.len())
        .map(NodeId::from_index)
        .find(|n| doc.tag_name(*n) == Some(tag))
        .unwrap_or_else(|| panic!("no <{tag}> found"))
}

fn of(html: &str, css: &str, tag: &str) -> ComputedStyle {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    style_tree(&doc, &[parse_stylesheet(css)]).computed(find(&doc, tag)).clone()
}

fn div(css: &str) -> ComputedStyle {
    of("<div>x</div>", &format!("div {{ {css} }}"), "div")
}

fn gradient(css: &str) -> LinearGradient {
    div(css).background_image.as_deref().cloned().unwrap_or_else(|| panic!("no gradient: {css}"))
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

const RED: Rgba = rgba(255, 0, 0, 255);
const LIME: Rgba = rgba(0, 255, 0, 255);
const BLUE: Rgba = rgba(0, 0, 255, 255);
const BLACK: Rgba = rgba(0, 0, 0, 255);
const NONE: Rgba = rgba(0, 0, 0, 0);

// --- of starfish-rs ---

#[test]
fn gradient_to_right_two_stops() {
    let g = gradient("background: linear-gradient(to right, red, blue)");
    assert_eq!(g.line, GradientLine::Angle(90.0));
    assert_eq!(g.stops.len(), 2);
    assert_eq!(g.stops[0].color, RED);
    assert_eq!(g.stops[1].color, BLUE);
}

#[test]
fn gradient_angle_deg() {
    let g = gradient("background: linear-gradient(45deg, #000, #fff)");
    assert_eq!(g.line, GradientLine::Angle(45.0));
    assert_eq!(g.stops.len(), 2);
}

#[test]
fn gradient_default_direction_to_bottom() {
    let g = gradient("background: linear-gradient(red, lime, blue)");
    assert_eq!(g.line, GradientLine::Angle(180.0));
    assert_eq!(g.stops.len(), 3);
}

#[test]
fn gradient_with_rgba_and_percent_stops() {
    let g = gradient("background: linear-gradient(90deg, rgba(255,0,0,0.5) 0%, blue 100%)");
    assert_eq!(g.stops.len(), 2);
    assert_eq!(g.stops[0].color, rgba(255, 0, 0, 128));
    assert_eq!(g.stops[0].pos, Some(Length::Percent(0.0)));
    assert_eq!(g.stops[1].pos, Some(Length::Percent(100.0)));
}

#[test]
fn background_solid_no_regression() {
    let s = div("background: red");
    assert_eq!((s.background_color, s.background_image), (RED, None));
}

#[test]
fn border_radius_shorthand_forms() {
    for (value, want) in [
        ("8px", [8.0; 4]), ("1px 2px", [1.0, 2.0, 1.0, 2.0]), ("1px 2px 3px", [1.0, 2.0, 3.0, 2.0]),
        ("1px 2px 3px 4px", [1.0, 2.0, 3.0, 4.0]),
    ] {
        assert_eq!(div(&format!("border-radius: {value}")).border_radius, want.map(Length::Px), "{value}");
    }
}

#[test]
fn box_shadow_forms() {
    assert_eq!(
        div("box-shadow: 2px 3px 4px 1px #000").box_shadow.as_deref(),
        Some(&BoxShadow { offset_x: 2.0, offset_y: 3.0, blur: 4.0, spread: 1.0, color: BLACK })
    );
    let s = div("box-shadow: 2px 2px red").box_shadow.unwrap();
    assert_eq!((s.blur, s.spread), (0.0, 0.0));
    assert_eq!(s.color, RED);
    assert_eq!(div("box-shadow: none").box_shadow, None);
}

#[test]
fn visual_effects_not_inherited() {
    let p = of(
        "<div><p>x</p></div>",
        "div { border-radius: 10px; opacity: 0.5; box-shadow: 1px 1px #000; \
         background: linear-gradient(red, blue) red }",
        "p",
    );
    assert_eq!(p.border_radius, [Length::Px(0.0); 4]);
    assert_eq!(p.opacity, 1.0);
    assert_eq!(p.box_shadow, None);
    assert_eq!((p.background_color, p.background_image), (NONE, None));
}

// --- new ---

#[test]
fn gradient_lines() {
    let corner = |right, bottom| GradientLine::Corner { right, bottom };
    for (line, want) in [
        ("0", GradientLine::Angle(0.0)), ("-45DEG", GradientLine::Angle(-45.0)),
        (".25turn", GradientLine::Angle(90.0)), ("100grad", GradientLine::Angle(90.0)),
        ("1rad", GradientLine::Angle(57.295_78)), ("to top", GradientLine::Angle(0.0)),
        ("to right", GradientLine::Angle(90.0)), ("to bottom", GradientLine::Angle(180.0)),
        ("to left", GradientLine::Angle(270.0)), ("to top left", corner(false, false)),
        ("TO Right Top", corner(true, false)), ("to bottom left", corner(false, true)),
        ("to right bottom", corner(true, true)),
    ] {
        assert_eq!(gradient(&format!("background: linear-gradient({line}, red, blue)")).line, want, "{line}");
    }
    for huge in ["1e99deg", "-1e99turn", "1e38rad", "1e99grad"] {
        let line = gradient(&format!("background: linear-gradient({huge}, red, blue)")).line;
        assert!(matches!(line, GradientLine::Angle(a) if a.is_finite()), "{huge}: {line:?}");
    }
}

#[test]
fn gradient_stops() {
    let (px, pct) = (|v| Some(Length::Px(v)), |v| Some(Length::Percent(v)));
    for (stops, want) in [
        ("red 20px 40px, blue", vec![(RED, px(20.0)), (RED, px(40.0)), (BLUE, None)]),
        ("red 0 0", vec![(RED, px(0.0)), (RED, px(0.0))]),
        ("red -20px, lime, blue 150%", vec![(RED, px(-20.0)), (LIME, None), (BLUE, pct(150.0))]),
        ("red 1em, blue 1rem", vec![(RED, px(10.0)), (BLUE, px(16.0))]),
        (
            "rgba(255 0 0 / .5) 10% 5px, hsl(120, 100%, 50%), transparent",
            vec![(rgba(255, 0, 0, 128), pct(10.0)), (rgba(255, 0, 0, 128), px(5.0)), (LIME, None), (NONE, None)],
        ),
    ] {
        let g = gradient(&format!("font-size: 10px; background-image: linear-gradient({stops})"));
        let got: Vec<_> = g.stops.iter().map(|s| (s.color, s.pos)).collect();
        assert_eq!(got, want, "{stops}");
    }
    // The end of the sheet closes a gradient.
    assert_eq!(of("<p>", "p { background: linear-gradient(red, blue", "p").background_image.unwrap().stops.len(), 2);
}

#[test]
fn background_image_values() {
    let kept = div("background-image: linear-gradient(lime, lime)").background_image;
    let with = |v: &str| div(&format!("background-image: linear-gradient(lime, lime); background-image: {v}"));
    for bad in [
        "linear-gradient(1, red, blue)", "linear-gradient(5px, red, blue)", "linear-gradient(to, red, blue)",
        "linear-gradient(to left right, red, blue)", "linear-gradient(to top top, red, blue)",
        "linear-gradient(to center, red, blue)", "linear-gradient(top, red, blue)",
        "linear-gradient(to top left top, red, blue)", "linear-gradient(45deg to top, red, blue)",
        "linear-gradient(45deg red, blue)", "linear-gradient(20px red, blue)", "linear-gradient()",
        "linear-gradient(red 1px 2px 3px, blue)", "linear-gradient(red 0, blue 1)", "linear-gradient(red, blue,)",
        "linear-gradient(, red, blue)", "linear-gradient(red,, blue)", "linear-gradient(red blue)",
        "linear-gradient(red, foo)", "linear-gradient(red, blue) x", "linear-gradient(red, blue 5deg)",
        "linear-gradient(red auto, blue)", "none none", "red", "",
        // Chrome takes these.
        "linear-gradient(red)", "linear-gradient(45deg, red 5px)", "linear-gradient(red, 30%, blue)",
        "linear-gradient(in oklab, red, blue)",
        "linear-gradient(red calc(1px + 1), blue)", "linear-gradient(red, blue), linear-gradient(red, blue)",
        "url(x)", "radial-gradient(red, blue)",
    ] {
        assert_eq!(with(bad).background_image, kept, "{bad:?}");
    }
    for none in ["none", "NONE", "initial", "unset"] {
        assert_eq!(with(none).background_image, None, "{none}");
    }
    let s = div("background: red; background-image: LINEAR-gradient(red, blue)");
    assert_eq!((s.background_color, s.background_image.is_some()), (RED, true));
}

#[test]
fn background_values() {
    let with = |v: &str| {
        let s = div(&format!("background: linear-gradient(lime, lime) lime; background: {v}"));
        (s.background_color, s.background_image.map(|g| g.stops[0].color))
    };
    for (value, color, image) in [
        ("none", NONE, None), ("transparent", NONE, None), ("blue", BLUE, None), ("none blue", BLUE, None),
        ("blue none", BLUE, None), ("linear-gradient(red, blue)", NONE, Some(RED)),
        ("linear-gradient(red, blue) blue", BLUE, Some(RED)), ("blue linear-gradient(red, blue)", BLUE, Some(RED)),
        ("initial", NONE, None), ("unset", NONE, None), ("inherit", NONE, None),
        ("none, none", NONE, None),
    ] {
        assert_eq!(with(value), (color, image), "{value}");
    }
    let kept = (LIME, Some(LIME));
    // A gradient fills the box with all of these, as in Chrome's picture.
    for part in [
        "0 0", "0px 0em", "left top", "center", "30% 70%", "right 10% bottom 0", "no-repeat", "repeat-x", "repeat-y",
        "round", "repeat space", "scroll", "local", "0 0 / auto", "0 0 / cover", "0 0 / contain", "0 0 / 100%",
        "left / 100% 100%", "0 0 / auto 100%", "center / cover no-repeat local", "padding-box border-box",
    ] {
        assert_eq!(with(part), (NONE, None), "{part}");
        assert_eq!(with(&format!("url(x) {part} blue")), (BLUE, None), "{part}");
        assert_eq!(with(&format!("linear-gradient(red, blue) {part}")), (NONE, Some(RED)), "{part}");
        assert_eq!(with(&format!("{part} linear-gradient(red, blue) blue")), (BLUE, Some(RED)), "{part}");
    }
    // These change it, so it is not drawn.
    for part in [
        "10px", "10px top", "left 10px", "0 1em", "left 10px top", "left top 10px", "top left 10px", "top 10px left",
        "center top 10px", "center left 10px", "left 10px center", "top 10px center", "center 10px",
        "left 10px top 10px", "top 10px left 10px", "calc(1px + 1%) -5px", "10px / cover", "0 0 / 10px auto",
        "left/50%", "0 0 / 100% 50%", "0 0 / 0", "0 0 / calc(100% - 1px)", "calc(1px) 0", "calc(1px + 1%) 0", "round(1px, 2px) 0", "0 0 / 1vw", "fixed", "border-box", "padding-box",
        "border-box padding-box", "border-box border-box", "text", "border-box text", "border-box fixed padding-box",
        "center/cover no-repeat fixed",
    ] {
        assert_eq!(with(part), (NONE, None), "{part}");
        assert_eq!(with(&format!("linear-gradient(red, blue) {part}")), kept, "{part}");
        assert_eq!(with(&format!("{part} linear-gradient(red, blue) blue")), (BLUE, None), "{part}");
    }
    // Images that are not drawn.
    let long = format!("linear-gradient({}blue)", "red, ".repeat(300));
    for image in [
        "url(x)", "url('x')", "url(x), url(y) top, none", "radial-gradient(red, blue)", "conic-gradient(red, blue)",
        "-webkit-linear-gradient(top, red, blue)", "repeating-linear-gradient(red, blue)", "image-set('x' 1x)",
        "linear-gradient(red, blue), none", "none, linear-gradient(red, blue)", "url(x), linear-gradient(red, blue)",
        "linear-gradient(red, blue), linear-gradient(red, blue)", "linear-gradient(red, 30%, blue)",
        "linear-gradient(in oklab, red, blue)", "linear-gradient(red)",
        "linear-gradient(red 1cap, blue)", &long,
        // Chrome drops this one with its color.
        "linear-gradient(red, foo)",
    ] {
        assert_eq!(with(image), kept, "{image}");
        assert_eq!(with(&format!("{image} blue")), (BLUE, None), "{image} blue");
    }
    assert_eq!(with("url(x), blue"), (BLUE, None));
    for bad in [
        "blue bogus", "bogus", "none none", "blue blue", "blue red", "#12", "rgb(1, 2)", "blue, url(x)", "url(x),",
        ", blue",
        "linear-gradient(red, blue) linear-gradient(red, blue)", "url(x) none", "red, linear-gradient(red, blue)",
        "left right", "left left", "top 10px", "10px left", "center 10px top", "left center 10px", "10px 10px 10px",
        "left top left", "left blue top", "left 1px top 1px 1px", "/ cover", "0 0 /", "0 0 / -5px", "0 0 / cover cover",
        "0 0 / auto auto auto", "0 0 / red", "5", "repeat-x repeat", "repeat repeat repeat", "fixed scroll", "red-box",
        "border-box padding-box content-box", "padding-box border-box text", "text text", "1s", "'x'", "foo(x) blue", "blue inherit",
        "",
        // Chrome takes these.
        "oklch(0.5 0.1 90)", "1cap", "min(1%, 2px)",
    ] {
        assert_eq!(with(bad), kept, "{bad:?}");
    }
}

#[test]
fn background_resets_what_it_leaves_out() {
    assert_eq!(of("<body bgcolor=red>", "", "body").background_color, RED);
    assert_eq!(of("<body bgcolor=red style='background: none'>", "", "body").background_color, NONE);
    assert_eq!(of("<body bgcolor=red style='background: none bogus'>", "", "body").background_color, RED);
}

#[test]
fn background_color_values() {
    for (value, want) in [
        ("blue", BLUE), ("transparent", NONE), ("hsla(120, 100%, 50%, .5)", rgba(0, 255, 0, 128)),
        ("r\\65 d x", LIME), ("blue bogus", LIME), ("blue blue", LIME), ("none", LIME), ("url(x)", LIME),
        ("linear-gradient(red, blue)", LIME), ("5", LIME), ("", LIME),
        ("CurrentColor", BLACK), ("currentcolor blue", LIME),
    ] {
        let s = div(&format!("background-color: lime; background-color: {value}"));
        assert_eq!(s.background_color, want, "{value}");
    }
}

/// It is the color of the element itself, whatever comes after it or from its parent.
#[test]
fn a_background_can_have_the_color_of_the_text() {
    for (css, want) in [
        ("div { color: red } p { background-color: currentcolor }", RED),
        ("p { background-color: currentcolor; color: red }", RED),
        ("p { background: linear-gradient(red, blue) currentcolor; color: red }", RED),
        ("p { background: currentcolor currentcolor; color: red }", NONE),
        ("p { background: currentcolor; background-color: blue; color: red }", BLUE),
        ("p { background-color: currentcolor; background: none; color: red }", NONE),
        ("p { background-color: currentcolor; background-color: initial; color: red }", NONE),
        ("div { background: currentcolor; color: red } p { color: blue }", NONE),
        ("div { background: currentcolor; color: red } p { color: blue; background: inherit }", BLUE),
        ("div { background: currentcolor; color: red } p { color: blue; background-color: inherit }", BLUE),
        ("div { background: red } p { background: currentcolor; background: inherit }", RED),
        ("div { background: red } p { background: currentcolor; background-color: inherit }", RED),
    ] {
        assert_eq!(of("<div><p>x</p></div>", css, "p").background_color, want, "{css}");
    }
}

#[test]
fn a_gradient_can_have_the_color_of_the_text() {
    for property in ["background", "background-image"] {
        for css in ["color: lime", "color: var(--no, lime)", "color: blue; color: lime"] {
            let g = gradient(&format!("{property}: linear-gradient(currentcolor 1px 2px, blue, CurrentColor); {css}"));
            let colors: Vec<Rgba> = g.stops.iter().map(|s| s.color).collect();
            assert_eq!(colors, [LIME, LIME, BLUE, LIME], "{property} {css}");
        }
    }
}

#[test]
fn border_radius_values() {
    let (px, pct) = (Length::Px, Length::Percent);
    let kept = [px(77.0); 4];
    for (value, want) in [
        ("10%", [pct(10.0); 4]), ("10% 5px", [pct(10.0), px(5.0), pct(10.0), px(5.0)]), ("0", [px(0.0); 4]),
        ("1em 1rem", [px(10.0), px(16.0), px(10.0), px(16.0)]), ("initial", [px(0.0); 4]), ("unset", [px(0.0); 4]),
        ("1e99px", [px(1e9); 4]), ("calc(1px)", [px(1.0); 4]), ("calc(-1px)", [px(0.0); 4]),
        ("calc(1% - 1px) 1%", [Length::Calc { percent: 1.0, px: -1.0 }, pct(1.0), Length::Calc { percent: 1.0, px: -1.0 }, pct(1.0)]),
        ("1px 2px 3px 4px 5px", kept), ("5", kept), ("-1px", kept), ("1px -1px", kept), ("1px /", kept),
        ("/ 1px", kept), ("auto", kept), ("none", kept), ("1px, 2px", kept), ("1px bogus", kept), ("", kept),
        // Chrome takes these.
        ("1px / 2px", kept),
    ] {
        let s = div(&format!("font-size: 10px; border-radius: 77px; border-radius: {value}"));
        assert_eq!(s.border_radius, want, "{value}");
    }
}

#[test]
fn box_shadow_values() {
    let shadow = |[offset_x, offset_y, blur, spread]: [f32; 4], color| {
        Some(BoxShadow { offset_x, offset_y, blur, spread, color })
    };
    let text = rgba(1, 2, 3, 255);
    let with = |v: &str| {
        div(&format!("font-size: 10px; box-shadow: 77px 77px lime; box-shadow: {v}; color: rgb(1, 2, 3)")).box_shadow.as_deref().copied()
    };
    for (value, lengths, color) in [
        ("1px 2px", [1.0, 2.0, 0.0, 0.0], text), ("1px 2px 3px", [1.0, 2.0, 3.0, 0.0], text),
        ("1px 2px 3px 4px", [1.0, 2.0, 3.0, 4.0], text), ("red 1px 2px 3px 4px", [1.0, 2.0, 3.0, 4.0], RED),
        ("-1px -2px 0 -3px red", [-1.0, -2.0, 0.0, -3.0], RED), ("0 0", [0.0; 4], text),
        ("1px 1px currentColor", [1.0, 1.0, 0.0, 0.0], text), ("currentcolor 1px 1px", [1.0, 1.0, 0.0, 0.0], text),
        ("1px 1px rgba(0, 0, 0, .5)", [1.0, 1.0, 0.0, 0.0], rgba(0, 0, 0, 128)),
        ("hsl(120 100% 50% / .5) 1em 1rem", [10.0, 16.0, 0.0, 0.0], rgba(0, 255, 0, 128)),
        ("1e99px -1e99px 1e99px", [1e9, -1e9, 1e9, 0.0], text),
        ("calc(1px - 2px) 1vw calc(1em - 9px) calc(-1px)", [-1.0, 8.0, 1.0, -1.0], text),
        ("0 0 calc(1px - 2px) red", [0.0; 4], RED),
    ] {
        assert_eq!(with(value), shadow(lengths, color), "{value}");
    }
    for bad in [
        "1px", "1px 2px 3px 4px 5px", "red 1px 2px blue", "1px 1px red blue", "1px red 2px", "1px 2px red 3px",
        "0 0 -1px", "1px 1px 10%", "1px 5", "none none", "none, 1px 1px", "1px 1px none", "1px 1px,", "1px 1px bogus",
        "red", "1px 1px / 2px", "",
        // Chrome takes these.
        "inset 1px 1px", "1px 1px red inset", "1px 1px, 2px 2px",
    ] {
        assert_eq!(with(bad), shadow([77.0, 77.0, 0.0, 0.0], LIME), "{bad:?}");
    }
    for none in ["none", "initial", "unset", "inherit"] {
        assert_eq!(with(none), None, "{none}");
        // The last declaration says whether the color is that of the text.
        assert_eq!(with(&format!("1px 1px; box-shadow: {none}")), None, "{none}");
    }
    assert_eq!(with("1px 1px; box-shadow: 2px 2px red"), shadow([2.0, 2.0, 0.0, 0.0], RED));
    assert_eq!(with("1px 1px; box-shadow: 2px 2px red x"), shadow([1.0, 1.0, 0.0, 0.0], text));
}

#[test]
fn inherit() {
    let p = |around: &str, own: &str| of("<div><p>x</p></div>", &format!("div {{ {around} }} p {{ {own} }}"), "p");
    let around = "border-radius: 1px 2%; background: linear-gradient(red, blue) red";
    let s = p(around, "border-radius: inherit; background-image: inherit");
    assert_eq!(s.border_radius, div(around).border_radius);
    assert_eq!((s.background_color, s.background_image), (NONE, div(around).background_image));
    let s = p(around, "background: inherit");
    assert_eq!((s.background_color, s.background_image), (RED, div(around).background_image));
    // The width of a parent whose border has no style.
    let width = |around: &str| p(around, "border-style: solid; border-width: inherit").border_top_width;
    assert_eq!(width(""), 3.0);
    assert_eq!(width("border: 9px solid"), 9.0);
    assert_eq!(width("border: 0 solid"), 0.0);
}

#[test]
fn hr_has_the_color_of_its_text() {
    let hr = |css: &str| of("<hr>", css, "hr").border_color[0];
    assert_eq!(hr("body { color: lime }"), rgba(128, 128, 128, 255));
    assert_eq!(hr("hr { color: red }"), RED);
}

#[test]
fn reserved_words_are_no_font_families() {
    let with = |v: &str| div(&format!("font-family: kept; font-family: {v}")).font_family.join("|");
    for bad in [
        "inherit, inherit", "INHERIT, a", "a, inherit", "initial, a", "unset, a", "revert, a", "revert-layer, a",
        "default", "a, default",
    ] {
        assert_eq!(with(bad), "kept", "{bad}");
    }
    for (good, want) in [("inherit x", "inherit x"), ("x default", "x default"), ("'inherit', a", "inherit|a")] {
        assert_eq!(with(good), want, "{good}");
    }
}

#[test]
fn hostile_values() {
    let many = |n: usize| format!("linear-gradient({}blue)", "red,".repeat(n));
    assert_eq!(gradient(&format!("background: {}", many(63))).stops.len(), 64);
    assert_eq!(gradient(&format!("background: {}", many(200))).stops.len(), 64);
    // The longest one that is read, and one byte more.
    let of_length = |n: usize| format!("background-image: linear-gradient(red {}%, blue)", "0".repeat(n - 11));
    assert!(div(&of_length(1024)).background_image.is_some());
    assert!(div(&of_length(1025)).background_image.is_none());
    // An invalid stop counts even where it would not be kept.
    let invalid = format!("linear-gradient({}x)", "red,".repeat(100));
    for value in [
        invalid, many(100_000), "none,".repeat(100_000) + "red", "1px ".repeat(100_000), "/".repeat(100_000),
        "linear-gradient(".repeat(100_000), "(".repeat(100_000),
    ] {
        for name in ["background", "background-image", "background-color", "border-radius", "box-shadow"] {
            let s = of("<div>", &format!("div {{ {name}: {value}"), "div");
            assert_eq!(s, of("<div>", "", "div"), "{name}: {}", &value[..20]);
        }
    }
}

// --- `transform`, of which starfish-rs @ 9ca8365 has the first four tests ---

fn px(x: f32, y: f32) -> Option<[Length; 2]> {
    Some([Length::Px(x), Length::Px(y)])
}

#[test]
fn transform_translate_two_and_axis() {
    assert_eq!(div("transform: translate(20px, 10px)").translate(), px(20.0, 10.0));
    assert_eq!(div("transform: translateX(5px)").translate(), px(5.0, 0.0));
    assert_eq!(div("transform: translateY(5px)").translate(), px(0.0, 5.0));
}

#[test]
fn transform_translate_percent() {
    let want = Some([Length::Percent(50.0), Length::Percent(100.0)]);
    assert_eq!(div("transform: translate(50%, 100%)").translate(), want);
}

#[test]
fn transform_none_and_bad_fn() {
    assert_eq!(div("transform: translateX(5px); transform: none").translate(), None);
    assert_eq!(div("transform: perspective(100px) foo(1)").translate(), None);
}

#[test]
fn transform_not_inherited() {
    let p = |css: &str| of("<div><p>x</p></div>", &format!("div {{ transform: translate(5px, 50%) }} {css}"), "p").translate();
    assert_eq!(p(""), None);
    let parent = Some([Length::Px(5.0), Length::Percent(50.0)]);
    for (css, want) in [
        ("transform: inherit", parent),
        ("-webkit-transform: inherit", parent),
        ("transform: scale(1); transform: initial", None),
        ("transform: scale(1); -webkit-transform: unset", None),
        ("transform: scale(1); all: unset", None),
        ("transform: var(--no)", None),
    ] {
        assert_eq!(p(&format!("p {{ {css} }}")), want, "{css}");
    }
}

/// All as in Chrome, but for what is after the first function that turns or scales.
#[test]
fn how_far_a_transform_moves() {
    use Length::{Calc, Percent, Px};
    let calc = |percent: f32, px: f32| Calc { percent, px };
    for (value, x, y) in [
        ("TRANSLATEx(5PX)", Px(5.0), Px(0.0)),
        ("translate(0)", Px(0.0), Px(0.0)),
        ("translate( 5px/**/, 6px )", Px(5.0), Px(6.0)),
        ("translate(1em, 5vw)", Px(10.0), Px(40.0)),
        ("translateX(calc(-100% - 8px))", calc(-100.0, -8.0), Px(0.0)),
        ("translateY(calc(50% + 0px))", Px(0.0), Percent(50.0)),
        ("translate3d(10%, 20px, 3px)", Percent(10.0), Px(20.0)),
        ("translateZ(3px)", Px(0.0), Px(0.0)),
        ("matrix(1, 0, 0, 1, 5, 6)", Px(5.0), Px(6.0)),
        // They add up.
        ("translate(5px, 6px) translate(100%)", calc(100.0, 5.0), Px(6.0)),
        ("translateX(5px)translateY(50%) translate(calc(10% + 1px), 10%)", calc(10.0, 6.0), Percent(60.0)),
        ("translateX(-50%) translateX(50%)", Px(0.0), Px(0.0)),
        // Past what does nothing, up to what does more.
        ("scale(1) rotate(0) translateX(5px)", Px(5.0), Px(0.0)),
        ("scaleX(1) scaleY(100%) scaleZ(1) scale3d(1, 1, 1) translateX(5px)", Px(5.0), Px(0.0)),
        ("rotateX(0) rotateY(0deg) rotateZ(0) rotate3d(0, 0, 1, 0turn) translateX(5px)", Px(5.0), Px(0.0)),
        ("skew(0) skew(0, 0deg) skewX(0) skewY(0) translateX(5px)", Px(5.0), Px(0.0)),
        ("perspective(9px) perspective(none) perspective(0) translateX(5px)", Px(5.0), Px(0.0)),
        ("translateX(5px) scale(2) translateX(6px)", Px(5.0), Px(0.0)),
        ("translateX(5px) matrix(1, 0, 0, -1, 7, 7) translateX(6px)", Px(5.0), Px(0.0)),
        // Numbers have an end, and there is no NaN.
        ("translate(1e39px, calc(-1px / 0))", Px(1e9), Px(-1e9)),
        ("translate(1e39%, calc(0px / 0))", Percent(1e9), Px(0.0)),
        ("translateX(1e9px) translateX(1e9px) translateX(-1e39px)", Px(0.0), Px(0.0)),
        ("translateX(1e9%) translateX(1e9%) translateX(-1e39%)", Px(0.0), Px(0.0)),
        ("matrix(1, 0, 0, 1, 1e39, -1e39)", Px(1e9), Px(-1e9)),
    ] {
        let got = div(&format!("font-size: 10px; transform: translateX(77px); transform: {value}")).translate();
        assert_eq!(got, Some([x, y]), "{value}");
    }
    for value in [
        "scale(1, 2)", "scale(0)", "scaleX(200%)", "scaleY(-1)", "scaleZ(2)", "scale3d(1, 1, 2)", "rotate(10deg)", "rotateX(1rad)",
        "rotateY(1turn)", "rotateZ(1grad)", "rotate3d(0, 0, 1, 10deg)", "skew(10deg)", "skew(0, 5deg)", "skewX(10deg)",
        "skewY(10deg)", "matrix(2, 0, 0, 1, 5, 6)", "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 5, 6, 7, 1)",
    ] {
        let got = div(&format!("transform: translateX(77px); transform: {value} translateX(5px)")).translate();
        assert_eq!(got, px(0.0, 0.0), "{value}");
    }
}

#[test]
fn an_invalid_transform_leaves_the_one_before() {
    for value in [
        "translate(5)", "translate(5px 6px)", "translate(5px,)", "translate(,5px)", "translate()", "translate(5px, 6px, 7px)",
        "translateX(5px, 6px)", "translateX (5px)", "translateX(auto)", "translateX(5foo)", "translateX(calc(5))",
        "translate3d(1px, 2px)", "translate3d(1px, 2px, 3%)", "translateZ(3%)", "matrix(1, 0, 0, 1, 5px, 6px)",
        "matrix(1, 0, 0, 1, 5)", "matrix(1 0 0 1 5 6)", "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 5, 6, 7)",
        "matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 5px, 6, 7, 1)", "scale(1px)", "scale(1, 2, 3)", "scaleY(1, 1)", "scale3d(1, 1)",
        "rotate(1)", "rotate3d(0, 0, 1)", "rotate3d(0, 0, 1px, 0)", "skew(1deg, 2deg, 3deg)", "skewX(1deg, 1deg)",
        "perspective(-1px)", "perspective(10%)", "perspective(5)", "none none", "translateX(5px) none",
        "translateX(5px), translateX(5px)", "translateX(5px) foo", "foo(1)", "translateX(5px) foo(1)", "",
    ] {
        let got = div(&format!("transform: translateX(77px); transform: {value}")).translate();
        assert_eq!(got, px(77.0, 0.0), "{value}");
    }
}

/// How menus are hidden: the variables are of `:root`, with an `em` of 16px, and the box is deep below.
#[test]
fn a_transform_by_variables_and_nested_calc() {
    let calc = Length::Calc { percent: -100.0, px: -24.0 };
    let css = ":root { --w: 200px; --gap: 1.5rem; --sum: calc(200px + 2rem); --twice: calc(var(--sum) * 2); --minus: -1 }";
    for (value, x) in [
        ("calc(-1 * var(--w))", Length::Px(-200.0)),
        ("calc(-1 * (var(--w) + 8px))", Length::Px(-208.0)),
        ("calc(-100% - var(--gap))", calc),
        ("var(--sum)", Length::Px(232.0)),
        ("calc(-1 * var(--sum))", Length::Px(-232.0)),
        ("calc(-1 * (var(--sum) + 8px))", Length::Px(-240.0)),
        ("calc(var(--minus) * calc(var(--twice) - 4px))", Length::Px(-460.0)),
        ("calc(-1 * calc(100% + calc(8px + 1rem)))", calc),
        ("calc(-1 * var(--none, calc(8px + 1rem)))", Length::Px(-24.0)),
    ] {
        let css = format!("{css} nav {{ font-size: 10px; transform: translateX({value}) }}");
        let got = of("<section><div><div><nav>", &css, "nav").translate();
        assert_eq!(got, Some([x, Length::Px(0.0)]), "{value}");
    }
    // It nests up to a limit.
    for (depth, x) in [(32, 5.0), (33, 77.0), (100_000, 77.0)] {
        let nested = format!("{}5px{}", "calc(".repeat(depth), ")".repeat(depth));
        assert_eq!(div(&format!("transform: translateX(77px); transform: translateX({nested})")).translate(), px(x, 0.0), "{depth}");
    }
}

#[test]
fn a_transform_with_the_prefix_is_the_same_property() {
    for (css, want) in [
        ("transform: translateX(5px); -webkit-transform: translateX(6px)", px(6.0, 0.0)),
        ("-webkit-transform: translateX(6px); transform: translateX(5px)", px(5.0, 0.0)),
        ("-webkit-transform: translateX(6px); transform: bad", px(6.0, 0.0)),
        ("transform: translateX(6px); -webkit-transform: none", None),
        ("-ms-transform: translateX(6px)", None),
    ] {
        assert_eq!(div(css).translate(), want, "{css}");
    }
    // What an `<svg>` has is as it was: not that, nor percentages.
    let matrix = |css: &str| div(css).svg.and_then(|s| s.transform);
    let of_px = Some([1.0, 0.0, 0.0, 1.0, 5.0, 0.0]);
    assert_eq!(matrix("transform: translateX(5px); -webkit-transform: translateX(6px)"), of_px);
    assert_eq!(matrix("transform: translateX(5px); transform: translateX(6%); transform: scaleX(2)"), of_px);
}
