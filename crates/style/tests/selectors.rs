//! Selectors on whole pages. What they match was compared with Chrome 159.

use starfish_css::parse_stylesheet;
use starfish_dom::{Document, NodeId};
use starfish_html::parse;
use starfish_style::*;

/// The ids of the elements that `selector` matches, in document order.
fn hits(html: &str, selector: &str) -> String {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let t = style_tree(&doc, &[parse_stylesheet(&format!("{selector} {{ width: 7px }}"))]);
    let hit = |n: &NodeId| t.get(*n).is_some_and(|s| s.width == Length::Px(7.0));
    let nodes = (0..doc.len()).map(NodeId::from_index).filter(hit);
    let ids: Vec<&str> = nodes.map(|n| doc.get_attribute(n, "id").unwrap_or("-")).collect();
    ids.join(" ")
}

fn check(html: &str, cases: &[(&str, &str)]) {
    for (selector, want) in cases {
        assert_eq!(hits(html, selector), *want, "{selector}");
    }
}

fn by_id(doc: &Document, t: &StyledTree, id: &str) -> ComputedStyle {
    let node = (0..doc.len()).map(NodeId::from_index).find(|n| doc.get_attribute(*n, "id") == Some(id));
    t.computed(node.unwrap_or_else(|| panic!("no #{id}"))).clone()
}

fn styled(html: &str, css: &str, id: &str) -> ComputedStyle {
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let t = style_tree(&doc, &[parse_stylesheet(css)]);
    by_id(&doc, &t, id)
}

fn rgb(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgba { r, g, b, a: 255 }
}

#[test]
fn of_type_and_last_pseudos() {
    let html = "<div><p id=p1>a</p><span id=s1>b</span><p id=p2>c</p></div>";
    check(html, &[
        ("p:last-of-type", "p2"), ("p:first-of-type", "p1"), ("span:only-of-type", "s1"), ("p:nth-last-child(1)", "p2"),
        ("p:last-child", "p2"), ("p:first-child", "p1"), ("p:only-of-type", ""), ("p:nth-of-type(2)", "p2"),
        ("div :nth-last-of-type(2)", "p1"), ("p:nth-child(2)", ""), ("div :nth-child(2)", "s1"),
    ]);
}

#[test]
fn a_and_b_of_nth() {
    let html = "<ul>x<!-- --><li id=1>a<li id=2>b<li id=3>c<li id=4>d<li id=5>e<li id=6>f</ul>";
    for (raw, want) in [
        ("odd", "1 3 5"), ("even", "2 4 6"), ("3", "3"), ("0", ""), ("-1", ""), ("n", "1 2 3 4 5 6"), ("2n+4", "4 6"),
        ("-n+3", "1 2 3"), ("-2n+5", "1 3 5"), ("n+5", "5 6"), ("3n-1", "2 5"), ("0n+2", "2"), ("-n", ""),
        ("-3n - 1", ""), ("99999999999n+2", "2"), ("-99999999999n+99999999999", ""), ("n-99999999999", "1 2 3 4 5 6"),
    ] {
        assert_eq!(hits(html, &format!("li:nth-child({raw})")), want, "{raw}");
    }
    check(html, &[("li:nth-last-child(2n)", "1 3 5"), ("li:nth-last-child(-n+2)", "5 6")]);
}

/// They are siblings of nothing, but the first of them, as in Chrome.
#[test]
fn the_root_has_a_place() {
    let html = "<!-- a --><html id=h><body id=b>";
    check(html, &[
        (":root", "h"), (":root:first-child", "h"), (":root:only-child", "h"), (":root:nth-last-of-type(1)", "h"),
        (":root > body", "b"), ("body:root", ""), (":not(:root):last-child", "b"), ("* + :root", ""),
        ("html:nth-child(2)", ""), (":scope", "h"),
    ]);
}

