// Ported from starfish-rs crates/style/src/lib.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The properties of M2: position, float, flex, box limits, decorations, list markers and opacity.

use std::fmt::Debug;
use std::rc::Rc;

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

fn style(html: &str, css: &str) -> (Document, StyledTree) {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let tree = style_tree(&doc, &[parse_stylesheet(css)]);
    (doc, tree)
}

// --- of starfish-rs ---

#[test]
fn text_decoration_underline() {
    let (doc, t) = style("<p>x</p>", "p { text-decoration: underline }");
    let d = t.computed(find(&doc, "p")).text_decoration_line;
    assert!(d.contains(TextDecorationLine::UNDERLINE));
    assert!(!d.contains(TextDecorationLine::OVERLINE));
    assert!(!d.contains(TextDecorationLine::LINE_THROUGH));
}

#[test]
fn text_decoration_line_combines() {
    let (doc, t) = style("<p>x</p>", "p { text-decoration-line: underline overline }");
    let d = t.computed(find(&doc, "p")).text_decoration_line;
    assert!(d.contains(TextDecorationLine::UNDERLINE));
    assert!(d.contains(TextDecorationLine::OVERLINE));
    assert!(!d.contains(TextDecorationLine::LINE_THROUGH));
}

#[test]
fn text_decoration_none() {
    let (doc, t) = style("<p>x</p>", "p { text-decoration: none }");
    assert!(t.computed(find(&doc, "p")).text_decoration_line.is_none());
}

#[test]
fn text_decoration_shorthand_ignores_color_style() {
    // `underline` line keyword honored; `solid`/color ignored (M1).
    let (doc, t) = style("<p>x</p>", "p { text-decoration: underline solid red }");
    let d = t.computed(find(&doc, "p")).text_decoration_line;
    assert!(d.contains(TextDecorationLine::UNDERLINE));
}

#[test]
fn list_style_type_values() {
    let (doc, t) = style("<ul><li>a</li></ul>", "li { list-style-type: square }");
    assert_eq!(t.computed(find(&doc, "li")).list_style_type, ListStyleType::Square);
    let (doc2, t2) = style("<ul><li>a</li></ul>", "li { list-style-type: none }");
    assert_eq!(t2.computed(find(&doc2, "li")).list_style_type, ListStyleType::None);
}

#[test]
fn list_style_shorthand_type() {
    let (doc, t) = style("<ul><li>a</li></ul>", "ul { list-style: circle }");
    assert_eq!(t.computed(find(&doc, "ul")).list_style_type, ListStyleType::Circle);
}

#[test]
fn ua_list_style_defaults() {
    let (doc, t) = style("<ul><li>a</li></ul><ol><li>b</li></ol>", "");
    assert_eq!(t.computed(find(&doc, "ul")).list_style_type, ListStyleType::Disc);
    assert_eq!(t.computed(find(&doc, "ol")).list_style_type, ListStyleType::Decimal);
}

#[test]
fn list_style_inherits_to_li() {
    let (doc, t) = style("<ul><li>a</li></ul>", "ul { list-style-type: square }");
    // <li> has no own list-style-type → inherits the <ul>'s computed Square.
    assert_eq!(t.computed(find(&doc, "li")).list_style_type, ListStyleType::Square);
}

#[test]
fn text_decoration_not_inherited() {
    let (doc, t) = style(
        "<p>a<span>b</span></p>",
        "p { text-decoration: underline }",
    );
    // span does not inherit the parent's text-decoration-line.
    assert!(t.computed(find(&doc, "span")).text_decoration_line.is_none());
}

#[test]
fn position_values() {
    use Position::*;
    for (kw, want) in [
        ("static", Static),
        ("relative", Relative),
        ("absolute", Absolute),
        ("fixed", Fixed),
    ] {
        let (doc, t) = style("<p>x</p>", &format!("p {{ position: {kw} }}"));
        assert_eq!(t.computed(find(&doc, "p")).position, want);
    }
}

#[test]
fn position_bogus_stays_static() {
    let (doc, t) = style("<p>x</p>", "p { position: sticky-ish }");
    assert_eq!(t.computed(find(&doc, "p")).position, Position::Static);
}

#[test]
fn float_values() {
    let (doc, t) = style("<p>x</p>", "p { float: left }");
    assert_eq!(t.computed(find(&doc, "p")).float, Float::Left);
    let (doc2, t2) = style("<p>x</p>", "p { float: right }");
    assert_eq!(t2.computed(find(&doc2, "p")).float, Float::Right);
    let (doc3, t3) = style("<p>x</p>", "p { float: none }");
    assert_eq!(t3.computed(find(&doc3, "p")).float, Float::None);
}

#[test]
fn clear_both() {
    let (doc, t) = style("<p>x</p>", "p { clear: both }");
    assert_eq!(t.computed(find(&doc, "p")).clear, Clear::Both);
}

#[test]
fn offset_lengths_incl_negative_and_percent() {
    let (doc, t) = style(
        "<p>x</p>",
        "p { top: 10px; left: -5px; right: 50%; bottom: auto }",
    );
    let p = t.computed(find(&doc, "p"));
    assert_eq!(p.top, Length::Px(10.0));
    assert_eq!(p.left, Length::Px(-5.0));
    assert_eq!(p.right, Length::Percent(50.0));
    assert_eq!(p.bottom, Length::Auto);
}

#[test]
fn positioning_not_inherited() {
    let (doc, t) = style(
        "<div><p>x</p></div>",
        "div { position: relative; float: left; clear: both; top: 5px }",
    );
    let p = t.computed(find(&doc, "p"));
    assert_eq!(p.position, Position::Static);
    assert_eq!(p.float, Float::None);
    assert_eq!(p.clear, Clear::None);
    assert_eq!(p.top, Length::Auto);
}

#[test]
fn display_flex_and_inline_flex() {
    let (doc, t) = style("<div>x</div>", "div { display: flex }");
    assert_eq!(t.computed(find(&doc, "div")).display, Display::Flex);
    let (doc2, t2) = style("<div>x</div>", "div { display: inline-flex }");
    assert_eq!(t2.computed(find(&doc2, "div")).display, Display::InlineFlex);
}

#[test]
fn flex_direction_and_bogus_default() {
    let (doc, t) = style("<div>x</div>", "div { flex-direction: column-reverse }");
    assert_eq!(
        t.computed(find(&doc, "div")).flex_direction,
        FlexDirection::ColumnReverse
    );
    // bogus → keeps initial Row.
    let (doc2, t2) = style("<div>x</div>", "div { flex-direction: sideways }");
    assert_eq!(t2.computed(find(&doc2, "div")).flex_direction, FlexDirection::Row);
}

#[test]
fn flex_wrap_wrap_and_wrap_reverse_deferred() {
    let (doc, t) = style("<div>x</div>", "div { flex-wrap: wrap }");
    assert_eq!(t.computed(find(&doc, "div")).flex_wrap, FlexWrap::Wrap);
    // wrap-reverse deferred → ignored, stays Nowrap.
    let (doc2, t2) = style("<div>x</div>", "div { flex-wrap: wrap-reverse }");
    assert_eq!(t2.computed(find(&doc2, "div")).flex_wrap, FlexWrap::Nowrap);
}

#[test]
fn justify_content_values() {
    let (doc, t) = style("<div>x</div>", "div { justify-content: space-between }");
    assert_eq!(
        t.computed(find(&doc, "div")).justify_content,
        JustifyContent::SpaceBetween
    );
    let (doc2, t2) = style("<div>x</div>", "div { justify-content: space-evenly }");
    assert_eq!(
        t2.computed(find(&doc2, "div")).justify_content,
        JustifyContent::SpaceEvenly
    );
}

#[test]
fn align_items_and_self() {
    let (doc, t) = style("<div>x</div>", "div { align-items: center }");
    assert_eq!(t.computed(find(&doc, "div")).align_items, AlignItems::Center);
    let (doc2, t2) = style("<div>x</div>", "div { align-self: flex-end }");
    assert_eq!(t2.computed(find(&doc2, "div")).align_self, AlignSelf::FlexEnd);
    // default align-self is Auto.
    let (doc3, t3) = style("<div>x</div>", "div { color: red }");
    assert_eq!(t3.computed(find(&doc3, "div")).align_self, AlignSelf::Auto);
}

