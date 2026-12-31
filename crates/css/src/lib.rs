// Ported from starfish-rs crates/css/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! CSS source text to a stylesheet model. No cascade, no computed values and no selector matching.

pub mod color;
mod font_face;
mod media;
pub mod model;
mod parser;
pub mod selector;
pub mod tokenizer;

pub use color::parse_color;
pub use font_face::MAX_NAME;
pub use media::{Media, media_matches};
pub use model::{Component, Declaration, FontFace, Rgba, Rule, Stylesheet, Value};
pub use selector::{
    AttrOp, AttrTest, Combinator, Compound, Pseudo, PseudoElement, Selector, SelectorPart, Specificity,
};

/// [`parse_stylesheet_for`] the default [`Media`].
pub fn parse_stylesheet(css: &str) -> Stylesheet {
    parse_stylesheet_for(css, &Media::default())
}

/// Never fails: it skips most at-rules and drops malformed rules and declarations. But the rules in an `@media`
/// that is true of `media` are as if they were not in one, and what is to be imported is only named.
pub fn parse_stylesheet_for(css: &str, media: &Media) -> Stylesheet {
    parse_stylesheet_within(css, media, &mut { usize::MAX })
}

/// [`parse_stylesheet_for`] with at most `left` compound selectors, declarations and ranges of characters together, from which it takes those
/// that there are. The first rule that goes over it and all after it are dropped, and nothing is left.
pub fn parse_stylesheet_within(css: &str, media: &Media, left: &mut usize) -> Stylesheet {
    // CSS Syntax 3, 3.3. In a page the HTML tokenizer has done it.
    parser::parse(&css.replace('\0', "\u{fffd}"), media, left)
}

/// Declarations without a `{}` around them, as in a `style` attribute. Never fails: it drops malformed ones.
pub fn parse_declarations(css: &str) -> Vec<Declaration> {
    parser::parse_declarations(css)
}

/// Classifies a value like [`Value::components`], for one more look at the `raw_args` of a function.
pub fn parse_components(css: &str) -> Vec<Component> {
    parser::parse_components(css)
}

/// The same, but a word is a [`Component::Keyword`] also if it is the name of a color.
pub fn parse_words(css: &str) -> Vec<Component> {
    parser::parse_words(css)
}