#[test]
fn next_and_later_siblings() {
    let html = "<div id=d><i id=p></i>text<b id=q></b><!-- --><b id=r></b><i id=s><b id=t></b></i><b id=u></b></div>";
    check(html, &[
        ("i + b", "q u"), ("i ~ b", "q r u"), ("b + b", "r"), ("b + b + i", "s"), ("b ~ b", "r u"), ("i ~ i b", "t"),
        ("#r ~ b", "u"), ("i + b + b ~ b", "u"), ("#p ~ #q ~ #r + i > b", "t"), ("b ~ #p", ""), ("#t ~ #u", ""),
        ("#t + #u", ""), ("div > i ~ i + *", "u"), ("i:not(#p) + b", "u"), ("head + body #u", "u"),
    ]);
}

/// The last of them has a style of its own, though nothing in its tag says so.
#[test]
fn empty_cells_and_twins() {
    let html = "<table><tr><td id=1></td><td id=2>x</td><td id=3></td><td id=4> </td><td id=5><!-- --></td><td id=6><b></b></td>";
    check(html, &[("td:empty", "1 3 5"), ("td:not(:empty)", "2 4 6"), ("td:is(:empty)", "1 3 5")]);
}

#[test]
fn values_of_attributes() {
    let html = "<b id=1 t='en'></b><b id=2 t='en-US'></b><b id=3 t='x EN\ty'></b><b id=4 t=''></b><b id=5 T=enx></b>";
    check(html, &[
        ("[t]", "1 2 3 4 5"), ("[t=en]", "1"), ("[t=EN]", ""), ("[t=EN i]", "1"), ("[t~=EN]", "3"), ("[t~=y]", "3"),
        ("[t~='x EN']", ""), ("[t~='']", ""), ("[t|=en]", "1 2"), ("[t|='']", "4"), ("[t^=en]", "1 2 5"), ("[t^='']", ""),
        ("[t$=S]", "2"), ("[t$='']", ""), ("[t$=longer-than-all-of-them]", ""), ("[t*=n]", "1 2 5"), ("[t*='']", ""),
        ("[t*=N i]", "1 2 3 5"), ("[t='']", "4"), ("[T=enx]", "5"), ("*|*[*|t=en]", "1"), ("|b[t]", ""),
        ("[t][t^=e][t$=x]", "5"), ("b:not([t*=n])", "3 4"),
        // Each is found by the value alone, so the rest must count too.
        ("i[t=en]", ""), ("b[t=en]:last-child", ""), ("b[t=enx][t^=e]", "5"), ("[t=en][t=enx]", ""),
    ]);
    // The first of two attributes with a name counts, and the order of the others does not.
    check("<b id=1 t=a t=b></b><b u=1 t=a id=2></b>", &[("[t=a]", "1 2"), ("[t=b]", ""), ("[u][t]", "2")]);
}

/// It took seconds until the rules were found by the value.
#[test]
fn many_values() {
    let css: String = (0..20_000).map(|i| format!("b[title=x{i}],[title=x{i}] {{ width: {i}px }}")).collect();
    let html: String = (0..20_000).map(|i| format!("<b title=x{i}></b>")).collect();
    let doc = parse(&format!("<!DOCTYPE html>{html}"));
    let t = style_tree(&doc, &[parse_stylesheet(&css)]);
    let widths = (0..doc.len()).filter_map(|i| t.get(NodeId::from_index(i))).map(|s| s.width).filter(|w| *w != Length::Auto);
    assert!(widths.eq((0..20_000).map(|i| Length::Px(i as f32))));
}

/// Which values have no case depends on the name of the attribute, not on the element.
#[test]
fn attr_case_sensitive_flag() {
    let html = "<p id=a data-x=A type=T>x</p><p id=b data-x=a type=t>y</p>";
    check(html, &[
        ("[data-x=A s]", "a"), ("[data-x=A]", "a"), ("[data-x=A i]", "a b"), ("p[type=T]", "a b"), ("[type=T s]", "a"),
        ("[type='t']", "a b"),
    ]);
}

/// An attribute that only `:is()` or `:not()` names must count when a sibling's style is taken over.
#[test]
fn is_attr_keys_the_cache() {
    let html = "<p id=1 class=x data-x>has</p><p id=2 class=x>none</p><p id=3 class=x data-x>has</p>";
    check(html, &[("p:is([data-x])", "1 3"), ("p:not([data-x])", "2"),
        ("p:not(.y .x)", "1 2 3"), ("p:not(.y .x, [data-x])", "2"), ("p:not(:not(:where([data-x])))", "1 3")]);
}