#[test]
fn flex_longhands() {
    let (doc, t) = style(
        "<div>x</div>",
        "div { flex-grow: 2; flex-shrink: 0; flex-basis: 100px }",
    );
    let d = t.computed(find(&doc, "div"));
    assert_eq!(d.flex_grow, 2.0);
    assert_eq!(d.flex_shrink, 0.0);
    assert_eq!(d.flex_basis, Length::Px(100.0));
    // defaults.
    let (doc2, t2) = style("<div>x</div>", "div { color: red }");
    let d2 = t2.computed(find(&doc2, "div"));
    assert_eq!(d2.flex_grow, 0.0);
    assert_eq!(d2.flex_shrink, 1.0);
    assert_eq!(d2.flex_basis, Length::Auto);
}

#[test]
fn flex_shorthand_forms() {
    let (doc, t) = style("<div>x</div>", "div { flex: none }");
    let d = t.computed(find(&doc, "div"));
    assert_eq!((d.flex_grow, d.flex_shrink, d.flex_basis), (0.0, 0.0, Length::Auto));

    let (doc2, t2) = style("<div>x</div>", "div { flex: auto }");
    let d2 = t2.computed(find(&doc2, "div"));
    assert_eq!((d2.flex_grow, d2.flex_shrink, d2.flex_basis), (1.0, 1.0, Length::Auto));

    // single number = grow; omitted basis is 0%, where starfish-rs has 0px (as in Chrome, PLAN-M2.md 3.2).
    let (doc3, t3) = style("<div>x</div>", "div { flex: 1 }");
    let d3 = t3.computed(find(&doc3, "div"));
    assert_eq!((d3.flex_grow, d3.flex_shrink, d3.flex_basis), (1.0, 1.0, Length::Percent(0.0)));

    let (doc4, t4) = style("<div>x</div>", "div { flex: 2 3 40px }");
    let d4 = t4.computed(find(&doc4, "div"));
    assert_eq!((d4.flex_grow, d4.flex_shrink, d4.flex_basis), (2.0, 3.0, Length::Px(40.0)));
}

#[test]
fn gap_shorthand_and_longhands() {
    let (doc, t) = style("<div>x</div>", "div { gap: 10px }");
    let d = t.computed(find(&doc, "div"));
    assert_eq!(d.row_gap, Length::Px(10.0));
    assert_eq!(d.column_gap, Length::Px(10.0));

    let (doc2, t2) = style("<div>x</div>", "div { gap: 5px 8px }");
    let d2 = t2.computed(find(&doc2, "div"));
    assert_eq!(d2.row_gap, Length::Px(5.0));
    assert_eq!(d2.column_gap, Length::Px(8.0));

    let (doc3, t3) = style("<div>x</div>", "div { column-gap: 12px }");
    let d3 = t3.computed(find(&doc3, "div"));
    assert_eq!(d3.row_gap, Length::Px(0.0));
    assert_eq!(d3.column_gap, Length::Px(12.0));
}

#[test]
fn flex_props_not_inherited() {
    let (doc, t) = style(
        "<div><p>x</p></div>",
        "div { display: flex; flex-grow: 3; align-items: center; gap: 10px }",
    );
    let p = t.computed(find(&doc, "p"));
    assert_eq!(p.flex_grow, 0.0);
    assert_eq!(p.align_items, AlignItems::Stretch);
    assert_eq!(p.row_gap, Length::Px(0.0));
    assert_ne!(p.display, Display::Flex);
}

#[test]
fn opacity_clamps() {
    let (doc, t) = style("<div>x</div>", "div { opacity: 0.5 }");
    assert_eq!(t.computed(find(&doc, "div")).opacity, 0.5);
    let (doc2, t2) = style("<div>x</div>", "div { opacity: 2 }");
    assert_eq!(t2.computed(find(&doc2, "div")).opacity, 1.0);
    let (doc3, t3) = style("<div>x</div>", "div { opacity: -1 }");
    assert_eq!(t3.computed(find(&doc3, "div")).opacity, 0.0);
}

// --- values ---

fn p_style(css: &str) -> ComputedStyle {
    let (doc, t) = style("<p>x</p>", &format!("p {{ {css} }}"));
    t.computed(find(&doc, "p")).clone()
}

/// Checks what `property` gives in `read` after `before`, which stays if a value is invalid. What is valid
/// is what Chrome 159 says, but for the values named as not supported.
fn check<T: PartialEq + Debug>(
    property: &str,
    before: &str,
    read: impl Fn(&ComputedStyle) -> T,
    valid: &[(&str, T)],
    invalid: &[&str],
) {
    let old = read(&p_style(&format!("{property}: {before}")));
    let after = |value: &str| read(&p_style(&format!("{property}: {before}; {property}: {value}")));
    for (value, want) in valid {
        assert_eq!(after(value), *want, "{property}: {value}");
        assert_ne!(*want, old, "{property}: {value} would not show");
    }
    for value in invalid {
        assert_eq!(after(value), old, "{property}: {value}");
    }
}

#[test]
fn keyword_values() {
    check("display", "none", |s| s.display, &[("FLEX", Display::Flex), ("inline-flex", Display::InlineFlex), ("Grid", Display::Grid), ("inline-grid", Display::InlineGrid)], &[
        "flex flex", "flex, flex", "bogus",
        // Not supported.
        "flow-root", "inline grid", "block flex", "-webkit-flex",
    ]);
    check("box-sizing", "border-box", |s| s.box_sizing, &[("content-box", BoxSizing::ContentBox)], &["padding-box"]);
    check("box-sizing", "content-box", |s| s.box_sizing, &[("BORDER-BOX", BoxSizing::BorderBox)], &[
        "border-box border-box",
    ]);
    check("position", "relative", |s| s.position, &[("static", Position::Static), ("fixed", Position::Fixed)], &[
        "bogus", "fixed fixed", "sticky", // Not supported.
    ]);
    check("float", "left", |s| s.float, &[("none", Float::None), ("RIGHT", Float::Right)], &[
        "both", "inline-end", // Not supported.
    ]);
    check(
        "clear",
        "both",
        |s| s.clear,
        &[("none", Clear::None), ("left", Clear::Left), ("right", Clear::Right)],
        &["all", "left right", "inline-end" /* Not supported. */],
    );
    use FlexDirection::*;
    check(
        "flex-direction",
        "row-reverse",
        |s| s.flex_direction,
        &[("row", Row), ("column", Column), ("column-reverse", ColumnReverse)],
        &["sideways", "row wrap"],
    );
    check("flex-wrap", "wrap", |s| s.flex_wrap, &[("nowrap", FlexWrap::Nowrap)], &["row", "wrap-reverse"]);
}

#[test]
fn flex_directions() {
    use FlexDirection::*;
    assert_eq!([Row, RowReverse, Column, ColumnReverse].map(|d| (d.is_row(), d.is_reverse())), [
        (true, false),
        (true, true),
        (false, false),
        (false, true),
    ]);
}