/// How many px a unit is that is the same everywhere. `unit` is lowercase.
pub fn absolute_unit(unit: &str) -> Option<f32> {
    Some(match unit {
        "px" => 1.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- helpers ---

    /// Format a selector back to a canonical-ish string for readable asserts.
    fn fmt_selector(s: &Selector) -> String {
        let mut out = String::new();
        for part in &s.parts {
            match part {
                SelectorPart::Compound(c) => {
                    if c.universal {
                        out.push('*');
                    }
                    if let Some(tag) = &c.tag {
                        out.push_str(tag);
                    }
                    for id in &c.ids {
                        out.push('#');
                        out.push_str(id);
                    }
                    for cls in &c.classes {
                        out.push('.');
                        out.push_str(cls);
                    }
                }
                SelectorPart::Combinator(Combinator::Descendant) => out.push(' '),
                SelectorPart::Combinator(Combinator::Child) => out.push_str(" > "),
                SelectorPart::Combinator(Combinator::Next) => out.push_str(" + "),
                SelectorPart::Combinator(Combinator::Later) => out.push_str(" ~ "),
            }
        }
        out
    }

    fn spec(s: &Selector) -> (u32, u32, u32) {
        (s.specificity.a, s.specificity.b, s.specificity.c)
    }

    /// Parse a single-rule stylesheet and return that rule's selectors.
    fn selectors_of(css: &str) -> Vec<Selector> {
        let sheet = parse_stylesheet(css);
        assert_eq!(
            sheet.rules.len(),
            1,
            "expected exactly one rule for {css:?}"
        );
        // move selectors out
        sheet.rules.into_iter().next().unwrap().selectors
    }

    // --- §7.2 selector parsing + specificity ---

    #[test]
    fn sel_universal() {
        let sels = selectors_of("* { x: 1 }");
        assert_eq!(spec(&sels[0]), (0, 0, 0));
        assert_eq!(fmt_selector(&sels[0]), "*");
    }

    #[test]
    fn sel_tag() {
        let sels = selectors_of("div { x: 1 }");
        assert_eq!(spec(&sels[0]), (0, 0, 1));
    }

    #[test]
    fn sel_class() {
        let sels = selectors_of(".item { x: 1 }");
        assert_eq!(spec(&sels[0]), (0, 1, 0));
    }

    #[test]
    fn sel_id() {
        let sels = selectors_of("#main { x: 1 }");
        assert_eq!(spec(&sels[0]), (1, 0, 0));
    }

    #[test]
    fn sel_compound() {
        let sels = selectors_of("div.item#main { x: 1 }");
        assert_eq!(spec(&sels[0]), (1, 1, 1));
        assert_eq!(fmt_selector(&sels[0]), "div#main.item");
    }

    #[test]
    fn sel_descendant() {
        let sels = selectors_of("ul li { x: 1 }");
        assert_eq!(spec(&sels[0]), (0, 0, 2));
        assert_eq!(fmt_selector(&sels[0]), "ul li");
    }

    #[test]
    fn sel_descendant_compound() {
        let sels = selectors_of("ul li.active#first { x: 1 }");
        assert_eq!(spec(&sels[0]), (1, 1, 2));
    }

    #[test]
    fn sel_list_comma() {
        let sels = selectors_of("a, b.c { x: 1 }");
        assert_eq!(sels.len(), 2);
        assert_eq!(spec(&sels[0]), (0, 0, 1));
        assert_eq!(spec(&sels[1]), (0, 1, 1));
    }

    #[test]
    fn sel_child_combinator_stored() {
        let sels = selectors_of("div > p { x: 1 }");
        assert_eq!(spec(&sels[0]), (0, 0, 2));
        // child combinator stored
        assert!(
            sels[0]
                .parts
                .iter()
                .any(|p| matches!(p, SelectorPart::Combinator(Combinator::Child)))
        );
        assert_eq!(fmt_selector(&sels[0]), "div > p");
    }

    #[test]
    fn sel_multiple_classes() {
        let sels = selectors_of(".a.b { x: 1 }");
        assert_eq!(spec(&sels[0]), (0, 2, 0));
    }

    fn valid(selector: &str) -> bool {
        !parse_stylesheet(&format!("{selector} {{ x: 1 }}")).rules.is_empty()
    }

    fn compound(css: &str) -> Compound {
        selectors_of(&format!("{css} {{ x: 1 }}")).remove(0).into_compound().expect("no combinator")
    }

    fn spec_of(css: &str) -> (u32, u32, u32) {
        spec(&selectors_of(&format!("{css} {{ x: 1 }}"))[0])
    }

    // `a:hover` and `input[type=text]` were invalid until M2B.
    #[test]
    fn sel_unknown_drops_whole_rule() {
        for bad in [":foo", "[a", "b:not(:foo)", "::foo"] {
            assert!(!valid(bad) && !valid(&format!("a, {bad}")) && !valid(&format!("{bad}, a")), "{bad}");
        }
        assert_eq!(selectors_of("a, b:hover, c[d] { x: 1 }").len(), 3);
    }

    // --- attribute selectors ---

    #[test]
    fn attr_exists() {
        let a = &compound("[data-x]").attrs[0];
        assert_eq!((a.op, a.value.as_str(), a.ignore_case), (AttrOp::Exists, "", false));
        assert_eq!(spec_of("[data-x]"), (0, 1, 0));
    }

    #[test]
    fn attr_operators() {
        for (css, op, value) in [
            ("[class~=foo]", AttrOp::Word, "foo"), ("[title|=en]", AttrOp::Dash, "en"),
            ("[href^=\"https\"]", AttrOp::Prefix, "https"), ("[src$='.png']", AttrOp::Suffix, ".png"),
            ("[title*=x]", AttrOp::Contains, "x"), ("[ id = text ]", AttrOp::Equals, "text"),
            ("[id='']", AttrOp::Equals, ""), ("[id=\\31 0]", AttrOp::Equals, "10"),
        ] {
            let a = &compound(css).attrs[0];
            assert_eq!((a.op, a.value.as_str(), a.ignore_case), (op, value, false), "{css}");
        }
        for bad in ["[]", "[a=]", "[a=5]", "[a~ =b]", "[a~/**/=b]", "[a!=b]", "[a=b c]", "[a b]", "[a=b i i]", "[a=b", "[=b]", "[a]b"] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn attr_case_insensitive_flag() {
        for (css, ignore) in [
            ("[a=b i]", true), ("[a='b'I]", true), ("[a=b s]", false), ("[a=b]", false),
            // HTML names the attributes whose values have no case.
            ("[type=text]", true), ("[type=text s]", false), ("[TYPE=text]", true),
        ] {
            let a = &compound(css).attrs[0];
            assert_eq!((a.value.len() > 0, a.ignore_case), (true, ignore), "{css}");
        }
    }

    #[test]
    fn attr_name_lowercased() {
        assert_eq!(compound("[Data-X]").attrs[0].name, "data-x");
    }

    #[test]
    fn namespaces() {
        assert_eq!(compound("*|A").tag.as_deref(), Some("a"));
        assert!(compound("*|*").universal);
        for css in ["[*|a]", "[|a]"] {
            assert_eq!(compound(css).attrs[0].name, "a", "{css}");
        }
        // HTML elements are in a namespace.
        assert!(matches!(compound("|a").pseudos[..], [Pseudo::Never]));
        assert_eq!((spec_of("|a"), spec_of("*|*")), ((0, 0, 1), (0, 0, 0)));
        assert!(!valid("ns|a") && !valid("[ns|a]") && !valid("*|") && !valid("*|.a"));
    }

    // --- pseudo-classes ---

    #[test]
    fn pseudo_structural_bare() {
        for (css, want) in [
            ("li:first-child", "[Nth { a: 0, b: 1, of_type: false, from_end: false }]"),
            ("li:last-child", "[Nth { a: 0, b: 1, of_type: false, from_end: true }]"),
            ("li:first-of-type", "[Nth { a: 0, b: 1, of_type: true, from_end: false }]"),
            ("li:last-of-type", "[Nth { a: 0, b: 1, of_type: true, from_end: true }]"),
            ("p:root", "[Root]"), ("p:EMPTY", "[Empty]"), ("a:any-link", "[Link]"), ("a:hover", "[Never]"),
            ("a:enabled", "[Enabled]"), ("a:disabled", "[Disabled]"), ("a:checked", "[Checked]"),
        ] {
            assert_eq!(format!("{:?}", compound(css).pseudos), want, "{css}");
            assert_eq!(spec_of(css), (0, 1, 1), "{css}");
        }
        for css in ["p:only-child", "p:only-of-type"] {
            assert_eq!((compound(css).pseudos.len(), spec_of(css)), (2, (0, 1, 1)), "{css}");
        }
    }

    #[test]
    fn pseudo_interaction_states_parse() {
        for name in ["hover", "active", "focus", "focus-visible", "focus-within", "target", "visited", "popover-open"] {
            assert!(matches!(compound(&format!("a:{name}")).pseudos[..], [Pseudo::Never]), "{name}");
        }
        let not = compound("a:not(:hover)");
        let [Pseudo::Not(list)] = &not.pseudos[..] else { panic!("{not:?}") };
        assert!(matches!(list[0].pseudos[..], [Pseudo::Never]));
        assert_eq!(selectors_of("a:hover > b { x: 1 }")[0].parts.len(), 3);
    }

    #[test]
    fn pseudo_nth_forms() {
        for (raw, want) in [
            ("2", (0, 2)), ("+2", (0, 2)), ("-2", (0, -2)), ("odd", (2, 1)), (" EVEN ", (2, 0)), ("2n", (2, 0)),
            ("2n+1", (2, 1)), ("2N - 1", (2, -1)), ("-n+3", (-1, 3)), ("n", (1, 0)), ("+n", (1, 0)),
            ("-n- 3", (-1, -3)), ("0n+0", (0, 0)), ("99999999999", (0, i32::MAX)),
            ("-99999999999999999999n-99999999999", (i32::MIN, i32::MIN)),
        ] {
            for (name, kind) in [
                ("nth-child", (false, false)), ("nth-last-child", (false, true)),
                ("nth-of-type", (true, false)), ("nth-last-of-type", (true, true)),
            ] {
                let c = compound(&format!("li:{name}({raw})"));
                let [Pseudo::Nth { a, b, of_type, from_end }] = c.pseudos[..] else { panic!("{raw}: {c:?}") };
                assert_eq!(((a, b), (of_type, from_end)), (want, kind), "{name}({raw})");
            }
        }
        assert_eq!(spec_of(":nth-child(2n of .a, #b)"), (1, 1, 0));
    }

    #[test]
    fn pseudo_nth_bad_drops_rule() {
        for bad in ["", "foo", "2.5", "+ n", "+ 2", "n+", "n 3", "2n + -1", "2n1", "2 n", "n+3 of", "2n of :foo", "1e3"] {
            assert!(!valid(&format!("li:nth-child({bad})")), "{bad}");
        }
        assert!(!valid(":nth-of-type(1 of a)") && !valid(":nth-child"));
    }

    #[test]
    fn pseudo_not_specificity() {
        for (css, want) in [
            ("div:not(.x)", (0, 1, 1)), (":not(#id)", (1, 0, 0)), (":not(div)", (0, 0, 1)),
            (":not(a, .b, #c d)", (1, 0, 1)), (":not(*)", (0, 0, 0)),
        ] {
            assert_eq!(spec_of(css), want, "{css}");
        }
    }

    #[test]
    fn pseudo_not_inner() {
        let c = compound("div:not(.x, [y])");
        let [Pseudo::Not(list)] = &c.pseudos[..] else { panic!("{c:?}") };
        assert_eq!((list.len(), &list[0].classes[..]), (2, &["x".to_string()][..]));
        // One with a combinator matches few elements, so to leave it out is nearly right.
        for (css, len) in [(":not(.a .b)", 0), (":not(.a .b, .c)", 1), (":not(.c, .a > .b)", 1)] {
            let c = compound(css);
            assert!(matches!(&c.pseudos[..], [Pseudo::Not(list)] if list.len() == len), "{css}: {c:?}");
        }
        assert!(!valid(":not()") && !valid(":not(a,)") && !valid(":not(> a)") && !valid(":not(::before)"));
    }

    #[test]
    fn pseudo_functional_unknown_drops_rule() {
        for bad in [":nth-col(1)", ":foo(a)", ":hover(a)", ":not", ":is", ":not(a", ":has(:foo)"] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn pseudo_is_specificity_max() {
        assert_eq!(spec_of(":is(#a, .b)"), (1, 0, 0));
        assert_eq!(spec_of("p:is(#a, .b)"), (1, 0, 1));
        // A selector that is dropped does not count, one that matches nothing does.
        assert_eq!(spec_of(":is(#a:foo, .b, c d e)"), (0, 1, 0));
        assert_eq!(spec_of(":is(.b, #c d)"), (1, 0, 1));
    }

    #[test]
    fn pseudo_where_zero_specificity() {
        assert_eq!(spec_of(":where(#a)"), (0, 0, 0));
        assert_eq!(spec_of("p:where(#a)"), (0, 0, 1));
    }

    #[test]
    fn pseudo_has_specificity() {
        assert_eq!(spec_of("div:has(.x)"), (0, 1, 1));
        assert_eq!(spec_of("div:has(> #y, a)"), (1, 0, 1));
    }

    #[test]
    fn pseudo_is_forgives() {
        for (css, len) in [
            (":is()", 0), (":is(:foo)", 0), (":is(a, :foo, , b)", 2), (":where(::before, 5, a)", 1), (":is(:not(a), b)", 2),
            (":is([a=','], b)", 2),
        ] {
            let c = compound(css);
            let [Pseudo::Is(list)] = &c.pseudos[..] else { panic!("{c:?}") };
            assert_eq!(list.len(), len, "{css}");
        }
        assert!(valid(":-webkit-any(a, b)") && !valid(":-webkit-any(a, :foo)"));
    }

    // --- pseudo-elements ---

    #[test]
    fn pseudo_element_before_after() {
        for (css, want, spec) in [
            ("div::before", PseudoElement::Before, (0, 0, 2)), ("a::AFTER", PseudoElement::After, (0, 0, 2)),
            // Older than the second colon.
            ("div:before", PseudoElement::Before, (0, 0, 2)), ("a:after", PseudoElement::After, (0, 0, 2)),
            (".x::before", PseudoElement::Before, (0, 1, 1)), ("::before", PseudoElement::Before, (0, 0, 1)),
            ("a > ::before", PseudoElement::Before, (0, 0, 2)),
        ] {
            assert_eq!(selectors_of(&format!("{css} {{ x: 1 }}"))[0].pseudo, Some(want), "{css}");
            assert_eq!(spec_of(css), spec, "{css}");
        }
    }

    #[test]
    fn pseudo_element_without_a_box_matches_nothing() {
        for css in ["p::backdrop", "p:first-line", "p::first-letter", "p::selection", "::slotted(a)", "::-webkit-foo"] {
            let c = compound(css);
            assert!(matches!(c.pseudos[..], [Pseudo::Never]), "{css}: {c:?}");
        }
        assert!(!valid("p::unknown") && !valid("p::-moz-selection") && !valid("p:selection"));
    }

    #[test]
    fn pseudo_element_trailing_simple_or_combinator_drops() {
        for bad in [
            "div::before.x", "div::before .x", "div::before > a", "div::before::after", "div::before::before",
            "::before:hover", "::before :is(a)", "::before[a]", "::before#a", "::before a", ":is(::before)b",
        ] {
            assert!(!valid(bad), "{bad}");
        }
        assert!(valid("::before::marker") && valid("::selection:window-inactive"));
    }

    #[test]
    fn sibling_combinators() {
        let parts = |css: &str| fmt_selector(&selectors_of(css)[0]);
        assert_eq!(parts("h1+p~ b{}"), "h1 + p ~ b");
        assert_eq!(parts("a /**/ + /**/ b > c{}"), "a + b > c");
        assert_eq!(spec_of("h1 + p ~ b"), (0, 0, 3));
        for bad in ["+ a", "a +", "a ~ ~ b", "a + > b", "a ~, b"] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn names_of_ids() {
        for (css, ok) in [("#a", true), ("#-a", true), ("#--", true), ("#\\31", true), ("#1a", false), ("#-1", false), ("#-", false)] {
            assert_eq!(valid(css), ok, "{css}");
        }
    }

    #[test]
    fn nested_functions_have_a_limit() {
        let not = |n: usize| format!("{}a{}", ":not(".repeat(n), ")".repeat(n));
        assert!(valid(&not(8)) && !valid(&not(9)) && !valid(&not(10_000)));
        // The rest of a list forgives it.
        let c = compound(&format!(":is(b, {})", not(100_000)));
        assert!(matches!(&c.pseudos[..], [Pseudo::Is(list)] if list.len() == 1));
    }

    // --- §7.3 declarations / values ---

    fn one_rule(css: &str) -> Rule {
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.rules.len(), 1, "expected one rule for {css:?}");
        sheet.rules.into_iter().next().unwrap()
    }

    #[test]
    fn decl_basic_named_color() {
        let r = one_rule("p { color: red; }");
        assert_eq!(r.declarations.len(), 1);
        let d = &r.declarations[0];
        assert_eq!(d.name, "color");
        assert_eq!(d.value.raw, "red");
        assert!(!d.important);
        assert_eq!(
            d.value.components,
            vec![Component::Color(Rgba {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            })]
        );
    }

    #[test]
    fn decl_no_trailing_semicolon() {
        let r = one_rule("p { color: red }");
        assert_eq!(r.declarations[0].value.raw, "red");
    }

    #[test]
    fn decl_empty_block() {
        let r = one_rule("p {}");
        assert!(r.declarations.is_empty());
    }

    #[test]
    fn decl_multi_selector_one_decl() {
        let r = one_rule("h1, h2 { margin: 0; }");
        assert_eq!(r.selectors.len(), 2);
        assert_eq!(r.declarations.len(), 1);
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Number(0.0)]
        );
    }

    #[test]
    fn decl_dimension_and_percentage() {
        let r = one_rule(".box { width: 50%; padding: 10px 20px; }");
        assert_eq!(r.declarations.len(), 2);
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Dimension {
                value: 50.0,
                unit: "%".into()
            }]
        );
        assert_eq!(r.declarations[1].value.raw, "10px 20px");
        assert_eq!(
            r.declarations[1].value.components,
            vec![
                Component::Dimension {
                    value: 10.0,
                    unit: "px".into()
                },
                Component::Dimension {
                    value: 20.0,
                    unit: "px".into()
                },
            ]
        );
    }

    #[test]
    fn decl_hex_colors() {
        let long = one_rule("a { color: #ff0000 }");
        let short = one_rule("a { color: #f00 }");
        let red = Component::Color(Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        });
        assert_eq!(long.declarations[0].value.components, vec![red]);
        let red2 = Component::Color(Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        });
        assert_eq!(short.declarations[0].value.components, vec![red2]);
    }

    #[test]
    fn decl_rgb_function_color() {
        let r = one_rule("b { color: rgb(0, 128, 255); }");
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Color(Rgba {
                r: 0,
                g: 128,
                b: 255,
                a: 255
            })]
        );
    }

    #[test]
    fn decl_important() {
        let r = one_rule("p { color: red !important; }");
        assert!(r.declarations[0].important);
        assert_eq!(r.declarations[0].value.raw, "red");
    }

    #[test]
    fn decl_important_odd_spacing() {
        let r = one_rule("p { color: red ! important; }");
        assert!(r.declarations[0].important);
        assert_eq!(r.declarations[0].value.raw, "red");
    }

    #[test]
    fn decl_bad_declaration_recovery() {
        // first decl missing colon → dropped; second survives.
        let r = one_rule("p { color red; font-size: 12px; }");
        assert_eq!(r.declarations.len(), 1);
        assert_eq!(r.declarations[0].name, "font-size");
    }

    #[test]
    fn at_rule_block_skipped() {
        // Not `@media screen`, as starfish-rs has it: that one is true.
        let sheet = parse_stylesheet("@supports (a: b) { p { color: red } } div { color: blue }");
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(fmt_selector(&sheet.rules[0].selectors[0]), "div");
    }

    /// As Chrome has it, but for the rules around those in the blocks.
    #[test]
    fn media_blocks_lie_open_or_are_skipped() {
        for (css, want) in [
            ("a{} @media all{b{} c{}} d{}", "a b c d"),
            ("a{} @media print{b{} c{}} d{}", "a d"),
            ("@MEDIA all{a{}}", "a"),
            ("@media{a{}} b{}", "a b"),
            ("@media (width:800px) and (height:600px){a{}} b{}", "a b"),
            ("@media all{@media all{a{}} b{}} c{}", "a b c"),
            ("@media all{@media print{a{}} b{}} c{}", "b c"),
            ("@media print{@media all{a{}} b{}} c{}", "c"),
            ("@media all{@supports (a:b){a{}} b{}} c{}", "b c"),
            ("@media all;b{}", "b"),
            ("@media all b{} c{}", "c"),
            ("@media all{a{}", "a"),
            // The `}` of the block ends what is not finished in it.
            ("@media all{a} b{}", "b"),
            ("@media all{@import 'x'} b{}", "b"),
            ("@media all{@import 'x'}} b{} c{}", "c"),
            ("@media all{@media all} b{} c{}", "b c"),
            ("@media all{@import 'x'; b{}} c{}", "b c"),
            ("@media all{a[}]b{} c{}} d{}", "c d"),
            // One too many is a part of the next rule, as is a `;`.
            ("@media all{a{}}} b{} c{}", "a c"),
            ("@media all{a{} } } b{} c{}", "a c"),
            ("@media all{a:b;c{} d{}} e{}", "d e"),
            ("@media (((all{a{}} b{}", ""),
        ] {
            let rules = parse_stylesheet(css).rules;
            let names: Vec<String> = rules.iter().map(|r: &Rule| fmt_selector(&r.selectors[0])).collect();
            assert_eq!(names.join(" "), want, "{css:?}");
        }
        let narrow = Media { width: 400.0, height: 300.0 };
        for (media, want) in [(&narrow, 1), (&Media::default(), 0)] {
            assert_eq!(parse_stylesheet_for("@media (max-width:400px){a{}}", media).rules.len(), want);
        }
    }

    #[test]
    fn a_sheet_has_a_limit() {
        let parse = |css: &str, left: usize| {
            let mut rest = left;
            let sheet = parse_stylesheet_within(css, &Media::default(), &mut rest);
            (sheet.rules.len(), rest)
        };
        // What a rule takes, and one less is too little for it.
        for (rule, parts) in [
            ("a{}", 1),
            ("a{b:c}", 2),
            ("a{b:c;d:e;b:c}", 4),
            ("a,b{}", 2),
            ("a b>c + d~e{}", 5),
            ("a.b#c[d = e]:hover::before{}", 1),
            ("  * /**/ , /**/ .b {}", 2),
            (":not(a, b c).d e{}", 5),
            (":not( a ){}", 2),
            ("[a='b c'][d] f{}", 2),
            ("@media all{a{b:c}}", 2),
        ] {
            assert_eq!(parse(rule, 100), (1, 100 - parts), "{rule}");
            assert_eq!(parse(rule, parts), (1, 0), "{rule}");
            assert_eq!(parse(rule, parts - 1), (0, 0), "{rule}");
        }
        // The first that does not fit ends it, also for those that would.
        assert_eq!(parse("a{b:c}a{b:c;d:e}a{}", 4), (1, 0));
        assert_eq!(parse("a{b:c}@media all{a{b:c;d:e}}a{}", 4), (1, 0));
        // What is dropped for another reason takes nothing.
        assert_eq!(parse("1{}a{1:2;b}@media print{a{b:c}}@font-face{a:b}a:foo b{}", 9), (1, 8));
        let mut rest = 0;
        assert!(parse_stylesheet_within("@import 'a';", &Media::default(), &mut rest).imports.is_empty());
        assert_eq!(parse_stylesheet(&"a{b:c}".repeat(1000)).rules.len(), 1000);
    }

    /// A vector has room for four when it gets its first, which would take most of the memory of a large sheet.
    #[test]
    fn a_sheet_keeps_no_room() {
        let sheet = parse_stylesheet("a.b#c[d]:hover, e > f { g: h; i: j k }");
        let Rule { selectors, declarations } = &sheet.rules[0];
        assert_eq!((selectors.capacity(), declarations.capacity()), (2, 2));
        assert_eq!(declarations[1].value.components.capacity(), 2);
        assert_eq!((selectors[0].parts.capacity(), selectors[1].parts.capacity()), (1, 3));
        let SelectorPart::Compound(c) = &selectors[0].parts[0] else { panic!("not a compound") };
        assert_eq!([c.ids.capacity(), c.classes.capacity(), c.attrs.capacity(), c.pseudos.capacity()], [1; 4]);
    }

    #[test]
    fn at_rule_statement_skipped() {
        let sheet = parse_stylesheet("@import \"x.css\"; p { color: red }");
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(fmt_selector(&sheet.rules[0].selectors[0]), "p");
    }

    fn imports(css: &str) -> Vec<String> {
        parse_stylesheet(css).imports
    }

    // From starfish-rs crates/css/src/lib.rs @ 8866dd1. There `layer` and `supports()` are ignored, and these sheets used.
    #[test]
    fn import_urls() {
        let sheet = parse_stylesheet(
            "@charset \"utf-8\"; @import \"a.css\"; @import url(b.css); \
             @import url( 'c d.css' ) screen; @import url(\"e.css\") layer(base) \
             supports(display: grid) not print; @import 'f.css' layer; p { color: red }",
        );
        assert_eq!(sheet.imports, ["a.css", "b.css", "c d.css"]);
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(imports("@import url(//h.test/x.css?a=1&b=2);"), ["//h.test/x.css?a=1&b=2"]);
    }

    // From there too.
    #[test]
    fn import_dropped_when_invalid_or_print() {
        assert!(imports("@import \"a.css\" print;").is_empty());
        assert!(imports("@import \"a.css\" only print, tv;").is_empty());
        assert_eq!(imports("@import \"a.css\" print, screen;"), ["a.css"]);
        assert!(imports("p {} @import \"a.css\";").is_empty());
        assert!(imports("@media screen {} @import \"a.css\";").is_empty());
        assert!(imports("@namespace svg url(x); @import \"a.css\";").is_empty());
        assert_eq!(imports("@layer a, b; @import \"a.css\";"), ["a.css"]);
        let sheet = parse_stylesheet("@import foo; @import \"a.css\" { p {} } div { color: red }");
        assert!(sheet.imports.is_empty());
        assert_eq!(sheet.rules.len(), 1);
    }

    /// Each as in Chrome.
    #[test]
    fn forms_of_import() {
        for css in [
            "@IMPORT URL(a);", "@import'a';", "@import/**/url(a);", "@import/* ; */'a'/* ; */;", "@import\n url(\n'a'\t)\n;", "@\\69mport '\\61';",
            "@import u\\72l('a');", "@import u\\72l(\\61);", "@import 'a'", "@import 'a", "@import url(a", "@import url('a'", "@import url('a",
            "@import 'a'screen;", "@import url(a)screen;", "@import 'a' (min-width:800px);", "@import 'a' screen and (max-width:800px);",
            "@import 'a' /* print */;", "@import 'a' ??, screen;",
        ] {
            assert_eq!(imports(css), ["a"], "{css:?}");
        }
        for css in [
            "@importurl(a);", "@import url/**/(a);", "@import url (a);", "@import 'a\n';", "@import 'a' 'a';", "@import url(a b);", "@import url('a' 'b');",
            "@import url('a' b);", "@import src('a');", "@import a;", "@import;", "@import", "@import url();", "@import screen 'a';", "@import 'a' print;",
            "@import 'a' (min-width:801px);", "@import 'a' not screen;", "@import 'a' );", "@import 'a' {}", "@import 'a' p{}", "@import 'a' @import 'a';",
            "(@import 'a';)", "p{@import 'a';}", "@media all{@import 'a';}", "@layer a{@import 'a';}", "<!-- @import 'a' {} -->", "}@import 'a';",
        ] {
            assert!(imports(css).is_empty(), "{css:?}");
        }
    }

    /// Each as in Chrome.
    #[test]
    fn what_can_be_before_an_import() {
        for before in [
            "@charset 'x';", "@layer a;", "@layer a;@import 'b' print;", "@foo;", "@foo{p{}}", "@foo{}@import 'b' print;", "@media all;", "@font-face;",
            "@-moz-document url(){}", "@import b;@layer a;", "@import 'b'{}@layer a;", "@import 'b' print;@charset 'x';", "@import 'b' print;@foo;", "{}",
            "1{}", "p:foo{}", "<!-- -->", "@import;",
        ] {
            assert_eq!(imports(&format!("{before}@import 'a';")), ["a"], "{before}");
        }
        for before in [
            "p{}", "p{x}", "p:hover{}", "@media print{}", "@supports (a:b){}", "@layer{}", "@layer a{}", "@import 'b' print;@layer a;", "@namespace url(x);",
            "@FONT-FACE{}", "@keyframes a{}", "@-webkit-keyframes a{}", "@page{}", "@container (width>1px){}", "@scope{}", "@starting-style{}",
            "@counter-style a{}", "@font-feature-values a{}", "@font-palette-values --a{}", "@position-try --a{}", "@view-transition{}",
            "@function --a(){}", "@property --a{syntax:'*';inherits:false}",
        ] {
            assert!(imports(&format!("{before}@import 'a';")).is_empty(), "{before}");
        }
    }

    #[test]
    fn comment_in_value_stripped() {
        let r = one_rule("p { color: /* x */ blue; }");
        assert_eq!(r.declarations[0].value.raw, "blue");
    }

    #[test]
    fn empty_inputs() {
        assert!(parse_stylesheet("").rules.is_empty());
        assert!(parse_stylesheet("   \n\t ").rules.is_empty());
        assert!(parse_stylesheet("/* only a comment */").rules.is_empty());
    }

    #[test]
    fn multi_rule_nested_compound() {
        let sheet =
            parse_stylesheet("nav ul li a { text-decoration: none } .btn { display: block }");
        assert_eq!(sheet.rules.len(), 2);
        assert_eq!(spec(&sheet.rules[0].selectors[0]), (0, 0, 4));
        assert_eq!(spec(&sheet.rules[1].selectors[0]), (0, 1, 0));
    }

    #[test]
    fn function_kept_verbatim() {
        let r = one_rule("div { background: url(foo.png) }");
        match &r.declarations[0].value.components[0] {
            Component::Function { name, raw_args } => {
                assert_eq!(name, "url");
                assert_eq!(raw_args, "foo.png");
            }
            other => panic!("expected function, got {other:?}"),
        }
    }

    #[test]
    fn string_escaped_multibyte_no_panic() {
        // `\é` escape before a multibyte char must not panic mid-char.
        let r = one_rule("p{content:\"\\é\"}");
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Str("é".into())]
        );
    }

    #[test]
    fn raw_multibyte_value_no_panic() {
        // Multibyte char in a raw (delim) value position must not panic.
        let r = one_rule("p{x:£}");
        assert_eq!(r.declarations[0].value.raw, "£");
    }

    #[test]
    fn semicolon_inside_function_not_truncated() {
        let sheet = parse_stylesheet("p{grid:foo(a;b);color:red}");
        assert_eq!(sheet.rules.len(), 1);
        let decls = &sheet.rules[0].declarations;
        assert_eq!(decls.len(), 2);
        assert_eq!(decls[0].name, "grid");
        assert!(
            decls[0].value.raw.contains("foo(a;b)"),
            "grid raw was {:?}",
            decls[0].value.raw
        );
        assert_eq!(decls[1].name, "color");
    }

    #[test]
    fn nested_function_balanced() {
        let r = one_rule("p{color:rgb(rgb(0,0,0))}");
        assert_eq!(r.declarations[0].value.components.len(), 1);
        match &r.declarations[0].value.components[0] {
            Component::Function { name, raw_args } => {
                assert_eq!(name, "rgb");
                assert_eq!(raw_args, "rgb(0,0,0)");
            }
            other => panic!("expected single function, got {other:?}"),
        }
    }

    #[test]
    fn unterminated_function_no_panic() {
        // An unclosed function runs to the end of the input, as in CSS Syntax 3.
        let sheet = parse_stylesheet("p{x:url(abc }");
        // No panic is the primary assertion; recovery yields at most one rule.
        assert!(sheet.rules.len() <= 1);
    }

    #[test]
    fn smoke_small_stylesheet() {
        let css = "
            /* header */
            body { margin: 0; background: #fff; }
            h1, h2 { color: navy; }
            #main .content p { font-size: 14px; line-height: 1.5; }
            a:foo { color: red } /* invalid → dropped */
            @media print { body { color: black } }
        ";
        let sheet = parse_stylesheet(css);
        // body, (h1,h2), (#main .content p)  → 3 rules; a:foo dropped, @media dropped.
        assert_eq!(sheet.rules.len(), 3);
        assert_eq!(fmt_selector(&sheet.rules[0].selectors[0]), "body");
        assert_eq!(sheet.rules[1].selectors.len(), 2);
        assert_eq!(spec(&sheet.rules[2].selectors[0]), (1, 1, 1));
        // background #fff resolved
        assert_eq!(
            sheet.rules[0].declarations[1].value.components,
            vec![Component::Color(Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255
            })]
        );
    }

    // --- added in the port ---

    /// The `<style>` of docs/examples/demo.html.
    const DEMO: &str = "
  body { margin: 16px; background-color: #f0f4f8; font-family: sans; }
  h1 { color: #1a3d6d; font-size: 28px; font-weight: normal; }
  .card {
    background-color: #ffffff;
    border: 4px solid #e07b39;
    padding: 12px;
    margin: 10px 0;
    width: 60%;
  }
  .tag { color: #2e8b57; }
  p { color: #333333; font-size: 16px; }
";

    fn px(value: f32) -> Component {
        Component::Dimension {
            value,
            unit: "px".to_string(),
        }
    }

    #[test]
    fn em_without_integer_part() {
        let r = one_rule("h1 { margin: .67em 0 }");
        assert_eq!(
            r.declarations[0].value.components,
            vec![
                Component::Dimension {
                    value: 0.67,
                    unit: "em".to_string()
                },
                Component::Number(0.0)
            ]
        );
    }

    #[test]
    fn demo_stylesheet() {
        let sheet = parse_stylesheet(DEMO);
        let selectors: Vec<String> = sheet
            .rules
            .iter()
            .map(|r: &Rule| fmt_selector(&r.selectors[0]))
            .collect();
        assert_eq!(selectors, ["body", "h1", ".card", ".tag", "p"]);
        let counts: Vec<usize> = sheet
            .rules
            .iter()
            .map(|r: &Rule| r.declarations.len())
            .collect();
        assert_eq!(counts, [3, 3, 5, 1, 2]);
        let border = &sheet.rules[2].declarations[1];
        assert_eq!(border.value.raw, "4px solid #e07b39");
        assert_eq!(
            border.value.components,
            vec![
                px(4.0),
                Component::Keyword("solid".to_string()),
                Component::Color(Rgba {
                    r: 0xe0,
                    g: 0x7b,
                    b: 0x39,
                    a: 255
                }),
            ]
        );
    }

    #[test]
    fn cut_off_inputs_end() {
        let odd =
            "@media x{a{b:c}}/* é */ é>.b , #c{d:f(g(1e+2é;'\\é\"}')!important;h:\"\\\"é/*\"}[(";
        for css in [DEMO, odd] {
            let all = parse_stylesheet(css).rules.len();
            for (i, _) in css.char_indices() {
                assert!(
                    parse_stylesheet(&css[..i]).rules.len() <= all,
                    "{:?}",
                    &css[..i]
                );
                parse_stylesheet(&css[i..]);
                for opener in [
                    "/*", "\"", "'", "f(", "url(", "{", "}", "\\", "!", "@", "1e", "-.",
                ] {
                    parse_stylesheet(&format!("{}{opener}", &css[..i]));
                    parse_stylesheet(&format!("{}{opener}{}", &css[..i], &css[i..]));
                }
            }
        }
    }

    #[test]
    fn deep_nesting_ends() {
        for unit in [
            "([{", "([)]", "(", "[", "{", "f(", "url(", "url( \"", "rgb(", "a{b:", "a{b:f(", "@m{",
            "f(}", ")", "}", "/*", "a>", ".a ",
        ] {
            let deep = unit.repeat(20_000);
            for prefix in ["", "a{", "a{b:"] {
                parse_stylesheet(&format!("{prefix}{deep}"));
            }
        }
    }

    #[test]
    fn dangling_child_combinator_drops_rule() {
        // As in starfish-rs @ 8866dd1; 31d09d3 read `div >` as `div`.
        for css in [
            "div > { x: 1 }",
            "> p { x: 1 }",
            "a > > b { x: 1 }",
            "a, { x: 1 }",
            "{ x: 1 }",
        ] {
            assert!(parse_stylesheet(css).rules.is_empty(), "{css:?}");
        }
    }

    #[test]
    fn raw_has_no_comments() {
        // 31d09d3 kept a comment that touches the token after it.
        let r = one_rule("p { border:/*a*/1px  /*b*/ solid/*c*/ red/*d*/!/*e*/important }");
        assert_eq!(r.declarations[0].value.raw, "1px solid red");
        assert!(r.declarations[0].important);
        // Without the space these would be one token.
        assert_eq!(
            one_rule("p { margin: 1px/**/2px }").declarations[0]
                .value
                .raw,
            "1px 2px"
        );
    }

    #[test]
    fn comments_in_function_arguments() {
        let r = one_rule("p { color: rgb(1,/*c*/2,3); x: f(/*a*/ b/*;)*/,c /*d*/) }");
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Color(Rgba {
                r: 1,
                g: 2,
                b: 3,
                a: 255
            })]
        );
        assert_eq!(
            r.declarations[1].value.components,
            vec![Component::Function {
                name: "f".into(),
                raw_args: "b ,c".into()
            }]
        );
    }

    #[test]
    fn modern_rgb_in_a_value() {
        let r = one_rule("p { border: 1px solid RGB(1 2 3 / 50%) }");
        assert_eq!(
            r.declarations[0].value.components[2],
            Component::Color(Rgba {
                r: 1,
                g: 2,
                b: 3,
                a: 128
            })
        );
    }

    /// Each rule as its first selector and the names of its declarations.
    fn outline(css: &str) -> Vec<String> {
        let mut out = Vec::new();
        for r in parse_stylesheet(css).rules {
            let names: Vec<String> = r
                .declarations
                .into_iter()
                .map(|d: Declaration| d.name)
                .collect();
            out.push(format!(
                "{}:{}",
                fmt_selector(&r.selectors[0]),
                names.join(",")
            ));
        }
        out
    }

    #[test]
    fn nested_blocks_do_not_end_the_rule() {
        for css in [
            // Nested rules and at-rules are dropped, and what follows their block is kept.
            "p{a{b:c} color:red} q{color:blue}",
            "p{a{b{c:d} e:f} color:red} q{color:blue}",
            "p{a:hover{b:c} color:red} q{color:blue}",
            "p{&.x > y{b:c;d:e} color:red} q{color:blue}",
            "p{{b:c} color:red} q{color:blue}",
            "p{@media x{a:b} color:red} q{color:blue}",
            "p{@media x{a{b:c}} color:red} q{color:blue}",
            // A block inside parentheses belongs to the bad declaration.
            "p{a ({b:c;}) d;color:red} q{color:blue}",
        ] {
            assert_eq!(outline(css), ["p:color", "q:color"], "{css:?}");
        }
    }

    #[test]
    fn escapes_in_rules() {
        let r = one_rule("\\70.\\61 #\\31 b{\\;x:1;c\\6f lor:\\72 ed!\\69mportant;x\\;:2}");
        assert_eq!(fmt_selector(&r.selectors[0]), "p#1b.a");
        assert_eq!(outline("\\70{\\;x:1;c\\6f lor:red}"), ["p:;x,color"]);
        assert!(r.declarations[1].important);
        assert_eq!(r.declarations[1].value.components, [Component::Color(Rgba { r: 255, g: 0, b: 0, a: 255 })]);
        // An escaped `;`, `{` or `}` ends nothing.
        assert_eq!(outline("p{a:b\\;c:d;e:f\\}}q{g:\\{}"), ["p:a,e", "q:g"]);
        // A string ends with its line.
        assert_eq!(outline("p{a:'b\n;c:d}q{e:f}"), ["p:a,c", "q:e"]);
        // NUL is no char of CSS.
        assert_eq!(outline(".a\0b{c:d}"), [".a\u{fffd}b:c"]);
    }

    #[test]
    fn raw_text_reads_the_same_again() {
        for value in ["'a\nb'", "\"a\nb", "a \\\n b", "a\\\n", "\\72 ed \\", "f('a\nb)"] {
            let r = parse_declarations(&format!("x:{value}"));
            let v = &r[0].value;
            assert_eq!(parse_components(&v.raw), v.components, "{value:?}");
        }
    }

    #[test]
    fn a_stray_closer_costs_the_next_rule() {
        // CSS Syntax 3 and Chrome; starfish-rs skips the `}` and the `;`.
        for stray in ["}", ";", "}}}", "} ;", ")", "]"] {
            assert_eq!(
                outline(&format!("p{{a:b}}{stray} q{{c:d}} b{{e:f}}{stray}")),
                ["p:a", "b:e"],
                "{stray}"
            );
        }
        assert_eq!(outline("} @x {q{c:d}} b{e:f}"), ["b:e"]);
        assert_eq!(outline("@x {q{c:d}}} b{e:f} p{a:b}"), ["p:a"]);
        assert_eq!(outline("p{a:b};"), ["p:a"]);
    }

    /// As Chrome has it.
    #[test]
    fn html_comment_marks_count_only_inside_rules() {
        for css in [
            "<!-- p{a:b} -->",
            "<!-- --> p{a:b}",
            "<!---->p{a:b}",
            "--><!--p{a:b}",
            "-->@x{} p{a:b}",
            "@x <!-- y; p{a:b}",
            "p{a:b; --> c:d}",
            // Part of the selector that follows them, or of a value.
            "p{a:b} q <!-- {c:d}",
            "p{a:b} <!--->q{c:d}",
            "p{a:b} <!- - q{c:d}",
            "@x{<!-- q{c:d} -->} p{a:b}",
        ] {
            let rules = outline(css);
            assert_eq!(rules, ["p:a"], "{css}");
        }
        assert_eq!(outline("p{a:b}--> q{c:d}"), ["p:a", "q:c"]);
        // The name `q--` before a `>`.
        assert_eq!(outline("q--> r{c:d}").len(), 1);
        let r = one_rule("p{x: a <!-- -->}");
        let raw = |s: &str| Component::Raw(s.to_string());
        assert_eq!(
            r.declarations[0].value.components,
            [Component::Keyword("a".to_string()), raw("<!--"), raw("-->")]
        );
    }

    #[test]
    fn brackets_hide_what_is_inside() {
        // During recovery.
        assert_eq!(
            outline("p{bad f(};x:y;) z; color:red} q{color:blue}"),
            ["p:color", "q:color"]
        );
        assert_eq!(
            outline("p{bad [};] z; color:red} q{color:blue}"),
            ["p:color", "q:color"]
        );
        // In a value.
        assert_eq!(
            outline("p{a:f(};x:y;) z; color:red} q{color:blue}"),
            ["p:a,color", "q:color"]
        );
        assert_eq!(
            outline("p{a:[;)}]; color:red} q{color:blue}"),
            ["p:a,color", "q:color"]
        );
        // In a prelude.
        assert_eq!(outline("@x [;{}] (}) {p{a:b}} q{color:blue}"), ["q:color"]);
        assert_eq!(outline("p[{}]{a:b} q{color:blue}"), ["q:color"]);
    }

    #[test]
    fn unquoted_url_hides_brackets_up_to_its_parenthesis() {
        for url in [
            "url(a[1.png)",
            "URL(a{1.png)",
            "url(a(1.png)",
            "url( ;}a.png )",
            "url(a\\)[b)",
            "url(it's.png)",
            "url(a\"b)",
            "url(//h/*.png)",
            "url( \")[\" )",
        ] {
            for (css, want) in [
                // In a value, a prelude, a statement, a bad declaration and a nested at-rule.
                (
                    format!("p{{order:1;background:{url};widows:3}}h1{{color:red}}"),
                    vec!["p:order,background,widows", "h1:color"],
                ),
                (format!("p {url}{{a:b}}h1{{color:red}}"), vec!["h1:color"]),
                (format!("@import {url};h1{{color:red}}"), vec!["h1:color"]),
                (
                    format!("p{{bad {url};color:red}}h1{{color:red}}"),
                    vec!["p:color", "h1:color"],
                ),
                (
                    format!("p{{@x {url}{{a:b}}color:red}}h1{{color:red}}"),
                    vec!["p:color", "h1:color"],
                ),
            ] {
                assert_eq!(outline(&css), want, "{css}");
            }
        }
        let r = one_rule("p { x: f(URL( a[/*b*/\\)c )) Url(d(e) 1px }");
        assert_eq!(
            r.declarations[0].value.components,
            vec![
                Component::Function {
                    name: "f".into(),
                    raw_args: "URL( a[/*b*/\\)c )".into()
                },
                Component::Function {
                    name: "url".into(),
                    raw_args: "d(e".into()
                },
                px(1.0),
            ]
        );
        // Without its `)` it runs to the end.
        assert_eq!(outline("p{a:b;x:url(c;d:e}h1{color:red}"), ["p:a,x"]);
    }

    #[test]
    fn function_arguments_end_at_its_own_parenthesis() {
        let r = one_rule("p { x: f(a{b)}c)[d }");
        // The `[` is never closed, so the value runs to the end.
        assert_eq!(r.declarations[0].value.raw, "f(a{b)}c)[d }");
        assert_eq!(
            r.declarations[0].value.components[0],
            Component::Function {
                name: "f".into(),
                raw_args: "a{b)}c".into()
            }
        );
        let r = one_rule("p { x: f(a(b)");
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Function {
                name: "f".into(),
                raw_args: "a(b)".into()
            }]
        );
    }

    #[test]
    fn transparent_is_a_color() {
        let r = one_rule("p { background-color: Transparent }");
        assert_eq!(
            r.declarations[0].value.components,
            vec![Component::Color(Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0
            })]
        );
    }

    // --- declarations and values without a block ---

    /// `name: raw`, with `!` for an important one.
    fn declarations(css: &str) -> Vec<String> {
        let mark = |d: &Declaration| if d.important { "!" } else { "" };
        parse_declarations(css).iter().map(|d| format!("{}: {}{}", d.name, d.value.raw, mark(d))).collect()
    }

    #[test]
    fn declaration_lists() {
        for (css, want) in [
            ("", vec![]),
            ("x", vec![]),
            (" COLOR : Red ;; width:5px/*", vec!["color: Red", "width: 5px"]),
            ("color:red!important;width:5px\n", vec!["color: red!", "width: 5px"]),
            // A `}` ends nothing, and is only part of what is dropped.
            ("}color:red;width:5px", vec!["width: 5px"]),
            ("color:red;}width:5px;height:6px", vec!["color: red", "height: 6px"]),
            ("}}};width:5px", vec!["width: 5px"]),
            ("width:}5px", vec!["width: }5px"]),
            ("color:red !important}", vec!["color: red !important}"]),
            // Neither a rule nor what looks like one declares anything.
            ("{width:5px}", vec![]),
            ("x{;width:5px", vec![]),
            ("a{color:red};width:5px", vec!["width: 5px"]),
            ("@media x{color:red} width:5px", vec!["width: 5px"]),
            ("@x;width:5px", vec!["width: 5px"]),
            ("(});width:5px", vec!["width: 5px"]),
            ("-->;width:5px;<!-- height:6px", vec!["width: 5px"]),
        ] {
            assert_eq!(declarations(css), want, "{css:?}");
        }
    }

    #[test]
    fn custom_properties_keep_what_others_do_not() {
        for (css, want) in [
            ("--X:1;--x:2;COLOR:red", vec!["--X: 1", "--x: 2", "color: red"]),
            ("--x:;--y: ;--z: !important;color:", vec!["--x: ", "--y: ", "--z: !"]),
            ("--x:{a:b;c};color:red", vec!["--x: {a:b;c}", "color: red"]),
            ("--x:a{b}c", vec!["--x: a{b}c"]),
            ("--x", vec![]),
            ("--x 1;color:red", vec!["color: red"]),
            ("--x:a !b;color:red", vec!["color: red"]),
            ("--x:a)b;color:red", vec!["color: red"]),
            ("--x:[)];--y:'a\nb;color:red", vec!["color: red"]),
            ("--x:(!) [;]", vec!["--x: (!) [;]"]),
            ("--x:var(--y,(;));--z:var();--z:f(var(y))", vec!["--x: var(--y,(;))"]),
            ("a:1 VAR( --y );a:var(--y)!;a:var(--y z);a:var(--y,!)", vec!["a: 1 VAR( --y )"]),
            // Others are left to their properties.
            ("a:1 !b;a:f(!)", vec!["a: 1 !b", "a: f(!)"]),
        ] {
            assert_eq!(declarations(css), want, "{css:?}");
            // In a block too.
            let rules = parse_stylesheet(&format!("p{{{css}}}q{{}}")).rules;
            assert_eq!((rules.len(), rules[0].declarations.len()), (2, want.len()), "{css:?}");
        }
    }

    #[test]
    fn what_is_open_at_the_end_is_closed_for_a_var() {
        for (css, want) in [
            ("--x:f([{a", "--x: f([{a}])"), ("a:f(var(--y,1", "a: f(var(--y,1))"), ("--x:url(a", "--x: url(a)"),
            ("a:f(1", "a: f(1"),
        ] {
            assert_eq!(declarations(css), [want], "{css:?}");
        }
        assert!(declarations("--x:(]").is_empty());
    }

    #[test]
    fn declaration_lists_and_blocks_agree() {
        for css in ["color: red; width: 5px", "a: b(;) c, 'd'; e: #fff", "a: url(x;y); b: 1", "x y: z; a: (b"] {
            let sheet = parse_stylesheet(&format!("p {{{css}"));
            assert_eq!(format!("{:?}", parse_declarations(css)), format!("{:?}", sheet.rules[0].declarations), "{css}");
        }
    }

    #[test]
    fn components_of_arguments() {
        let sheet = parse_stylesheet("p { a: f(to left, rgb(1 2 3) 5%, 'x' g(2px, }), red) }");
        let [Component::Function { raw_args, .. }] = &sheet.rules[0].declarations[0].value.components[..] else {
            panic!("not one function");
        };
        let comps = parse_components(raw_args);
        assert_eq!(comps.len(), 10);
        assert_eq!(comps[..3], [Component::Keyword("to".into()), Component::Keyword("left".into()), Component::Comma]);
        assert_eq!(comps[3], Component::Color(Rgba { r: 1, g: 2, b: 3, a: 255 }));
        assert_eq!(comps[4], Component::Dimension { value: 5.0, unit: "%".into() });
        assert_eq!(comps[7], Component::Function { name: "g".into(), raw_args: "2px, }".into() });
        for (css, want) in [("", 0), ("  ", 0), ("/*", 0), ("f(", 1), ("a}b;c", 5), ("{ x", 2)] {
            assert_eq!(parse_components(css).len(), want, "{css:?}");
        }
    }
}