#[test]
fn where_zero_specificity_loses() {
    let html = "<div id=id class=cls>x</div>";
    let color = |css: &str| styled(html, css, "id").color;
    assert_eq!(color(".cls { color: blue } :where(#id) { color: red }"), rgb(0x0000ff));
    assert_eq!(color("div { color: blue } :where(#id) { color: red }"), rgb(0x0000ff));
    assert_eq!(color(":is(#id, p) { color: red } .cls { color: blue }"), rgb(0xff0000));
    assert_eq!(color("div:not(#x) { color: red } .cls { color: blue }"), rgb(0xff0000));
    // The strongest of the list, though another matches.
    assert_eq!(color(":is(div, #x) { color: red } .cls { color: blue }"), rgb(0xff0000));
}

#[test]
fn states_that_never_are() {
    let html = "<a id=l href=x>x</a><b id=b href=x></b><link href=x>";
    check(html, &[
        ("a:hover, b", "b"), ("a:not(:hover)", "l"), ("b:is(:focus, #b)", "b"), ("a:hover + b", ""), ("a:visited", ""), (":link", "l"),
        ("b::before", ""), ("b::selection, b", "b"), ("a:foo, b", ""), (":is(a:foo, b)", "b"), ("body :defined", "l b -"),
    ]);
}

/// Pages tell by it whether a label may float above the field.
#[test]
fn placeholders_that_show() {
    let shown = |html: &str| hits(html, ":placeholder-shown") == "x";
    for attrs in [
        "", "type=text", "type=SEARCH", "type=url", "type=tel", "type=email", "type=password", "type=number", "type=foo",
        "value", "value='&#10;'", "type=number value=abc", "type=number value=' 5'", "type=number value=inf",
        "type=email value=' '", "disabled readonly",
    ] {
        assert!(shown(&format!("<input id=x placeholder=' ' {attrs}>")), "{attrs}");
    }
    for attrs in [
        "value=a", "value=' '", "type=number value=5", "type=number value=-1.5e3", "type=tel value=' '", "type=url value=a", "type=date",
        "type=time", "type=month", "type=week", "type=datetime-local", "type=range", "type=color", "type=checkbox",
        "type=radio", "type=file", "type=hidden", "type=submit", "type=image", "type=reset", "type=button",
    ] {
        assert!(!shown(&format!("<input id=x placeholder=a {attrs}>")), "{attrs}");
    }
    assert!(shown("<input id=x placeholder>"));
    let html = "<textarea id=a placeholder=x></textarea><textarea id=b placeholder=x value=a>\n</textarea>\
        <textarea id=c placeholder=x> </textarea><textarea id=d></textarea><input id=e><b id=f placeholder=x></b>\
        <select id=g placeholder=x></select>";
    check(html, &[(":placeholder-shown", "a b"), ("[id]:not(:placeholder-shown)", "c d e f g")]);
    // Siblings that only their values tell apart.
    let twins = "<input placeholder=x value=a><input placeholder=x>";
    assert_eq!(hits(twins, "input:not(:placeholder-shown)"), "-");
}

#[test]
fn states_of_controls() {
    let html = "<input id=1><input id=2 disabled><input id=3 type=CheckBox checked><input id=4 type=radio>\
        <input id=5 checked><fieldset id=f disabled><legend id=l><input id=6></legend><legend><input id=7></legend>\
        <div><button id=8></button><fieldset id=g><legend><input id=9></legend></fieldset></div></fieldset>\
        <select id=s><optgroup id=o disabled><option id=10 selected><option id=11></optgroup><option id=12 disabled>\
        <option id=13></select><textarea id=t></textarea><a id=a href=x disabled></a>";
    check(html, &[
        (":checked", "3 10"), (":disabled", "2 f 7 8 g 9 o 10 11 12"), (":enabled", "1 3 4 5 6 s 13 t"),
        ("input:not(:disabled)", "1 3 4 5 6"),
    ]);
    // The first <legend> of a <fieldset> in one that is not disabled.
    check("<fieldset><fieldset disabled><b></b><legend><i><input id=1></i></legend><input id=2></fieldset><input id=3>",
        &[(":enabled[id]", "1 3"), (":disabled[id]", "2")]);
}