#[test]
fn alignment_values() {
    use JustifyContent as J;
    check(
        "justify-content",
        "center",
        |s| s.justify_content,
        &[
            ("flex-start", J::FlexStart), ("start", J::FlexStart), ("left", J::FlexStart), ("normal", J::Normal), ("stretch", J::Normal),
            ("flex-end", J::FlexEnd), ("end", J::FlexEnd), ("right", J::FlexEnd),
            ("space-between", J::SpaceBetween), ("space-around", J::SpaceAround), ("space-evenly", J::SpaceEvenly),
        ],
        &["center safe", "baseline", "auto", "self-start", "end end", "safe left" /* Not supported. */],
    );
    assert_eq!(p_style("justify-content: center").justify_content, J::Center);
    let bad = [
        "left", "right", "space-between", "end end", "bogus", "first", "first end", "baseline first", "first first baseline",
        // Not supported.
        "last baseline", "safe end",
    ];
    use AlignItems as I;
    let items = [
        ("normal", I::Stretch), ("stretch", I::Stretch), ("flex-start", I::FlexStart), ("start", I::FlexStart),
        ("flex-end", I::FlexEnd), ("end", I::FlexEnd), ("self-start", I::FlexStart), ("self-end", I::FlexEnd), ("baseline", I::Baseline), ("first baseline", I::Baseline),
    ];
    check("align-items", "center", |s| s.align_items, &items, &bad);
    check("align-items", "center", |s| s.align_items, &[], &["auto"]);
    use AlignSelf as S;
    let selves = [
        ("auto", S::Auto), ("normal", S::Stretch), ("stretch", S::Stretch), ("flex-start", S::FlexStart),
        ("start", S::FlexStart), ("flex-end", S::FlexEnd), ("end", S::FlexEnd), ("self-end", S::FlexEnd), ("baseline", S::Baseline),
    ];
    check("align-self", "center", |s| s.align_self, &selves, &bad);
    assert_eq!(p_style("align-self: center").align_self, S::Center);
    // What only a grid has: the tests `grid_align_content_values`, `grid_justify_items_values`,
    // `grid_justify_self_and_align_self` and `grid_align_items_end_on_grid` of starfish-rs.
    check("align-content", "center", |s| s.align_content, &[
        ("normal", J::Normal), ("stretch", J::Normal), ("start", J::FlexStart), ("baseline", J::FlexStart), ("end", J::FlexEnd),
        ("flex-end", J::FlexEnd), ("space-between", J::SpaceBetween), ("space-around", J::SpaceAround), ("space-evenly", J::SpaceEvenly),
    ], &["left", "right", "self-start", "auto", "start start", ""]);
    check("justify-items", "center", |s| s.justify_items, &[
        ("normal", I::Stretch), ("stretch", I::Stretch), ("start", I::FlexStart), ("left", I::FlexStart), ("self-end", I::FlexEnd),
        ("right", I::FlexEnd), ("baseline", I::Baseline),
    ], &["auto", "space-between", "start start", "", "legacy" /* Not supported. */]);
    check("justify-self", "center", |s| s.justify_self, &[
        ("auto", S::Auto), ("normal", S::Stretch), ("stretch", S::Stretch), ("left", S::FlexStart), ("end", S::FlexEnd), ("right", S::FlexEnd),
    ], &["none", "space-between", "start start", ""]);
    // What is down comes first, and one value is for both.
    check("place-content", "center", |s| (s.align_content, s.justify_content), &[
        ("end", (J::FlexEnd, J::FlexEnd)), ("start right", (J::FlexStart, J::FlexEnd)), ("stretch space-around", (J::Normal, J::SpaceAround)),
        ("baseline", (J::FlexStart, J::FlexStart)), ("baseline end", (J::FlexStart, J::FlexEnd)), ("first baseline", (J::FlexStart, J::FlexStart)),
        ("first baseline end", (J::FlexStart, J::FlexEnd)),
    ], &["left", "left center", "center baseline", "center first baseline", "auto", "start end center", ""]);
    check("place-items", "center", |s| (s.align_items, s.justify_items), &[
        ("end", (I::FlexEnd, I::FlexEnd)), ("start right", (I::FlexStart, I::FlexEnd)), ("baseline stretch", (I::Baseline, I::Stretch)),
        ("first baseline end", (I::Baseline, I::FlexEnd)), ("end first baseline", (I::FlexEnd, I::Baseline)), ("first baseline", (I::Baseline, I::Baseline)),
    ], &["left", "left center", "auto", "center auto", "space-between", "start end center", ""]);
    check("place-self", "center", |s| (s.align_self, s.justify_self), &[
        ("auto", (S::Auto, S::Auto)), ("start left", (S::FlexStart, S::FlexStart)), ("auto end", (S::Auto, S::FlexEnd)),
    ], &["left", "left center", "none", "start end center", ""]);
}

/// `grid_align_props_not_inherited` of starfish-rs, and that `inherit` takes them, the shorthands both of theirs.
#[test]
fn alignment_on_demand() {
    let read = |s: &ComputedStyle| format!("{:?}", (s.align_content, s.justify_content, s.align_items, s.justify_items, s.align_self, s.justify_self));
    let around = "div { place-content: end center; place-items: center end; place-self: start end }";
    let p = |css: &str| {
        let (doc, t) = style("<div><p>x</p></div>", &format!("{around} p {{ {css} }}"));
        read(t.computed(find(&doc, "p")))
    };
    assert_eq!(p(""), read(&ComputedStyle::initial()));
    let all = "place-content: end center; place-items: center end; place-self: start end";
    assert_eq!(p("place-content: inherit; place-items: inherit; place-self: inherit"), p(all));
    for (name, value) in [("align-content", "end"), ("justify-items", "end"), ("justify-self", "end")] {
        assert_eq!(p(&format!("{name}: inherit")), p(&format!("{name}: {value}")));
        assert_ne!(p(&format!("{name}: inherit")), p(""));
    }
}

#[test]
fn box_limits() {
    let px = Length::Px;
    let sizes = [("10px", px(10.0)), ("50%", Length::Percent(50.0)), ("0", px(0.0)), ("2em", px(32.0))];
    let bad = ["5", "-1px", "-1%", "10px 10px", "bogus", "min-content" /* Not supported. */];
    for (property, read) in [
        ("min-width", (|s| s.min_width) as fn(&ComputedStyle) -> Length),
        ("min-height", |s| s.min_height),
        ("max-width", |s| s.max_width),
        ("max-height", |s| s.max_height),
    ] {
        let (initial, other) = if property.starts_with("min") { ("auto", "none") } else { ("none", "auto") };
        assert_eq!(read(&p_style("")), Length::Auto, "{property}");
        check(property, "7px", read, &sizes, &bad);
        check(property, "7px", read, &[(initial, Length::Auto)], &[other]);
    }
}

#[test]
fn offsets() {
    for (property, read) in [
        ("top", (|s| s.top) as fn(&ComputedStyle) -> Length),
        ("right", |s| s.right),
        ("bottom", |s| s.bottom),
        ("left", |s| s.left),
    ] {
        let valid = [("auto", Length::Auto), ("-10px", Length::Px(-10.0)), ("-5%", Length::Percent(-5.0))];
        check(property, "7px", read, &valid, &["1", "none", "10px 1px"]);
    }
}

#[test]
fn flex_values() {
    let (auto, px, percent) = (Length::Auto, Length::Px, Length::Percent);
    check(
        "flex",
        "7 7 7px",
        |s| (s.flex_grow, s.flex_shrink, s.flex_basis),
        &[
            ("NONE", (0.0, 0.0, auto)),
            ("auto", (1.0, 1.0, auto)),
            ("initial", (0.0, 1.0, auto)),
            ("1", (1.0, 1.0, percent(0.0))),
            ("0", (0.0, 1.0, percent(0.0))),
            ("1 1", (1.0, 1.0, percent(0.0))),
            ("2 3", (2.0, 3.0, percent(0.0))),
            ("1 0px", (1.0, 1.0, px(0.0))),
            ("2 3 40px", (2.0, 3.0, px(40.0))),
            ("40px 2 3", (2.0, 3.0, px(40.0))),
            ("40px", (1.0, 1.0, px(40.0))),
            ("2 40%", (2.0, 1.0, percent(40.0))),
            ("auto 2", (2.0, 1.0, auto)),
            ("0 auto", (0.0, 1.0, auto)),
            ("1 1 0", (1.0, 1.0, px(0.0))),
            ("0 0 0", (0.0, 0.0, px(0.0))),
            ("0px 1 0", (1.0, 0.0, px(0.0))),
            ("1 0 0px", (1.0, 0.0, px(0.0))),
        ],
        &[
            "2 40px 3", "1 2 3", "1 1 0 0", "1 1 5", "1 1 1px 0", "1 0 0 0px", "0 10px 0 0", "1 auto auto",
            "auto auto", "10px 10px", "-1", "1 -1", "-1px", "1 1 -1px", "none 1", "1 none", "bogus", "1, 1",
            "1, 0", "content", // Not supported.
        ],
    );
    check("flex-grow", "7", |s| s.flex_grow, &[("0", 0.0), ("0.5", 0.5)], &["-1", "1px", "1%", "1 1", "auto"]);
    check("flex-shrink", "7", |s| s.flex_shrink, &[("0", 0.0), ("0.5", 0.5)], &["-1", "1px", "1%", "1 1"]);
    let bases = [("auto", auto), ("0", px(0.0)), ("50%", percent(50.0))];
    check("flex-basis", "7px", |s| s.flex_basis, &bases, &["5", "-1px", "-1%", "none", "content" /* Not supported. */]);
}

