//! `::before`, `::after` and `content`. What a value gives was compared with Chrome 159.

use starfish_css::{Media, parse_stylesheet};
use starfish_dom::{Document, NodeId, NodeKind};
use starfish_html::parse;
use starfish_style::*;

fn style(html: &str, css: &str) -> (Document, StyledTree) {
    let mut doc = parse(&format!("<!DOCTYPE html>{html}"));
    let tree = style_page(&mut doc, &[parse_stylesheet(css)], &Media::default());
    (doc, tree)
}

fn find(doc: &Document, tag: &str) -> NodeId {
    let mut all = (0..doc.len()).map(NodeId::from_index);
    all.find(|n| doc.tag_name(*n) == Some(tag)).unwrap_or_else(|| panic!("no <{tag}>"))
}

fn boxes(doc: &Document) -> usize {
    (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n).is_some_and(|t| t.starts_with("::"))).count()
}

/// The text in `node`, where a box is `[` its text `]`.
fn text(doc: &Document, node: NodeId) -> String {
    let mut out = String::new();
    for n in doc.children(node) {
        match doc.kind(n) {
            NodeKind::Text(t) => out.push_str(t),
            _ if doc.tag_name(n).is_some_and(|t| t.starts_with("::")) => out.push_str(&format!("[{}]", text(doc, n))),
            _ => out.push_str(&text(doc, n)),
        }
    }
    out
}

/// The text of `<body>` with the boxes in it.
fn page(html: &str, css: &str) -> String {
    let (doc, _) = style(html, css);
    text(&doc, find(&doc, "body"))
}

/// The text of `::before` with `value` after a valid `content`, `None` without a box.
fn before(value: &str) -> Option<String> {
    let html = "<b data-x='X\"y' data-n=7 red=R></b>";
    let all = page(html, &format!("b::before {{ content: \"F\"; content: {value} }}"));
    Some(all.strip_prefix('[')?.strip_suffix(']')?.to_string())
}

fn rgb(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgba { r, g, b, a: 255 }
}

#[test]
fn pseudo_before_text_entry() {
    let (doc, t) = style("<div>x<i></i></div>", "div::before { content: \"a\" } div:AFTER { content: 'b' }");
    let kids = doc.children(find(&doc, "div"));
    let tags: Vec<Option<&str>> = kids.iter().map(|n| doc.tag_name(*n)).collect();
    assert_eq!(tags, [Some("::before"), None, Some("i"), Some("::after")]);
    assert_eq!(page("<div>x<i></i></div>", "div::before { content: \"a\" }"), "[a]x");
    // Each element has its style, and no text has one.
    for n in (0..doc.len()).map(NodeId::from_index) {
        assert_eq!(t.get(n).is_some(), doc.tag_name(n).is_some());
    }
    // In an element without children.
    assert_eq!(page("<div></div>", "div::after { content: \"b\" } div::before { content: \"a\" }"), "[a][b]");
}

#[test]
fn pseudo_none_normal_no_decl_no_entry() {
    for word in ["none", "NORMAL", "inherit", "initial", "unset", "revert"] {
        assert_eq!(before(word), None, "{word}");
    }
    assert_eq!(page("<b>x</b>", "b::before { color: red; display: block; height: 9px }"), "x");
}

#[test]
fn pseudo_empty_string_makes_entry() {
    let (doc, t) = style("<b>x</b>", "b::before { content: \"\"; display: block; height: 9px }");
    let boxed = doc.first_child(find(&doc, "b")).unwrap();
    assert_eq!((doc.tag_name(boxed), doc.first_child(boxed)), (Some("::before"), None));
    assert_eq!((t.computed(boxed).display, t.computed(boxed).height), (Display::Block, Length::Px(9.0)));
}

#[test]
fn pseudo_string_concat() {
    for (value, want) in [
        ("\"a\" \"b\"", "ab"), ("\"a\"'b'", "ab"), ("\"\\2014\"", "\u{2014}"), ("\"\\2014 x\"", "\u{2014}x"),
        ("\"a\\A b\"", "a\nb"), ("\" *\"", " *"), ("\"a\" !important", "a"), ("\"\\201C\"", "\u{201c}"),
    ] {
        assert_eq!(before(value).as_deref(), Some(want), "{value}");
    }
}