#[test]
fn links_against_author_rules() {
    let (blue, red) = (rgb(0x0000ee), rgb(0xff0000));
    let html = "<div id=d><a id=l href=x>x</a><a id=n>y</a><area id=a href=x></div>";
    let color = |css: &str, id: &str| styled(html, css, id).color;
    assert_eq!((color("", "l"), color("", "n"), color("", "a")), (blue, rgb(0), rgb(0)));
    let line = |id: &str| styled(html, "", id).text_decoration_line;
    assert_eq!((line("l"), line("n")), (TextDecorationLine::UNDERLINE, TextDecorationLine::NONE));
    // Any rule of the author is stronger, whatever its specificity.
    assert_eq!(color("* { color: red }", "l"), red);
    assert_eq!(color(":where(a) { color: red }", "l"), red);
    assert_eq!(color("a { color: inherit } div { color: red }", "l"), red);
    // What the link inherits is not.
    assert_eq!((color("div { color: red }", "l"), color("div { color: red }", "n")), (blue, red));
    assert_eq!(color("a:link { color: red } a { color: blue }", "l"), red);
    assert_eq!((color(":link { color: red }", "a"), color(":visited { color: red }", "l")), (red, blue));
}

#[test]
fn hidden_and_dialog() {
    let display = |html: &str, css: &str| styled(html, css, "x").display;
    assert_eq!(display("<p id=x hidden>", ""), Display::None);
    assert_eq!(display("<p id=x hidden=false>", ""), Display::None);
    // Any rule of the author shows it.
    assert_eq!(display("<p id=x hidden>", "p { display: block }"), Display::Block);
    assert_eq!(display("<dialog id=x>", ""), Display::None);
    assert_eq!(display("<dialog id=x open hidden>", ""), Display::None);
    let open = styled("<body style='color: red'><dialog id=x open>", "", "x");
    assert_eq!((open.display, open.position, open.color), (Display::Block, Position::Absolute, rgb(0)));
    assert_eq!((open.padding_left, open.border_left_width), (Length::Px(16.0), 3.0));
}

/// Each of these took minutes if a selector counted siblings for each element.
#[test]
fn many_siblings() {
    let html = "<b></b><i></i>".repeat(50_000);
    for (selector, want) in [
        ("b:nth-last-of-type(2n+1)", 25_000), (":nth-child(3n) ~ i", 49_999), ("b ~ i ~ b", 49_999), ("i + b", 49_999),
        ("body :nth-last-child(-n + 7)", 7),
    ] {
        let list = hits(&html, selector);
        assert_eq!(list.split(' ').count(), want, "{selector}");
    }
}

/// A <legend> is looked for once, and so are the comments in an element, whatever asks for them.
#[test]
fn many_controls_and_comments() {
    let html = format!("<fieldset disabled>{}</fieldset>", "<legend><input></legend>".repeat(50_000));
    assert_eq!(hits(&html, ":disabled").split(' ').count(), 50_000);
    let html = format!("<b id=1>{}</b>", "<!-- -->".repeat(50_000));
    assert_eq!(hits(&html, &format!("{}b:empty", "b:empty,".repeat(20_000))), "1");
}

#[test]
fn hostile_functions() {
    let not = |n: usize| format!("{}b{}", ":not(".repeat(n), ")".repeat(n));
    check("<b id=1></b><i id=2></i>", &[(&format!("[id]{}", not(8)), "1"), (&format!("[id]{}", not(7)), "2"), (&not(10_000), "")]);
    // The length of a list counts for each element, but not the lists in it for each other.
    let list = (0..2000).map(|i| format!(":is(:not(.c{i}), b)")).collect::<String>();
    // <html>, <head> and <body> are in it too.
    let html = "<b class='c1 c2'></b><i class=c5></i>".repeat(500);
    assert_eq!(hits(&html, &list).split(' ').count(), 503);
}