#[test]
fn gap_values() {
    let (zero, percent) = (Length::Px(0.0), Length::Percent(5.0));
    check(
        "gap",
        "7px",
        |s| (s.row_gap, s.column_gap),
        &[
            ("0", (zero, zero)),
            ("normal", (zero, zero)),
            ("5% normal", (percent, zero)),
            ("normal 5%", (zero, percent)),
        ],
        &["5px 8px 1px", "5px 8px 1px 1px", "auto", "5px auto", "-1px", "5px -1px", "5", "5px, 8px"],
    );
    for property in ["row-gap", "column-gap"] {
        let read = |s: &ComputedStyle| if property == "row-gap" { s.row_gap } else { s.column_gap };
        check(property, "7px", read, &[("normal", zero), ("5%", percent)], &["auto", "-1px", "5", "10px 1px"]);
    }
}

#[test]
fn opacity_values() {
    let valid = [
        ("50%", 0.5), (".75", 0.75), ("150%", 1.0), ("-5%", 0.0), ("1e999", 1.0), ("-1e999", 0.0), ("1e999%", 1.0),
    ];
    check("opacity", ".25", |s| s.opacity, &valid, &["1px", "0.5 0.5", "auto"]);
}

#[test]
fn text_decoration_values() {
    let set = |lines: &[TextDecorationLine]| {
        let mut all = TextDecorationLine::default();
        lines.iter().for_each(|l| all.insert(*l));
        all
    };
    let (under, over, through) =
        (TextDecorationLine::UNDERLINE, TextDecorationLine::OVERLINE, TextDecorationLine::LINE_THROUGH);
    let none = TextDecorationLine::NONE;
    let lines = [
        ("none", none),
        ("UNDERLINE", under),
        ("line-through underline", set(&[under, through])),
        ("underline overline line-through", set(&[under, over, through])),
    ];
    let bad = [
        "underline underline", "none underline", "underline none", "underline, underline", "underline bogus",
        "blink", // Not supported.
    ];
    for property in ["text-decoration-line", "text-decoration"] {
        check(property, "overline", |s| s.text_decoration_line, &lines, &bad);
    }
    check("text-decoration-line", "overline", |s| s.text_decoration_line, &[], &["solid", "underline red", "red"]);
    check(
        "text-decoration",
        "overline",
        |s| s.text_decoration_line,
        &[
            ("red", none), ("dotted", none), ("none red", none), ("solid underline", under),
            ("wavy red 2px underline line-through", set(&[under, through])), ("underline currentcolor", under),
            ("underline papayawhip", under), ("underline hsl(1 2% 3%)", under), ("underline auto", under),
            ("underline from-font", under), ("underline 10%", under), ("underline -2px", under),
            ("underline 0", under), ("underline calc(1px)", under),
            // Without a value it is `unset`.
            ("underline var(--x)", none), ("underline var(--x, red)", under),
        ],
        &[
            "underline red overline", "underline solid dotted", "underline red blue", "underline 2px 3px",
            "underline auto 2px", "underline 5", "underline inset", "underline hidden", "underline thin",
            "underline foo(1)",
        ],
    );
}

#[test]
fn list_style_values() {
    use ListStyleType as T;
    let types = [("disc", T::Disc), ("SQUARE", T::Square), ("decimal", T::Decimal), ("none", T::None)];
    for property in ["list-style-type", "list-style"] {
        check(property, "circle", |s| s.list_style_type, &types, &[
            "disc disc", "disc, circle", "1",
            // Not supported.
            "lower-alpha", "bogus", "'x'",
        ]);
    }
    check("list-style-type", "circle", |s| s.list_style_type, &[], &["outside", "none none", "none square"]);
    check(
        "list-style",
        "circle",
        |s| s.list_style_type,
        &[
            ("outside", T::Disc), ("inside", T::Disc), ("url(x.png)", T::Disc), ("inside square", T::Square),
            ("none inside", T::None), ("inside none", T::None), ("none none", T::None), ("none url(x.png)", T::None),
            ("none square", T::Square), ("square none", T::Square), ("square url('x.png') inside", T::Square),
        ],
        &[
            "none none none", "none none square", "none disc none", "square decimal", "none none url(x.png)",
            "url(x.png) none none", "none square url(x.png)", "url(x) url(y)", "inside outside inside", "foo(1)",
            "inside outside", // Chrome takes `outside` as the name of a type.
            "linear-gradient(red, blue)", // Not supported.
        ],
    );
}

#[test]
fn ua_list_style_of_menu() {
    let of_menu = |html: &str| {
        let (doc, t) = style(html, "");
        t.computed(find(&doc, "menu")).list_style_type
    };
    assert_eq!(of_menu("<menu><li>a</menu>"), ListStyleType::Disc);
    assert_eq!(of_menu("<ol><li><menu><li>a</menu></ol>"), ListStyleType::Circle);
}

#[test]
fn absolute_units() {
    for (value, want) in [
        ("1in", 96.0), ("2.54cm", 96.0), ("25.4mm", 96.0), ("101.6Q", 96.0), ("72pt", 96.0), ("6PC", 96.0),
        ("127mm", 480.0), ("3pt", 4.0), ("0pt", 0.0),
    ] {
        assert_eq!(p_style(&format!("width: {value}")).width, Length::Px(want), "{value}");
    }
    let s = p_style("font-size: 12pt; line-height: 18pt; border: 1pt solid; border-left-width: 2mm; margin: -3pt");
    assert_eq!((s.font_size, s.line_height), (16.0, LineHeight::Px(24.0)));
    assert_eq!((s.border_top_width, s.border_left_width, s.margin_top), (1.0, 7.0, Length::Px(-4.0)));
    check("width", "7px", |s| s.width, &[], &["-1pt", "1dpi", "1deg", "1vq"]);
}

/// `inf` is a word in CSS, not a number.
#[test]
fn infinite_and_huge_numbers() {
    for size in ["0", "16px", "1e999px"] {
        for v in ["inf", "infinity", "nan", "1e999px", "-1e999px", "1e999em", "1e999in", "0rem", "1e999%", "1e999"] {
            let s = p_style(&format!(
                "font-size: {size}; min-width: {v}; max-width: {v}; min-height: {v}; max-height: {v}; \
                 top: {v}; right: {v}; bottom: {v}; left: {v}; flex-grow: {v}; flex-shrink: {v}; \
                 flex-basis: {v}; flex: {v} {v} {v}; flex: {v}; gap: {v}; opacity: {v}; text-decoration: underline"
            ));
            let lengths = [
                s.min_width, s.max_width, s.min_height, s.max_height, s.top, s.right, s.bottom, s.left,
                s.flex_basis, s.row_gap, s.column_gap,
            ];
            let mut numbers = vec![s.flex_grow, s.flex_shrink, s.opacity];
            numbers.extend(s.decorations.iter().flat_map(|d| d.iter()).map(|d| d.font_size));
            for l in lengths {
                if let Length::Px(v) | Length::Percent(v) = l {
                    numbers.push(v);
                }
            }
            assert!(numbers.iter().all(|n| n.is_finite()), "{size} {v}: {numbers:?}");
            if v.starts_with(['i', 'n']) {
                assert_eq!((s.min_width, s.top, s.flex_grow, s.opacity), (Length::Auto, Length::Auto, 0.0, 1.0));
            }
        }
    }
}

// --- decorations in effect ---

fn decorations(html: &str, css: &str) -> Vec<Decoration> {
    let (doc, t) = style(html, css);
    t.computed(find(&doc, "i")).decorations.iter().flat_map(|d| d.iter()).copied().collect()
}