#[test]
fn pseudo_attr_content() {
    for (value, want) in [
        ("attr(data-x)", "X\"y"), ("ATTR( DATA-X )", "X\"y"), ("attr(data-x raw-string)", "X\"y"), ("attr(data-x, 'f')", "X\"y"),
        ("attr(data-none, 'f')", "f"), ("attr(data-none raw-string, 'f' \"g\")", "fg"), ("attr(red)", "R"),
        ("attr(data\\-n)", "7"), ("attr(data-n, 5)", "7"), ("attr(data-n) attr(data-n)", "77"),
    ] {
        assert_eq!(before(value).as_deref(), Some(want), "{value}");
    }
    // Valid until the element is known, so the declaration before does not count.
    for none in [
        "attr(data-none, )", "attr(data-none, 5)", "attr(data-none, f)", "'a' attr(data-none, 5)", "attr(data-x string)",
        "attr(data-n px)", "attr(data-x data-n)", "var(--none)",
    ] {
        assert_eq!(before(none), None, "{none}");
    }
}

#[test]
fn pseudo_attr_missing_empty_string() {
    assert_eq!(before("attr(data-none)").as_deref(), Some(""));
}

#[test]
fn pseudo_content_mixed_order() {
    assert_eq!(before("\"[\" attr(data-n) \"]\"").as_deref(), Some("[7]"));
}

#[test]
fn content_with_custom_properties() {
    let of = |css: &str| page("<p title=T><b title=t></b></p>", css);
    assert_eq!(of("p { --i: '\\2014' } b::before { content: var(--i) }"), "[\u{2014}]");
    assert_eq!(of("b::before { content: var(--x, 'a') attr(title) }"), "[at]");
    assert_eq!(of("b::before { content: '<' attr(none, var(--x, 'f')) '>' }"), "[<f>]");
    // Those of the box itself count, but not for the element.
    let css = "b { --i: 'e' } b::before { --i: 'p' } b::before, b::after { content: var(--i) }";
    assert_eq!(of(css), "[p][e]");
    assert_eq!(of("b::before { --i: 'x' attr(title); --j: var(--i) '!'; content: var(--j) }"), "[xt!]");
    // A wrong one has won before it is known to be wrong.
    for css in ["--i: 5", "--i: none", "--i: 'a', 'b'", "--i: ", "--i: inherit", "--i: attr(none, 5)", "--j: 'a'"] {
        assert_eq!(of(&format!("b::before {{ {css}; content: 'F'; content: var(--i) }}")), "", "{css}");
    }
    assert_eq!(of("b::before { content: 'F'; content: var(5) }"), "[F]");
    // In the cascade it is like any other.
    assert_eq!(of("b::before { content: 'a' !important; content: var(--x, 'b') }"), "[a]");
    assert_eq!(of("p b::before { content: var(--x, 'b') } b::before { content: 'a' }"), "[b]");
    // Each declaration has its own result.
    let css = "p { --a: 'a'; --b: blue } b::before { content: var(--a); color: var(--b) } b::after { content: var(--b) }";
    assert_eq!(of(css), "[a]");
    // Two elements, and two values of one declaration.
    let css = "b { --i: attr(title) } b + b { --i: 'z' } b::before { content: var(--i) }";
    assert_eq!(page("<b title=1></b><b></b><b></b><p><b title=2></b></p>", css), "[1][z][z][2]");
}

#[test]
fn pseudo_content_invalid() {
    for bad in [
        "a", "'a', 'b'", "'a' none", "none 'a'", "5", "'a' b", "attr()", "attr(5)", "attr('data-x')", "attr(*|data-x)",
        "foo(a)", "contents", "counter()", "counter(a, '.')", "counters(a)", "'a' / none", "'a' /", "/ 'a'", "'a' / 'b' / 'c'",
        "none / 'a'", "'a' / open-quote", "red", "",
    ] {
        assert_eq!(before(bad).as_deref(), Some("F"), "{bad}");
    }
}

/// Text for screen readers, and what has no picture or number here yet.
#[test]
fn pseudo_content_that_shows_nothing() {
    for (value, want) in [
        ("'a' / 'b'", "a"), ("'a' / 'b' attr(data-x)", "a"), ("'a' / counter(x)", "a"), ("'a' counter(x) 'b'", "ab"),
        ("counter(x, decimal)", ""), ("counters(x, '.')", ""), ("counters(x, '.', decimal)", ""), ("url(x.png)", ""),
        ("url('x.png') 'a'", "a"), ("linear-gradient(red, blue)", ""), ("image-set('a.png' 1x)", ""),
    ] {
        assert_eq!(before(value).as_deref(), Some(want), "{value}");
    }
}