#[test]
fn decorations_propagate_with_the_color_and_size_of_their_box() {
    let css = "p { text-decoration: underline; color: #010203; font-size: 20px } \
               b { color: #040506; font-size: 10px } \
               i { text-decoration: line-through; color: #070809 }";
    let rgb = |r: u8, g: u8, b: u8| Rgba { r, g, b, a: 255 };
    let line = Decoration { line: TextDecorationLine::UNDERLINE, color: rgb(1, 2, 3), font_size: 20.0 };
    let own = Decoration { line: TextDecorationLine::LINE_THROUGH, color: rgb(7, 8, 9), font_size: 10.0 };
    assert_eq!(decorations("<p><b><i>x", css), [line, own]);
    // `none` takes no line away.
    assert_eq!(decorations("<p><b><i>x", &format!("{css} i {{ text-decoration: none }}")), [line]);
    assert_eq!(decorations("<p><i>x", "p { color: red }"), []);
}

#[test]
fn decorations_stop_at_floats_positioned_boxes_and_atomic_inlines() {
    let base = "p { text-decoration: underline } b { text-decoration: overline }";
    for (css, goes_on) in [
        ("float: left", false),
        ("float: right", false),
        ("position: absolute", false),
        ("position: fixed", false),
        ("display: inline-block", false),
        ("display: inline-flex", false),
        ("display: inline-grid", false),
        ("position: relative", true),
        ("display: block", true),
        ("display: flex", true),
    ] {
        let all = decorations("<p><b><i>x", &format!("{base} b {{ {css} }}"));
        let lines: Vec<TextDecorationLine> = all.iter().map(|d| d.line).collect();
        let want = [TextDecorationLine::UNDERLINE, TextDecorationLine::OVERLINE];
        assert_eq!(lines, want[usize::from(!goes_on)..], "{css}");
    }
}

/// A flex item is a block, whatever its `display`.
#[test]
fn decorations_go_into_flex_items() {
    for parent in ["flex", "inline-flex", "grid", "inline-grid"] {
        for (css, goes_on) in [
            ("display: inline-block", true),
            ("display: inline-flex", true),
            ("display: inline-grid", true),
            ("display: inline", true),
            ("float: left", false),
            ("position: absolute", false),
            ("position: fixed; display: inline-block", false),
        ] {
            let css = format!("p {{ display: {parent}; text-decoration: underline }} i {{ {css} }}");
            assert_eq!(decorations("<p><i>x", &css).len(), usize::from(goes_on), "{css}");
        }
        // It is no item itself, but in one.
        let css = format!("p {{ display: {parent}; text-decoration: underline }} i {{ display: inline-block }}");
        assert_eq!(decorations("<p><b><i>x", &css), []);
    }
}

/// Each of these has a list of its own, as long as all the boxes around it without a limit.
#[test]
fn deep_decorations_are_limited() {
    let html = format!("{}{}", "<b>".repeat(500), "<i>x</i><u>x</u>".repeat(2000));
    let (doc, t) = style(&html, "b, i, u { text-decoration: underline }");
    let count = |n: NodeId| t.get(n).and_then(|s| s.decorations.as_ref()).map_or(0, |d| d.len());
    assert_eq!((0..doc.len()).map(NodeId::from_index).map(count).max(), Some(32));
}

/// One for each element, so a new field has to be worth its bytes. All that is only of SVG is one pointer.
#[test]
fn a_style_is_small() {
    assert!(size_of::<ComputedStyle>() <= 520, "{}", size_of::<ComputedStyle>());
}

// --- grid (docs/PLAN-M6.md, 1.2). What is valid is what Chrome 159 says, but for what is named as not supported ---

fn px(v: f32) -> Breadth {
    Breadth::Length(Length::Px(v))
}

fn both(b: Breadth) -> TrackSize {
    TrackSize { min: b, max: b }
}

fn fr(v: f32) -> TrackSize {
    TrackSize { min: Breadth::Auto, max: Breadth::Fr(v) }
}

fn grid(s: &ComputedStyle) -> GridStyle {
    s.grid.as_deref().cloned().unwrap_or_default()
}

/// `track_lists`, `grid_template_columns_*` and `grid_template_rows_none` of starfish-rs.
#[test]
fn track_lists() {
    use Breadth::{Auto, Fr, MaxContent, MinContent};
    let percent = |v: f32| Breadth::Length(Length::Percent(v));
    let minmax = |min: Breadth, max: Breadth| TrackSize { min, max };
    for property in ["grid-template-columns", "grid-template-rows"] {
        let read = |s: &ComputedStyle| {
            let list = if property == "grid-template-rows" { grid(s).rows } else { grid(s).columns };
            list.map_or(vec![], |list| list.tracks.clone())
        };
        check(property, "7px", read, &[
            ("none", vec![]),
            ("100px 50% 0", vec![(1, vec![both(px(100.0)), both(percent(50.0)), both(px(0.0))])]),
            ("1fr 2.5FR 0fr", vec![(1, vec![fr(1.0), fr(2.5), fr(0.0)])]),
            ("auto Min-Content max-content", vec![(1, vec![both(Auto), both(MinContent), both(MaxContent)])]),
            ("minmax(100px, 1fr)", vec![(1, vec![minmax(px(100.0), Fr(1.0))])]),
            ("minmax(auto,50%) minmax(min-content,max-content)", vec![(1, vec![minmax(Auto, percent(50.0)), minmax(MinContent, MaxContent)])]),
            ("repeat(3, 1fr)", vec![(3, vec![fr(1.0)])]),
            ("10px REPEAT(2, 20px minmax(0, 1fr)) auto 5px", vec![
                (1, vec![both(px(10.0))]),
                (2, vec![both(px(20.0)), minmax(px(0.0), Fr(1.0))]),
                (1, vec![both(Auto), both(px(5.0))]),
            ]),
            ("fit-content(9px) Fit-Content(10%)", vec![(1, vec![minmax(Auto, Breadth::FitContent(Length::Px(9.0))), minmax(Auto, Breadth::FitContent(Length::Percent(10.0)))])]),
            // `grid_template_auto_fill_parsed` and `grid_template_auto_fit_parsed`.
            ("repeat(auto-fill, 100px)", vec![(0, vec![both(px(100.0))])]),
            ("minmax(1px, 1fr) repeat(AUTO-FIT, minmax(auto, 10%) 2px) repeat(2, minmax(1px, auto))", vec![
                (1, vec![minmax(px(1.0), Fr(1.0))]), (0, vec![minmax(Auto, percent(10.0)), both(px(2.0))]), (2, vec![minmax(px(1.0), Auto)]),
            ]),
            // No more than the lines there can be.
            ("repeat(99999999999, 1px)", vec![(MAX_LINE, vec![both(px(1.0))])]),
        ], &[
            "", "1px,2px", "-1px", "-1fr", "1", "none none", "none 1px", "bogus", "1px / 2px",
            "minmax(1fr, 2px)", "minmax(1px)", "minmax(1px, 2px, 3px)", "minmax(1px 2px)", "minmax(-1px, 2px)", "minmax(none, 1px)",
            "repeat(0, 1px)", "repeat(-1, 1px)", "repeat(1.5, 1px)", "repeat(2)", "repeat(2,)", "repeat(2 1px)", "repeat(2, none)",
            "repeat(2, repeat(2, 1px))", "repeat(auto, 1px)",
            "fit-content()", "fit-content(auto)", "fit-content(1fr)", "fit-content(-1px)", "fit-content(1px 2px)", "fit-content", "minmax(1px,fit-content(2px))",
            // Beside an `auto-fill` a track has to say how large it is, and there is only one.
            "repeat(auto-fill, auto)", "repeat(auto-fill, 1fr)", "repeat(auto-fill, 1px min-content)", "repeat(auto-fill, minmax(auto, 1fr))", "repeat(auto-fill, 1px) auto",
            "1fr repeat(auto-fit, 1px)", "repeat(auto-fill, 1px) repeat(2, 1fr)", "repeat(auto-fill, 1px) repeat(auto-fit, 1px)", "repeat(auto-fill, fit-content(1px))", "repeat(auto-fill, 1px) fit-content(1px)",
            "repeat(auto-fill)", "repeat(auto-fill,)", "repeat(auto-fill, [a])", "repeat(auto-fill 1px)", "repeat(2 auto-fill, 1px)", "repeat(auto-fill, repeat(2, 1px))",
            "subgrid", // Not supported.
        ]);
        // Not in Chrome: a list that is too long.
        check(property, "7px", read, &[], &[&"1px ".repeat(4097), "repeat(10000, [a b c d e f g h i j k] 1px)"]);
    }
    for property in ["grid-auto-columns", "grid-auto-rows"] {
        let read = |s: &ComputedStyle| {
            let sizes = if property == "grid-auto-rows" { grid(s).auto_rows } else { grid(s).auto_columns };
            sizes.map_or(vec![], |sizes| sizes.to_vec())
        };
        check(property, "7px", read, &[
            ("auto", vec![both(Auto)]),
            ("1fr minmax(10%, auto) 3px", vec![fr(1.0), minmax(percent(10.0), Auto), both(px(3.0))]),
        ], &["none", "", "repeat(2, 1px)", "1px, 2px", "-3px", "[a] 1px"]);
    }
}

/// The names of lines, `track_lists` of starfish-rs among them.
#[test]
fn names_in_track_lists() {
    for property in ["grid-template-columns", "grid-template-rows"] {
        let read = |s: &ComputedStyle| {
            let list = if property == "grid-template-rows" { grid(s).rows } else { grid(s).columns };
            let list = list.unwrap_or_default();
            let count: usize = list.tracks.iter().map(|(times, sizes)| *times as usize * sizes.len()).sum();
            let names: Vec<_> = list.lines.iter().map(|(name, lines)| format!("{name}{lines:?}")).collect();
            let repeat = list.repeat.iter().map(|r| format!(" {} {} {:?}", r.fits, r.line, r.joints)).collect::<String>();
            format!("{count} {}{repeat}", names.join(" "))
        };
        check(property, "[q] 7px 7px 7px 7px", read, &[
            ("[] 1px", "1 ".to_string()),
            ("[a b] 1px [c]", "1 a[0] b[0] c[1]".to_string()),
            ("[a] 20px [b c] repeat(2, [x] 1fr 2em [y]) [z]", "5 a[0] b[1] c[1] x[1, 3] y[3, 5] z[5]".to_string()),
            // One line, however often it has the name.
            ("[a a] 1px repeat(2,[a] 1px [a]) [a]", "3 a[0, 1, 2, 3]".to_string()),
            ("[b] 1px [a] repeat(3, [a b] 1px [b a]) repeat(1, [b] 1px)", "5 a[1, 2, 3, 4] b[0, 1, 2, 3, 4]".to_string()),
            // Those of an `auto-fill` as if it were there once.
            ("[a] 1px repeat(auto-fit, [b c] 1px [m] 1px [d]) [e] 1px", "2 a[0] b[1] c[1] d[3] e[3] m[2] true 1 {\"b\", \"c\", \"d\"}".to_string()),
            ("repeat(auto-fill, [a] 1px)", "0 a[0] false 0 {\"a\"}".to_string()),
            // The case counts, and none of these is a color or a keyword.
            ("[red Red none min-content] 1px", "1 Red[0] min-content[0] none[0] red[0]".to_string()),
            ("[\\31 a --x gr\u{fc}n] 1px", "1 --x[0] 1a[0] gr\u{fc}n[0]".to_string()),
        ], &[
            "[a]", "[a] [b] 1px", "1px [a] [b]", "repeat(2, [a])", "repeat(2, [a] [b] 1px)", "[a, b] 1px", "[1a] 1px", "[\"a\"] 1px",
            "[auto] 1px", "[SPAN] 1px", "[default] 1px", "[Initial] 1px", "[revert-layer] 1px", "[a 1px", "a] 1px", "[a] none",
            "[[a]] 1px", "[-] 1px", "[a(b)] 1px", "[#fff] 1px", "[a/b] 1px",
        ]);
    }
}

/// `grid_template_areas_basic` and `grid_template_areas_dot_and_none` of starfish-rs.
#[test]
fn grid_template_areas() {
    let read = |s: &ComputedStyle| {
        let areas = grid(s).areas.map(|a| (*a).clone()).unwrap_or_default();
        let names = areas.lines.iter().map(|(name, [c, r])| format!(" {name}:{}-{},{}-{}", c[0], c[1], r[0], r[1]));
        format!("{}x{}", areas.size[0], areas.size[1]) + &names.collect::<String>()
    };
    check("grid-template-areas", "\"q\"", read, &[
        ("none", "0x0".to_string()),
        ("\"a a\" \"b c\"", "2x2 a:0-2,0-1 b:0-1,1-2 c:1-2,1-2".to_string()),
        ("\"h h\" \". ..\" \"f f\"", "2x3 f:0-2,2-3 h:0-2,0-1".to_string()),
        ("\". b b\" \"a b b\"", "3x2 a:0-1,1-2 b:1-3,0-2".to_string()),
        ("\"a..b\"", "3x1 a:0-1,0-1 b:2-3,0-1".to_string()),
        ("\"\ta  A \"", "2x1 A:1-2,0-1 a:0-1,0-1".to_string()),
        ("\"1a - auto gr\u{fc}n x\u{a0}y\"", "5x1 -:1-2,0-1 1a:0-1,0-1 auto:2-3,0-1 gr\u{fc}n:3-4,0-1 x\u{a0}y:4-5,0-1".to_string()),
    ], &[
        "", "\"a b\" \"b a\"", "\"a . a\"", "\"a a\" \"a .\"", "\"a .\" \". a\"", "\". a\" \"a .\"", "\"a\" \"b\" \"a\"", "\"a\" \"a b\"", "\"a b\" \"a\"",
        "\"\"", "\" \"", "\"a\" \"\"", "\"a,b\"", "\"a/b\"", "a", "\"a\", \"b\"", "none \"a\"", "\"a\" none", "\"a\" 1px",
        // Not in Chrome: a value that is too long.
        &format!("\"{}\"", "a ".repeat(8192)),
    ]);
}