#[test]
fn pseudo_inherits_and_overrides_color() {
    let of = |css: &str| {
        let (doc, t) = style("<p style='color: red; width: 5px; font-size: 20px'>x</p>", css);
        t.computed(doc.first_child(find(&doc, "p")).unwrap()).clone()
    };
    let s = of("p::before { content: \"x\"; margin-left: 2em; font-size: 50%; top: 2rem }");
    assert_eq!((s.color, s.width, s.display), (rgb(0xff0000), Length::Auto, Display::Inline));
    assert_eq!((s.font_size, s.margin_left, s.top), (10.0, Length::Px(20.0), Length::Px(32.0)));
    let s = of("p::before { content: \"x\"; color: blue; width: inherit }");
    assert_eq!((s.color, s.width), (rgb(0x0000ff), Length::Px(5.0)));
}

/// The size of `<html>` is the `rem` of its own boxes, too.
#[test]
fn boxes_of_the_root() {
    let css = "html { font-size: 20px } html::before { content: \"a\"; width: 2rem; height: 1em } body::after { content: \"b\" }";
    let (doc, t) = style("<p>x</p>", css);
    assert_eq!(text(&doc, doc.root()), "[a]x[b]");
    let first = doc.first_child(find(&doc, "html")).unwrap();
    assert_eq!((t.computed(first).width, t.computed(first).height), (Length::Px(40.0), Length::Px(20.0)));
}

#[test]
fn pseudo_specificity_class_beats_tag() {
    let of = |css: &str| page("<p class=c id=i></p>", css);
    assert_eq!(of(".c::before { content: \"b\" } p::before { content: \"a\" }"), "[b]");
    assert_eq!(of("p::before { content: \"a\" } p::before { content: \"b\" }"), "[b]");
    assert_eq!(of("p::before { content: \"a\" !important } #i::before { content: \"b\" }"), "[a]");
    assert_eq!(of("#i::before { content: \"a\" !important } .c::before { content: \"b\" !important }"), "[a]");
    assert_eq!(of("#i::before { content: \"a\"; content: none } .c::before { content: \"b\" }"), "");
    assert_eq!(of("p::before { content: \"a\" !important; content: none }"), "[a]");
    // The box and its text can come from two rules, and a list styles more than one thing.
    assert_eq!(of("#i, p::before, p::after { content: \"a\" } .c::after { color: red }"), "[a][a]");
    assert_eq!(of("*, ::before, *::after { box-sizing: border-box } p::before { content: \"a\" }"), "[a]");
}

#[test]
fn pseudo_selectors() {
    let html = "<ul><li>1<li>2<li>3</ul>";
    assert_eq!(page(html, "li + li::before { content: \"/\" }"), "1[/]2[/]3");
    assert_eq!(page(html, "li:not(:last-child)::after { content: \",\" }"), "1[,]2[,]3");
    assert_eq!(page(html, "li:hover::before { content: \"/\" } li::before:hover { content: \"/\" }"), "123");
    assert_eq!(page(html, "ul::before::marker, li::first-letter { content: \"/\" }"), "123");
    // The boxes are not there for a selector.
    let css = "li::before { content: \"/\" } li:empty::after { content: \"e\" } ::before + ::after { content: \"n\" }";
    assert_eq!(page("<ul><li></ul>", css), "[/][e]");
}

#[test]
fn elements_without_boxes() {
    let css = "body *::before { content: \"b\" }";
    for tag in ["img", "br", "wbr", "input", "input type=text", "input type=submit", "select", "textarea", "iframe", "video", "canvas"] {
        // What a control shows is there.
        assert!(!page(&format!("<{tag}>"), css).contains("[b]"), "{tag}");
    }
    for tag in ["input type=checkbox", "input type=RADIO", "hr", "button", "details", "summary", "fieldset", "x-foo"] {
        assert_eq!(page(&format!("<{tag}>"), css), "[b]", "{tag}");
    }
}

#[test]
fn no_boxes_where_nothing_shows() {
    // Not in `<b>` and what is in it, and it opens no quote.
    let css = "body *::before { content: open-quote \"b\" } .n { display: none }";
    assert_eq!(page("<b class=n><i>x</i></b><u hidden></u><s></s>", css), "x[\u{201c}b]");
    // `<html>` and `<body>` have one.
    let html = "<head><title>x</title></head><body><script></script><template><b></b></template>";
    assert_eq!(boxes(&style(html, "*::before { content: \"b\" }").0), 2);
    assert_eq!(page("<b></b>", "b::before { content: \"x\"; display: none }"), "");
}

#[test]
fn q_before_after_use_quotes() {
    assert_eq!(page("a <q>b <q>c <q>d</q></q></q> <q>e</q>", ""),
        "a [\u{201c}]b [\u{2018}]c [\u{2018}]d[\u{2019}][\u{2019}][\u{201d}] [\u{201c}]e[\u{201d}]");
    // Of resets.
    assert_eq!(page("<q>b</q>", "q:before, q:after { content: ''; content: none }"), "b");
    assert_eq!(page("<q>b</q>", "q:before, q:after { content: '' }"), "[]b[]");
    // A page wins over the browser, whatever the specificity.
    assert_eq!(page("<q>b</q>", "::before, ::after { content: none }"), "b");
}

#[test]
fn quotes_among_strings() {
    assert_eq!(before("Open-Quote \"P\" close-quote").as_deref(), Some("\u{201c}P\u{201d}"));
    assert_eq!(before("close-quote \"B\" close-quote open-quote").as_deref(), Some("B\u{201c}"));
    // Without a box they do not count.
    let css = "i::before { content: open-quote attr(title, 5) } b::before { content: open-quote }";
    assert_eq!(page("<i></i><b></b>", css), "[\u{201c}]");
    assert_eq!(before("no-open-quote open-quote no-close-quote close-quote").as_deref(), Some("\u{2018}\u{201d}"));
}

/// The boxes of siblings that share a style have the text of their own element.
#[test]
fn siblings_share_styles_but_not_texts() {
    let html = "<b data-x=1></b><b data-x=2></b><b></b><b type=checkbox></b><input type=checkbox><input>";
    let (doc, t) = style(html, "b::before, input::before { content: attr(data-x) open-quote }");
    let quote = "\u{2018}";
    assert_eq!(text(&doc, find(&doc, "body")), format!("[1\u{201c}][2{quote}][{quote}][{quote}][{quote}][\u{200b}]"));
    let all: Vec<&ComputedStyle> = (0..doc.len()).map(NodeId::from_index)
        .filter(|n| doc.tag_name(*n) == Some("::before")).map(|n| t.computed(n)).collect();
    assert_eq!(all.len(), 5);
    assert!(all[..4].iter().all(|s| std::ptr::eq(*s, all[0])));
}

/// Only its place tells the second from the first.
#[test]
fn equal_siblings_with_other_boxes() {
    assert_eq!(page("<b></b><b></b><b></b>", "b + b::before { content: \"/\" }"), "[/][/]");
    assert_eq!(page("<b></b><b></b><b></b>", "b:nth-child(2)::after { content: \"/\" }"), "[/]");
    assert_eq!(page("<b></b><b title=x></b><b></b>", "[title]::after { content: \"/\" }"), "[/]");
}

#[test]
fn clearfix() {
    let (doc, t) = style("<div>x</div>", "div:after { content: \"\"; display: table; clear: both }");
    let last = doc.last_child(find(&doc, "div")).unwrap();
    assert_eq!((t.computed(last).display, t.computed(last).clear), (Display::Table, Clear::Both));
}

#[test]
fn a_flex_container_has_no_atomic_inlines() {
    let css = "div { display: flex; text-decoration: underline } ::before { content: \"x\"; display: inline-block }";
    let (doc, t) = style("<div></div>", css);
    let first = doc.first_child(find(&doc, "div")).unwrap();
    assert!(t.computed(first).decorations.is_some());
}

/// The reset that nearly all pages have makes no box and no style.
#[test]
fn a_reset_costs_nothing() {
    let (doc, _) = style(&"<b><i></i></b>".repeat(1000), "*, *::before, *::after { box-sizing: border-box; margin: 0 }");
    assert_eq!(boxes(&doc), 0);
}

#[test]
fn long_texts_are_cut() {
    let long = "x".repeat(70_000);
    let (doc, _) = style(&format!("<p title='{long}'></p>"), "p::before { content: 'a' attr(title); } p::after { content: 'b' }");
    assert_eq!(text(&doc, find(&doc, "p")).len(), 64 * 1024 + "[][b]".len());
    // All of them together.
    let html = format!("<div>{}</div>", format!("<p title='{long}'></p>").repeat(300));
    let (doc, _) = style(&html, "p::before { content: attr(title) }");
    let bytes: usize = (0..doc.len()).map(|i| match doc.kind(NodeId::from_index(i)) {
        NodeKind::Text(t) => t.len(),
        _ => 0,
    }).sum();
    assert_eq!((bytes, boxes(&doc)), (4 * 1024 * 1024, 300));
}

#[test]
fn many_boxes_and_parts() {
    let css = format!("b::before {{ content: {} }} i::after {{ content: attr(title) }}", "'' ".repeat(50_000));
    let (doc, _) = style(&"<b></b><i></i>".repeat(20_000), &css);
    assert_eq!(boxes(&doc), 40_000);
    let css = format!("b::before {{ content: {} attr(b, 5) }}", "attr(a, 5) ".repeat(50_000));
    style(&"<b a></b>".repeat(20_000), &css);
}