/// `grid_template_shorthand` and `shorthands` of starfish-rs: each is what Chrome makes of it, as rows, columns, areas
/// and `grid-auto-rows`, where "-" is none for `grid` alone. All are empty for what is not valid.
#[test]
fn grid_template_and_grid() {
    let all = "grid-auto-rows: 1em; grid-auto-columns: 2em; grid-template-rows: 3em; grid-template-columns: 4em; grid-template-areas: \"q\"; ";
    let read = |css: String| grid(&p_style(&css));
    let same: [(&str, [&str; 4]); 21] = [
        ("none", ["none", "none", "none", ""]),
        ("none/10px", ["none", "10px", "none", ""]),
        ("10px/none", ["10px", "none", "none", ""]),
        ("[a] 10px / 20px [b]", ["[a] 10px", "20px [b]", "none", ""]),
        ("repeat(2,1px)/repeat(2,1fr)", ["repeat(2,1px)", "repeat(2,1fr)", "none", ""]),
        ("\"a\"", ["auto", "none", "\"a\"", ""]),
        ("\"a a\" 40px \"b c\" / 1fr 1fr", ["40px auto", "1fr 1fr", "\"a a\" \"b c\"", ""]),
        ("\"a\" minmax(1px,1fr) / auto [q]", ["minmax(1px,1fr)", "auto [q]", "\"a\"", ""]),
        ("[x] \"a\" 1px [y] [z] \"b\" [w] / [v] 3px", ["[x] 1px [y z] auto [w]", "[v] 3px", "\"a\" \"b\"", ""]),
        ("\"a\" [y] [z] \"b\" [] 2px", ["", "", "", ""]),
        ("\"a\" [y] \"b\" 2px", ["auto [y] 2px", "none", "\"a\" \"b\"", ""]),
        // Only of `grid`.
        ("auto-flow/10px", ["none", "10px", "none", "-"]),
        ("auto-flow 5px 6px/[a] 1px [b]", ["none", "[a] 1px [b]", "none", "5px 6px"]),
        ("Auto-Flow Dense/1px", ["none", "1px", "none", "-"]),
        ("dense auto-flow 5px/none", ["none", "none", "none", "5px"]),
        ("auto-flow auto/repeat(2,1px)", ["none", "repeat(2,1px)", "none", "auto"]),
        ("auto-flow/1px/2px", ["", "", "", ""]),
        ("10px 20px / 30px", ["10px 20px", "30px", "none", ""]),
        ("\"a\" / 1px", ["auto", "1px", "\"a\"", ""]),
        ("none/none", ["none", "none", "none", ""]),
        ("\"a\" 1fr / 1fr", ["1fr", "1fr", "\"a\"", ""]),
    ];
    for (value, [rows, columns, areas, auto_rows]) in same {
        let template = format!("grid-template-rows: {rows}; grid-template-columns: {columns}; grid-template-areas: {areas}");
        let got = read(format!("{all} grid: {value}"));
        if rows.is_empty() {
            assert_eq!(got, read(all.to_string()), "grid: {value}");
            continue;
        }
        let auto = if auto_rows.is_empty() || auto_rows == "-" { String::new() } else { format!("; grid-auto-rows: {auto_rows}") };
        let want = read(format!("{template}{auto}"));
        assert_eq!(got, want, "grid: {value}");
        if auto_rows.is_empty() {
            // This leaves the automatic tracks.
            assert_eq!(read(format!("{all} grid-template: {value}")), read(format!("{all} {template}")), "grid-template: {value}");
        }
    }
    let not_valid = [
        "", "10px", "none none", "10px/20px/30px", "/10px", "10px/", "none \"a\"", "1px \"a\"", "[x] [y] \"a\"", "\"a\" [x] [y]", "\"a\" [x] 1px",
        "\"a\" [x] [y] [z] \"b\"", "\"a\" 1px 2px", "\"a\" 1px b ]", "\"a\" / none", "\"a\"/", "\"a\" / repeat(2,1px)", "\"a\" repeat(2,1px)", "\"a b\" \"c\"", "\"a b\" \"b a\"",
        "\"a\" none", "\"a\" / 1px / 2px", "\"\"", "1px / \"a\"", "auto-flow", "auto-flow/", "/auto-flow", "auto-flow 5px dense/10px", "5px auto-flow/10px",
        "dense/10px", "auto-flow none/10px", "auto-flow/auto-flow", "auto-flow auto-flow/10px", "auto-flow [a] 1px/2px", "auto-flow repeat(2,1px)/2px",
        "auto-flow/\"a\"", "\"a\"/auto-flow", "auto-flow row/10px", "10px/auto-flow/1px", "10px/auto-flow none", "10px/auto-flow [a] 1px", "10px/auto-flow dense dense",
        "[a] 1px [b", "\"a\"/repeat(auto-fill,1px)",
    ];
    for value in not_valid {
        for name in ["grid", "grid-template"] {
            assert_eq!(read(format!("{all} {name}: {value}")), read(all.to_string()), "{name}: {value}");
        }
    }
    assert_eq!(read(format!("{all} grid-template: auto-flow/10px")), read(all.to_string()));
    assert_eq!(read(format!("{all} grid-template: 10px/auto-flow")), read(all.to_string()));
    // With `auto-flow` after the slash it goes by column, which each other value takes back.
    for (value, rows, auto) in [
        ("10px/auto-flow", "10px", "auto"), ("[a] 1px/Auto-Flow dense 5px 6px", "[a] 1px", "5px 6px"), ("none/dense auto-flow 5px", "none", "5px"),
        ("repeat(auto-fill,1px)/auto-flow", "repeat(auto-fill,1px)", "auto"),
    ] {
        let auto = if auto == "auto" { String::new() } else { format!("grid-auto-columns: {auto}") };
        assert_eq!(read(format!("{all} grid: {value}")), read(format!("grid-template-rows: {rows}; grid-auto-flow: column; {auto}")), "grid: {value}");
        assert_eq!(read(format!("grid: {value}; grid: 1px/2px")), read("grid: 1px/2px".to_string()));
    }
    let is_down = |s: &ComputedStyle| grid(s).by_column;
    check("grid-auto-flow", "column", is_down, &[("row", false), ("dense", false), ("dense row", false), ("Row Dense", false)], &[
        "auto", "none", "row row", "row column", "dense dense", "row dense dense", "",
    ]);
    check("grid-auto-flow", "row", is_down, &[("column", true), ("column dense", true), ("dense COLUMN", true)], &[]);
}

/// What a rule sets is one for all its elements, but not what has another size in each.
#[test]
fn grids_are_shared() {
    let css = "html { font-size: 20px } * { grid: [a] 1rem / 1em } u { font-size: 10px; grid-area: x }";
    let (doc, t) = style("<p></p><u></u><u style='color: red'></u><b style='--n: 3px'></b><i style='--n: 4px'></i>", &format!("{css} b, i {{ grid: var(--n) / 1px }}"));
    let of = |tag: &str| grid(t.computed(find(&doc, tag)));
    let size = |list: Option<Rc<TrackList>>| list.unwrap().tracks[0].1[0];
    assert_eq!((size(of("html").rows), size(of("p").rows)), (both(px(16.0)), both(px(20.0))));
    assert_eq!((size(of("p").columns), size(of("u").columns)), (both(px(20.0)), both(px(10.0))));
    assert_eq!((size(of("b").rows), size(of("i").rows)), (both(px(3.0)), both(px(4.0))));
    let nodes: Vec<_> = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("u")).collect();
    let [a, b] = [nodes[0], nodes[1]].map(|n| grid(t.computed(n)));
    assert!(Rc::ptr_eq(&a.rows.unwrap(), &b.rows.unwrap()));
    // The same text in `style=` is read once, too, for each property.
    let css = "grid-template-rows: [a] 1px; grid-template-columns: [a] 1px";
    let (doc, t) = style(&format!("<p style='{css}'></p><b style='{css}; color: red'></b>"), "");
    let [a, b] = ["p", "b"].map(|tag| grid(t.computed(find(&doc, tag))));
    assert!(Rc::ptr_eq(a.rows.as_ref().unwrap(), &b.rows.unwrap()) && !Rc::ptr_eq(&a.rows.unwrap(), &a.columns.unwrap()));
}

/// A `var()` can make a value empty, which is not valid.
#[test]
fn grids_are_not_empty() {
    for property in ["grid-auto-rows", "grid-auto-columns", "grid-template-areas", "grid-template-rows", "grid", "grid-area"] {
        assert_eq!(grid(&p_style(&format!("--e: ; {property}: var(--e)"))), GridStyle::default(), "{property}");
    }
}

/// What is read again for each element is only so much for a page.
#[test]
fn a_page_has_a_limit_for_its_grids() {
    let list = "1em ".repeat(1000);
    let items: String = (0..600).map(|i| format!("<p style='font-size:{}px'></p>", i + 1)).collect();
    let (doc, t) = style(&items, &format!("p {{ grid-template-columns: {list} }}"));
    let nodes = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("p"));
    let count = nodes.filter(|n| grid(t.computed(*n)).columns.is_some()).count();
    // 16 MB, and 4000 bytes and 64 for each size of a list.
    assert_eq!(count, 16 * 1024 * 1024 / (3999 - 64 + 992 * 64 - 64));
}

/// Many `repeat()`s after a long one take no time for each of its lines, and lists that are not valid count as well.
#[test]
fn names_in_repeats_take_no_time() {
    let list = "repeat(9999, [a] 1px) ".repeat(9) + &"repeat(1,[a]1px)".repeat(900);
    for (end, valid) in [("", true), ("foo", false)] {
        let items: String = (0..100).map(|i| format!("<p style='font-size: {}px'></p>", 8 + i % 2)).collect();
        let css = format!("p {{ grid-template-columns: {list}{end} }} b {{ grid-template-columns: {} }}", "1px ".repeat(20));
        let start = std::time::Instant::now();
        let (doc, t) = style(&format!("{items}<b></b>"), &css);
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
        assert_eq!(grid(t.computed(find(&doc, "p"))).columns.is_some(), valid);
        assert_eq!(grid(t.computed(find(&doc, "b"))).columns, None);
    }
}

fn name(name: &str, n: i32) -> GridLine {
    GridLine::Name(name.into(), n)
}

/// `grid_column_*`, `grid_row_single_and_negative`, `grid_area_four_line_form` and `grid_area_name_form` of starfish-rs.
#[test]
fn grid_lines() {
    use GridLine::{Auto, Number, Span};
    let most = MAX_LINE as i32;
    let span_name = |name: &str, n: u32| GridLine::SpanName(name.into(), n);
    let not_one = ["0", "1.5", "span 0", "span -1", "span 1.5", "span", "1px", "1 2", "span 1 2", "span span", "", "1, 2", "/",
        "2 span a", "a b", "auto a", "auto 2", "span auto", "0 a", "a 0", "a 1.5", "span -1 a", "span a 0", "default", "initial 2", "\"a\"", "a, b", "a 1 1"];
    let one = [("auto", Auto), ("3", Number(3)), ("-2", Number(-2)), ("SPAN 2", Span(2)), ("3 span", Span(3)), ("calc(1 + 1)", Number(2)),
        ("99999999999", Number(most)), ("-99999999999", Number(-most)), ("span 99999999999", Span(MAX_LINE)),
        ("a 2", name("a", 2)), ("-2 A", name("A", -2)), ("red 99999999999", name("red", most)), ("calc(1 + 1) a", name("a", 2)),
        ("span a", span_name("a", 1)), ("a span", span_name("a", 1)), ("span 2 a", span_name("a", 2)), ("span a 2", span_name("a", 2)),
        ("a 2 span", span_name("a", 2))];
    let sides: [(&str, fn(&ComputedStyle) -> GridLine); 4] = [
        ("grid-column-start", |s| grid(s).column[0].clone()),
        ("grid-column-end", |s| grid(s).column[1].clone()),
        ("grid-row-start", |s| grid(s).row[0].clone()),
        ("grid-row-end", |s| grid(s).row[1].clone()),
    ];
    for (property, read) in sides {
        check(property, "7", read, &one, &not_one);
        check(property, "7", read, &[("a", name("a", 0))], &["1 / 2"]);
    }
    let pairs: [(&str, fn(&ComputedStyle) -> [GridLine; 2]); 2] = [("grid-column", |s| grid(s).column), ("grid-row", |s| grid(s).row)];
    for (property, read) in pairs {
        check(property, "7 / 8", read, &one.clone().map(|(value, line)| (value, [line, Auto])), &not_one);
        check(property, "7 / 8", read, &[("1/3", [Number(1), Number(3)]), ("2 / span 2", [Number(2), Span(2)]), ("auto / -1", [Auto, Number(-1)]),
            // An end that is left out has the name.
            ("none", [name("none", 0), name("none", 0)]), ("a/b 2", [name("a", 0), name("b", 2)]), ("auto/a", [Auto, name("a", 0)]),
            ("a / span b", [name("a", 0), span_name("b", 1)]),
        ], &[
            "a/", "/a", "a/b/c", "a/inherit",
            "1 /", "/ 1", "1 / 2 / 3", "1 / 0", "0 / 1",
        ]);
    }
    let read = |s: &ComputedStyle| (grid(s).row, grid(s).column);
    check("grid-area", "7 / 7 / 7 / 7", read, &[
        ("1 / 2 / 3 / 4", ([Number(1), Number(3)], [Number(2), Number(4)])),
        ("2", ([Number(2), Auto], [Auto, Auto])),
        ("1 / span 2", ([Number(1), Auto], [Span(2), Auto])),
        ("1 / 2 / 3", ([Number(1), Number(3)], [Number(2), Auto])),
        ("a", (["a"; 2].map(|n| name(n, 0)), ["a"; 2].map(|n| name(n, 0)))),
        ("a/b", (["a"; 2].map(|n| name(n, 0)), ["b"; 2].map(|n| name(n, 0)))),
        ("a/b/c", (["a", "c"].map(|n| name(n, 0)), ["b"; 2].map(|n| name(n, 0)))),
        ("a/2/b", (["a", "b"].map(|n| name(n, 0)), [Number(2), Auto])),
        ("2/a", ([Number(2), Auto], ["a"; 2].map(|n| name(n, 0)))),
        ("a 1", ([name("a", 1), Auto], [Auto, Auto])),
        ("span a", ([span_name("a", 1), Auto], [Auto, Auto])),
    ], &["1 / 2 / 3 / 4 / 5", "1 / 0", "1 //2", "1 2"]);
}

/// `grid_props_not_inherited` of starfish-rs, and the words that go for every property.
#[test]
fn grid_is_not_inherited_but_on_demand() {
    const NAMES: [&str; 15] = [
        "grid-template-columns", "grid-template-rows", "grid-auto-columns", "grid-auto-rows", "grid-column-start", "grid-column-end",
        "grid-row-start", "grid-row-end", "grid-template-areas", "grid-auto-flow", "grid-column", "grid-row", "grid-area", "grid-template", "grid",
    ];
    let around = "div { display: grid; grid-template-columns: 1px; grid-template-rows: 2px; grid-auto-columns: 3px; \
        grid-auto-rows: 4px; grid-template-areas: \"a\"; grid-auto-flow: column; grid-area: 5 / b / 7 / 8 }";
    let (doc, t) = style("<div><p>x</p></div>", around);
    let div = t.computed(find(&doc, "div")).grid.clone();
    assert_eq!(t.computed(find(&doc, "p")).grid, None);
    let p = |css: &str| {
        let (doc, t) = style("<div><p>x</p></div>", &format!("{around} p {{ {css} }}"));
        grid(t.computed(find(&doc, "p")))
    };
    let all = |word: &str| NAMES.map(|name| format!("{name}: {word}")).join(";");
    assert_eq!(Some(p(&all("inherit"))), div.as_deref().cloned());
    assert_eq!(Some(p("all: inherit")), div.as_deref().cloned());
    for word in ["initial", "unset"] {
        assert_eq!(p(&format!("{}; {}", all("inherit"), all(word))), GridStyle::default(), "{word}");
    }
    // Each of them only sets its own.
    for name in &NAMES[..10] {
        let one = p(&format!("{name}: inherit"));
        let set = [one.columns.is_some(), one.rows.is_some(), one.auto_columns.is_some(), one.auto_rows.is_some(), one.areas.is_some(), one.by_column]
            .map(usize::from).iter().sum::<usize>()
            + one.column.iter().chain(&one.row).filter(|l| **l != GridLine::Auto).count();
        assert_eq!(set, 1, "{name}");
    }
    // The shorthands set all of theirs, by a word, with `!important` and by a `var()`.
    let ours = "grid: \"q\" 9px / 9px; grid-auto-rows: 9px; grid-auto-columns: 9px; ";
    let template = GridStyle { auto_rows: div.as_ref().unwrap().auto_rows.clone(), auto_columns: div.as_ref().unwrap().auto_columns.clone(), by_column: true, ..GridStyle::default() };
    let inherited = GridStyle { column: Default::default(), row: Default::default(), ..div.as_deref().cloned().unwrap() };
    assert_eq!(p(&format!("{ours} grid: inherit")), inherited);
    assert_eq!(p(&format!("{ours} grid: inherit; grid-template: unset")), template);
    assert_eq!(p(&format!("{ours} grid: initial")), GridStyle::default());
    assert_eq!(p("grid: \"a\" 2px / 1px !important; grid: none"), p("grid: \"a\" 2px / 1px"));
    assert_eq!(p("--x: \"a\" 2px; --y: 1px; grid: var(--x) / var(--y)"), p("grid: \"a\" 2px / 1px"));
    assert_eq!(p("--x: a; grid-area: var(--x)"), p("grid-area: a"));
    assert_eq!(p(&format!("{ours} grid: var(--none)")), GridStyle::default());
    assert_eq!(p(&format!("{ours} --x: 1px; grid: var(--x)")), GridStyle::default());
}

#[test]
fn old_names_of_gaps() {
    let read = |s: &ComputedStyle| (s.row_gap, s.column_gap);
    let px = Length::Px;
    check("grid-gap", "1px", read, &[("2px 3px", (px(2.0), px(3.0)))], &["-1px"]);
    check("grid-row-gap", "1px", read, &[("2px", (px(2.0), px(0.0)))], &["2px 3px"]);
    check("grid-column-gap", "1px", read, &[("2px", (px(0.0), px(2.0)))], &["2px 3px"]);
}
