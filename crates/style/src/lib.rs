// Ported from starfish-rs crates/style/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Style resolution: one typed [`ComputedStyle`] per element of a [`Document`],
//! after selector matching, the cascade and inheritance.

mod cascade;
mod computed;
mod controls;
mod effects;
mod generate;
mod grid;
mod hints;
mod matching;
mod properties;
mod svg;
mod ua;
mod values;
mod vars;

use std::rc::Rc;

use starfish_css::{Media, PseudoElement, Specificity, Stylesheet, parse_declarations};
use starfish_dom::{Document, Mode};

pub use computed::{
    AlignItems, AlignSelf, BorderStyle, BoxShadow, BoxSizing, Clear, ComputedStyle, Control, Decoration, Display,
    FlexDirection, FlexWrap, Float, FontSizeKind, FontWeight, GradientLine, GradientStop, JustifyContent, Length,
    LineHeight, LinearGradient, ListStyleType, Overflow, OverflowWrap, Position, TextAlign, TextDecorationLine,
    TextTransform, VerticalAlign, WhiteSpace, WordBreak,
};
pub use grid::{Areas, AutoRepeat, Breadth, GridLine, GridStyle, MAX_LINE, TrackList, TrackSize};
pub use hints::{integer, svg_coordinate, svg_length};
pub use matching::matches;
pub use starfish_css::Rgba;
pub use starfish_dom::NodeId;
pub use svg::{LineCap, LineJoin, Matrix, SvgPaint, SvgStyle, multiply, sin_cos, svg_number};
pub use vars::CustomProps;

use cascade::{Origin, OwnDecls, cascade, place_rules};
use generate::{Contents, Generated, Item, Texts, generate, has_content, triangle};
use matching::{Matcher, Subject};
use properties::FontFamilies;
use values::Units;
use vars::VarCache;

/// The computed style of each element, indexed by `NodeId::index()`.
#[derive(Debug, Default)]
pub struct StyledTree {
    /// Shared by equal siblings. A node that is no element takes only the empty slot.
    styles: Vec<Option<Rc<ComputedStyle>>>,
}

impl StyledTree {
    /// Panics if `id` has no style, which means it is not an element of the document.
    pub fn computed(&self, id: NodeId) -> &ComputedStyle {
        self.get(id).expect("node has no computed style")
    }

    pub fn get(&self, id: NodeId) -> Option<&ComputedStyle> {
        self.styles.get(id.index())?.as_deref()
    }
}

/// Cascades every element against the UA sheet and `author_sheets`, in the given order. `media` is the
/// viewport. Puts the boxes of `::before` and `::after` into `doc`, as elements of these names, and those of what
/// form controls show. Infallible.
pub fn style_page(doc: &mut Document, author_sheets: &[Stylesheet], media: &Media) -> StyledTree {
    let (mut tree, made) = cascade_tree(doc, author_sheets, media, true);
    generate(doc, made, &mut tree.styles);
    controls::make_controls(doc, &mut tree.styles);
    tree
}

/// [`style_page`] for tests: with the default viewport, and no generated content.
pub fn style_tree(doc: &Document, author_sheets: &[Stylesheet]) -> StyledTree {
    cascade_tree(doc, author_sheets, &Media::default(), true).0
}

/// The style and the content of a `::before` or `::after`, `None` if it has no box.
type PseudoBox = Option<(Rc<ComputedStyle>, Rc<Vec<Item>>)>;

/// An element that is not left yet.
struct Open<'a> {
    node: NodeId,
    subject: Subject<'a>,
    before: PseudoBox,
    after: PseudoBox,
    /// It or an element around it has no box.
    hidden: bool,
}

/// Adds the text of the box `of` to `made`.
fn make(made: &mut Vec<Generated>, texts: &mut Texts, doc: &Document, open: &Open, first: bool) {
    let of = if first { &open.before } else { &open.after };
    if let Some((style, items)) = of
        && !open.hidden
        && has_content(doc, open.node)
        && let Some(text) = texts.text(items, doc, open.node)
    {
        let name = if first { "::before" } else { "::after" };
        made.push(Generated { of: open.node, name, text, style: Rc::clone(style) });
    }
}

/// `share` is whether siblings can share a style, which must make no difference but for time and memory.
fn cascade_tree(
    doc: &Document,
    author_sheets: &[Stylesheet],
    media: &Media,
    share: bool,
) -> (StyledTree, Vec<Generated>) {
    let quirks = doc.mode == Mode::Quirks;
    let ua = ua::ua_stylesheet(quirks);
    let mut sheets: Vec<(Origin, &Stylesheet)> = vec![(Origin::UserAgent, &ua)];
    for s in author_sheets {
        sheets.push((Origin::Author, s));
    }

    let mut styles: Vec<Option<Rc<ComputedStyle>>> = Vec::with_capacity(doc.len());
    styles.resize(doc.len(), None);
    let mut tree = StyledTree { styles };
    let initial = ComputedStyle::initial();
    let mut root_font_size = initial.font_size;
    let mut body_color = initial.color;
    let mut link_color = None;

    let (mut families, mut vars) = (FontFamilies::new(), VarCache::default());
    let rules = place_rules(&sheets);
    let mut contents = Contents::new(&rules, ua.rules.len());
    let (mut made, mut texts) = (Vec::new(), Texts::default());
    let mut matcher = Matcher::new(quirks);
    for (i, placed) in rules.iter().enumerate() {
        for selector in &placed.rule.selectors {
            matcher.add(i, selector);
        }
    }
    // The previous element and its ancestors: those that `matcher` has entered.
    let mut path: Vec<Open> = Vec::new();

    // Pre-order, so a parent's style is there before its children need it. A loop, because `Document`
    // itself puts no limit on nesting.
    let mut next = doc.first_child(doc.root());
    while let Some(node) = next {
        if doc.tag_name(node).is_some() {
            // The last one left is the previous sibling.
            let mut left: Option<Open> = None;
            while let Some(open) = path.pop_if(|open: &mut Open| Some(open.node) != doc.parent(node)) {
                make(&mut made, &mut texts, doc, &open, false);
                matcher.leave();
                left = Some(open);
            }
            matcher.visit(doc, node);
            let subject = matcher.subject(doc, node);
            let twin = left.filter(|_| share);
            // Nothing but the parent, the subject and the siblings before and after decides which rules
            // match. If no selector asks for siblings, equal subjects need no look at the rules.
            let equal = twin.as_ref().is_some_and(|t| t.subject == subject) && !matcher.tells_siblings_apart();
            let (hits, marks) = match if equal { matcher.take_previous() } else { None } {
                Some(marks) => (None, marks),
                None => {
                    let hits = matcher.hits(doc, node, &subject);
                    let marks = matcher.marks(&hits);
                    (Some(hits), marks)
                }
            };
            // The same rules, own declarations and parent make the same style.
            let twin = twin.filter(|t| {
                hits.is_none() || (subject.declares_like(&t.subject) && matcher.previous() == Some(&marks))
            });
            let same = twin.and_then(|t| Some((tree.styles[t.node.index()].clone()?, t.before, t.after)));
            let subject_tag = subject.tag;
            let is_root = subject_tag == "html";
            let (style, before, after) = match same {
                Some(same) => same,
                None => {
                    let hits = hits.unwrap_or_default();
                    let parent = doc.parent(node).and_then(|p| tree.get(p)).unwrap_or(&initial);
                    let mut own = hints::own_declarations(&subject);
                    let of_body = match subject.tag {
                        "table" if quirks => {
                            let Rgba { r, g, b, a } = body_color;
                            Some(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"))
                        }
                        "a" if doc.get_attribute(node, "href").is_some() => link_color.clone(),
                        _ => None,
                    };
                    if let Some(color) = of_body {
                        let declarations = parse_declarations(&format!("color: {color}"));
                        // Above the rules of the UA sheet.
                        let specificity = Specificity { a: 1, b: 0, c: 0 };
                        own.push(OwnDecls { origin: Origin::UserAgent, specificity, declarations });
                    }
                    let matched = matcher.matched_rules(&hits, None);
                    let units = Units::new(parent.font_size, root_font_size, media);
                    let mut style = cascade(&rules, &matched, &own, parent, units, quirks, &mut families, &mut vars);
                    // <center> and `align` around a table are not for the text in it (as in Chrome).
                    if doc.tag_name(node) == Some("table") && style.text_align.moves_blocks() {
                        style.text_align = TextAlign::Start;
                    }
                    // Chrome gives an inline control a box with a size too, but lines from outside still go into it.
                    // shortcut: after `all: unset` a child with `display: inherit` is `inline` there, and so is a
                    // check box or a radio button; that needs `appearance`.
                    if style.display == Display::Inline && matches!(subject.tag, "button" | "input" | "select" | "textarea") {
                        style.display = Display::InlineBlock;
                    }
                    if style.list_item {
                        let matched = matcher.matched_rules(&hits, Some(PseudoElement::Marker));
                        style.list_item = !contents.hides_marker(&matched, style.custom.as_ref(), &mut vars);
                    }
                    let style = Rc::new(style);
                    let rem = if is_root { style.font_size } else { root_font_size };
                    // Most pages have rules for `*::before` without `content`, and that must cost little.
                    let any = matcher.any_pseudo_rule(&hits, |rule: usize| contents.has_rule(rule));
                    let mut of = |pseudo: PseudoElement| -> PseudoBox {
                        let matched = matcher.matched_rules(&hits, Some(pseudo));
                        let winner = contents.winner(&matched)?;
                        let units = Units::new(style.font_size, rem, media);
                        let style = cascade(&rules, &matched, &[], &style, units, quirks, &mut families, &mut vars);
                        if style.display == Display::None {
                            return None;
                        }
                        let items = contents.read(winner, style.custom.as_ref(), &mut vars)?;
                        Some((Rc::new(style), items))
                    };
                    let mut boxes = (None, None);
                    if any {
                        boxes = (of(PseudoElement::Before), of(PseudoElement::After));
                    }
                    (style, boxes.0, boxes.1)
                }
            };
            matcher.enter(marks, &subject);
            if is_root {
                root_font_size = style.font_size;
            }
            if subject_tag == "body" {
                body_color = style.color;
                // `vlink` and `alink` are for links that were visited or are clicked on, and there are none.
                link_color = doc.get_attribute(node, "link").and_then(hints::legacy_color);
            }
            let hidden = style.display == Display::None || path.last().is_some_and(|open| open.hidden);
            let open = Open { node, subject, before, after, hidden };
            make(&mut made, &mut texts, doc, &open, true);
            // After that one, to be put before it.
            made.extend(triangle(doc, node, &style).filter(|_| !hidden));
            path.push(open);
            tree.styles[node.index()] = Some(style);
        }
        next = next_in_document(doc, node);
    }
    while let Some(open) = path.pop() {
        make(&mut made, &mut texts, doc, &open, false);
    }
    (tree, made)
}

/// The node after `node` in document order.
fn next_in_document(doc: &Document, node: NodeId) -> Option<NodeId> {
    if let Some(child) = doc.first_child(node) {
        return Some(child);
    }
    let mut n = node;
    loop {
        if let Some(sibling) = doc.next_sibling(n) {
            return Some(sibling);
        }
        n = doc.parent(n)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_css::{AttrOp, Combinator, Compound, Pseudo, SelectorPart, parse_stylesheet};
    use starfish_dom::NodeKind;
    use starfish_html::parse;

    /// Find the first element with the given tag in document order.
    fn find(doc: &Document, tag: &str) -> NodeId {
        find_opt(doc, tag).unwrap_or_else(|| panic!("no <{tag}> found"))
    }

    fn find_opt(doc: &Document, tag: &str) -> Option<NodeId> {
        let mut stack = vec![doc.root()];
        while let Some(n) = stack.pop() {
            if doc.tag_name(n) == Some(tag) {
                return Some(n);
            }
            // push children (reverse for document order isn't required here)
            for c in doc.children(n) {
                stack.push(c);
            }
        }
        None
    }

    /// Find the first element with a given id.
    fn find_id(doc: &Document, id: &str) -> NodeId {
        let mut stack = vec![doc.root()];
        while let Some(n) = stack.pop() {
            if doc.get_attribute(n, "id") == Some(id) {
                return n;
            }
            for c in doc.children(n) {
                stack.push(c);
            }
        }
        panic!("no element with id={id}")
    }

    fn red() -> Rgba {
        Rgba { r: 255, g: 0, b: 0, a: 255 }
    }
    fn blue() -> Rgba {
        Rgba { r: 0, g: 0, b: 255, a: 255 }
    }
    fn green() -> Rgba {
        Rgba { r: 0, g: 128, b: 0, a: 255 }
    }
    fn black() -> Rgba {
        Rgba { r: 0, g: 0, b: 0, a: 255 }
    }

    fn style(html: &str, css: &str) -> (Document, StyledTree) {
        let doc = parse(&format!("<!DOCTYPE html>{html}"));
        let sheet = parse_stylesheet(css);
        let tree = style_tree(&doc, &[sheet]);
        (doc, tree)
    }

    // --- selector matching (exercised end-to-end via the cascade) ---

    #[test]
    fn match_tag() {
        let (doc, t) = style("<p>hi</p>", "p { color: red }");
        assert_eq!(t.computed(find(&doc, "p")).color, red());
    }

    #[test]
    fn match_class() {
        let (doc, t) = style("<p class='x'>hi</p>", ".x { color: red }");
        assert_eq!(t.computed(find(&doc, "p")).color, red());
    }

    #[test]
    fn match_id() {
        let (doc, t) = style("<p id='m'>hi</p>", "#m { color: red }");
        assert_eq!(t.computed(find_id(&doc, "m")).color, red());
    }

    #[test]
    fn match_compound() {
        let (doc, t) = style(
            "<p class='a b' id='m'>hi</p>",
            "p.a.b#m { color: red } p.a.d { color: blue }",
        );
        // p.a.b#m matches; p.a.d does not.
        assert_eq!(t.computed(find(&doc, "p")).color, red());
    }

    #[test]
    fn match_multiclass_subset() {
        let (doc, t) = style("<p class='a b c'>hi</p>", ".a.c { color: red }");
        assert_eq!(t.computed(find(&doc, "p")).color, red());
        let (doc2, t2) = style("<p class='a b c'>hi</p>", ".a.d { color: red }");
        // .a.d does not match → stays initial black.
        assert_eq!(t2.computed(find(&doc2, "p")).color, black());
    }

    #[test]
    fn match_descendant() {
        let (doc, t) = style(
            "<div><section><p>hi</p></section></div>",
            "div p { color: red }",
        );
        assert_eq!(t.computed(find(&doc, "p")).color, red());
    }

    #[test]
    fn no_match_descendant_without_ancestor() {
        let (doc, t) = style("<section><p>hi</p></section>", "div p { color: red }");
        assert_eq!(t.computed(find(&doc, "p")).color, black());
    }

    #[test]
    fn descendant_backtracking() {
        // Selector `x > .b .c`. DOM has two `.b` ancestors of `.c`: the nearest
        // (inner) `.b` is NOT a direct child of `x`, so a greedy matcher that
        // commits to it for the `x > .b` segment would fail. A correct matcher
        // must backtrack to the outer `.b`, which IS `x`'s child → matches.
        let html = "<x><div class='b'><div class='wrap'>\
            <div class='b'><div class='c'>z</div></div>\
            </div></div></x>";
        let (doc, t) = style(html, "x > .b .c { color: red }");
        assert_eq!(t.computed(find_class(&doc, "c")).color, red());
    }

    #[test]
    fn descendant_backtracking_negative() {
        // Same shape as `descendant_backtracking` but the outer `.b` no longer
        // has an `x` parent, so no `.b` ancestor of `.c` is a child of `x`.
        // Even with backtracking, the selector must NOT match.
        let html = "<div class='b'><div class='wrap'>\
            <div class='b'><div class='c'>z</div></div>\
            </div></div>";
        let (doc, t) = style(html, "x > .b .c { color: red }");
        assert_eq!(t.computed(find_class(&doc, "c")).color, black());
    }

    fn find_class(doc: &Document, cls: &str) -> NodeId {
        let mut stack = vec![doc.root()];
        while let Some(n) = stack.pop() {
            if let Some(c) = doc.get_attribute(n, "class") {
                if c.split_ascii_whitespace().any(|x| x == cls) {
                    return n;
                }
            }
            for c in doc.children(n) {
                stack.push(c);
            }
        }
        panic!("no .{cls}")
    }

    #[test]
    fn child_combinator() {
        // div > p matches direct child only.
        let (doc, t) = style(
            "<div><p id='direct'>a</p><section><p id='grand'>b</p></section></div>",
            "div > p { color: red }",
        );
        assert_eq!(t.computed(find_id(&doc, "direct")).color, red());
        assert_eq!(t.computed(find_id(&doc, "grand")).color, black());
    }

    #[test]
    fn rule_max_specificity_over_selectors() {
        // A rule with selectors `p` and `p.win` — its specificity for a matching
        // .win element is the max, so it beats a competing lower-spec rule that
        // comes later in source order.
        let (doc, t) = style(
            "<p class='win'>x</p>",
            "p, p.win { color: red } p { color: blue }",
        );
        // first rule (max spec 0,1,1) beats later plain `p` (0,0,1).
        assert_eq!(t.computed(find(&doc, "p")).color, red());
    }

    // --- cascade ---

    #[test]
    fn source_order_tiebreak() {
        let (doc, t) = style("<p>x</p>", "p { color: red } p { color: blue }");
        assert_eq!(t.computed(find(&doc, "p")).color, blue());
    }

    #[test]
    fn specificity_beats_order() {
        let (doc, t) = style(
            "<p id='m' class='c'>x</p>",
            "#m { color: red } .c { color: blue } p { color: green }",
        );
        // #id (1,0,0) wins regardless of order.
        assert_eq!(t.computed(find_id(&doc, "m")).color, red());
    }

    #[test]
    fn important_beats_higher_specificity() {
        let (doc, t) = style(
            "<p id='m' class='c'>x</p>",
            "#m { color: red } .c { color: blue !important }",
        );
        assert_eq!(t.computed(find_id(&doc, "m")).color, blue());
    }

    #[test]
    fn explicit_border_color_not_clobbered_by_current_color() {
        // color and border-color differ; the currentColor fallback must NOT
        // overwrite the explicitly-set border-color.
        let (doc, t) = style(
            "<p>x</p>",
            "p { color: red; border-color: blue }",
        );
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.color, red());
        assert_eq!(p.border_color, [blue(); 4]);
    }

    #[test]
    fn author_overrides_ua_display() {
        let (doc, t) = style("<div>x</div>", "div { display: inline }");
        assert_eq!(t.computed(find(&doc, "div")).display, Display::Inline);
    }

    // --- inheritance ---

    #[test]
    fn color_inherits() {
        let (doc, t) = style(
            "<body><div><span>hi</span></div></body>",
            "body { color: red }",
        );
        assert_eq!(t.computed(find(&doc, "span")).color, red());
    }

    #[test]
    fn background_not_inherited() {
        let (doc, t) = style(
            "<body><span>hi</span></body>",
            "body { background-color: red }",
        );
        let transparent = Rgba { r: 0, g: 0, b: 0, a: 0 };
        assert_eq!(t.computed(find(&doc, "span")).background_color, transparent);
    }

    #[test]
    fn font_size_inherits_and_em_resolves() {
        let (doc, t) = style(
            "<div><p>hi</p></div>",
            "div { font-size: 20px } p { margin: 2em }",
        );
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.font_size, 20.0);
        // 2em against p's own font-size (20) = 40.
        assert_eq!(p.margin_top, Length::Px(40.0));
    }

    #[test]
    fn font_size_percent_resolves_against_parent() {
        let (doc, t) = style(
            "<div><p>hi</p></div>",
            "div { font-size: 20px } p { font-size: 150% }",
        );
        assert_eq!(t.computed(find(&doc, "p")).font_size, 30.0);
    }

    #[test]
    fn font_size_em_does_not_compound() {
        let (doc, t) = style(
            "<div><p>hi</p></div>",
            "div { font-size: 20px } p { font-size: 30px; font-size: 2em; width: 1em }",
        );
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.font_size, 40.0);
        assert_eq!(p.width, Length::Px(40.0));
    }

    #[test]
    fn font_size_percent_does_not_compound() {
        let (doc, t) = style(
            "<div><p>hi<b>x</b></p></div>",
            "div { font-size: 20px } p { font-size: 30px; font-size: 150% } b { font-size: 50%; width: 1em }",
        );
        assert_eq!(t.computed(find(&doc, "p")).font_size, 30.0);
        assert_eq!(t.computed(find(&doc, "b")).font_size, 15.0);
        assert_eq!(t.computed(find(&doc, "b")).width, Length::Px(15.0));
    }

    #[test]
    fn rem_and_em_differ() {
        // Four font sizes, so that each unit shows which one it uses.
        let (doc, t) = style(
            "<html><body><div><p>hi</p></div></body></html>",
            "html { font-size: 10px } body { font-size: 11px } div { font-size: 20px } \
             p { font-size: 3rem; width: 2rem; height: 2em; padding: 1rem 1em; line-height: 2rem; \
                 border: 1rem solid }",
        );
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.font_size, 30.0);
        assert_eq!([p.width, p.height], [Length::Px(20.0), Length::Px(60.0)]);
        assert_eq!([p.padding_top, p.padding_left], [Length::Px(10.0), Length::Px(30.0)]);
        assert_eq!(p.line_height, LineHeight::Px(20.0));
        assert_eq!(p.border_top_width, 10.0);
    }

    #[test]
    fn root_font_size_is_not_that_of_body() {
        let (doc, t) = style("<body><p>hi</p></body>", "body { font-size: 50px } p { width: 2rem }");
        assert_eq!(t.computed(find(&doc, "p")).width, Length::Px(32.0));
    }

    #[test]
    fn rem_resolves_against_root() {
        let (doc, t) = style(
            "<html><body><p>hi</p></body></html>",
            "html { font-size: 10px } p { width: 3rem }",
        );
        assert_eq!(t.computed(find(&doc, "p")).width, Length::Px(30.0));
    }

    // --- property parsing ---

    #[test]
    fn margin_shorthand_forms() {
        let (doc, t) = style("<p>x</p>", "p { margin: 10px }");
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.margin_top, Length::Px(10.0));
        assert_eq!(p.margin_left, Length::Px(10.0));

        let (doc2, t2) = style("<p>x</p>", "p { margin: 1px 2px }");
        let p2 = t2.computed(find(&doc2, "p"));
        assert_eq!(p2.margin_top, Length::Px(1.0));
        assert_eq!(p2.margin_bottom, Length::Px(1.0));
        assert_eq!(p2.margin_right, Length::Px(2.0));
        assert_eq!(p2.margin_left, Length::Px(2.0));

        let (doc3, t3) = style("<p>x</p>", "p { margin: 1px 2px 3px 4px }");
        let p3 = t3.computed(find(&doc3, "p"));
        assert_eq!(p3.margin_top, Length::Px(1.0));
        assert_eq!(p3.margin_right, Length::Px(2.0));
        assert_eq!(p3.margin_bottom, Length::Px(3.0));
        assert_eq!(p3.margin_left, Length::Px(4.0));
    }

    #[test]
    fn padding_auto_becomes_zero() {
        let (doc, t) = style("<p>x</p>", "p { padding: auto }");
        assert_eq!(t.computed(find(&doc, "p")).padding_top, Length::Px(0.0));
    }

    #[test]
    fn width_percent_auto_zero() {
        let (doc, t) = style("<p>x</p>", "p { width: 50% }");
        assert_eq!(t.computed(find(&doc, "p")).width, Length::Percent(50.0));
        let (doc2, t2) = style("<p>x</p>", "p { width: auto }");
        assert_eq!(t2.computed(find(&doc2, "p")).width, Length::Auto);
        let (doc3, t3) = style("<p>x</p>", "p { height: 0 }");
        assert_eq!(t3.computed(find(&doc3, "p")).height, Length::Px(0.0));
    }

    #[test]
    fn border_shorthand() {
        let (doc, t) = style("<p>x</p>", "p { border: 2px solid red }");
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.border_top_width, 2.0);
        assert_eq!(p.border_left_width, 2.0);
        assert_eq!(p.border_style, [BorderStyle::Solid; 4]);
        assert_eq!(p.border_color, [red(); 4]);
    }

    #[test]
    fn font_weight_values() {
        let (doc, t) = style("<p>x</p>", "p { font-weight: bold }");
        assert_eq!(t.computed(find(&doc, "p")).font_weight, FontWeight(700));
        let (doc2, t2) = style("<p>x</p>", "p { font-weight: 300 }");
        assert_eq!(t2.computed(find(&doc2, "p")).font_weight, FontWeight(300));
    }

    #[test]
    fn line_height_forms() {
        let (doc, t) = style("<p>x</p>", "p { line-height: 1.5 }");
        assert_eq!(t.computed(find(&doc, "p")).line_height, LineHeight::Number(1.5));
        let (doc2, t2) = style("<p>x</p>", "p { line-height: 20px }");
        assert_eq!(t2.computed(find(&doc2, "p")).line_height, LineHeight::Px(20.0));
        let (doc3, t3) = style("<p>x</p>", "p { line-height: normal }");
        assert_eq!(t3.computed(find(&doc3, "p")).line_height, LineHeight::Normal);
    }

    #[test]
    fn font_family_list() {
        let (doc, t) = style(
            "<p>x</p>",
            "p { font-family: \"Helvetica Neue\", Arial, sans-serif }",
        );
        assert_eq!(
            *t.computed(find(&doc, "p")).font_family,
            vec!["Helvetica Neue", "Arial", "sans-serif"]
        );
    }

    #[test]
    fn color_hex_and_transparent_bg() {
        let (doc, t) = style("<p>x</p>", "p { color: #00ff00 }");
        assert_eq!(
            t.computed(find(&doc, "p")).color,
            Rgba { r: 0, g: 255, b: 0, a: 255 }
        );
        let (doc2, t2) = style("<p>x</p>", "p { background-color: transparent }");
        assert_eq!(
            t2.computed(find(&doc2, "p")).background_color,
            Rgba { r: 0, g: 0, b: 0, a: 0 }
        );
    }

    #[test]
    fn unknown_and_bogus_ignored() {
        let (doc, t) = style("<p>x</p>", "p { zoom: 2; width: bogus }");
        // width unchanged from initial Auto; no panic.
        assert_eq!(t.computed(find(&doc, "p")).width, Length::Auto);
    }

    // --- UA sheet + smoke ---

    #[test]
    fn ua_display_defaults() {
        let (doc, t) = style("<div><span>hi</span></div>", "");
        assert_eq!(t.computed(find(&doc, "div")).display, Display::Block);
        assert_eq!(t.computed(find(&doc, "span")).display, Display::Inline);
        // both inherit black + 16px.
        assert_eq!(t.computed(find(&doc, "span")).color, black());
        assert_eq!(t.computed(find(&doc, "span")).font_size, 16.0);
    }

    #[test]
    fn ua_display_of_the_html_standard() {
        let display = |tag: &str| {
            let mut doc = Document::new();
            let el = doc.create_element(tag);
            doc.append_child(doc.root(), el);
            style_tree(&doc, &[]).computed(el).display
        };
        // HTML 15.3, but for tables and what depends on attributes. A list item has no marker yet.
        for tag in [
            "html", "body", "address", "blockquote", "center", "div", "figure", "figcaption", "footer", "form",
            "header", "hr", "legend", "listing", "main", "p", "plaintext", "pre", "search", "xmp", "article",
            "aside", "h1", "h2", "h3", "h4", "h5", "h6", "hgroup", "nav", "section", "dir", "dd", "dl", "dt",
            "menu", "ol", "ul", "li", "fieldset", "details", "summary",
        ] {
            assert_eq!(display(tag), Display::Block, "{tag}");
        }
        for tag in [
            "area", "base", "basefont", "datalist", "head", "link", "meta", "noembed", "noframes", "param", "rp",
            "script", "style", "template", "title", "dialog",
        ] {
            assert_eq!(display(tag), Display::None, "{tag}");
        }
        for tag in ["span", "noscript", "ruby", "unknown"] {
            assert_eq!(display(tag), Display::Inline, "{tag}");
        }
    }

    #[test]
    fn hidden_elements_hold_only_what_they_should() {
        // HTML with the end tags left out that may be, and what is raw text in Chrome.
        for (html, want) in [
            ("<p>a<ruby>K<rp>(<rt>kan<rp>)</ruby>b", "aKkanb"),
            ("<ruby>K<rp>(</rp><rt>kan</rt><rp>)</rp></ruby>b", "Kkanb"),
            ("<ruby>K<rtc>c<rp>(<rt>kan<rp>)<rb>L</ruby>b", "KckanLb"),
            ("<datalist><option>x<option>y</datalist>b", "b"),
            ("<template><p>x<li>y</template>b", "b"),
            ("a<noframes><!-- <title></noframes>b", "ab"),
            ("a<noembed><style></noembed>b", "ab"),
            ("<svg><title>x</svg>b", "b"),
            ("<svg><style>x</svg>b", "b"),
        ] {
            let (doc, t) = style(html, "");
            let mut shown = String::new();
            let mut stack = vec![doc.root()];
            while let Some(n) = stack.pop() {
                if let NodeKind::Text(text) = doc.kind(n) {
                    shown.push_str(text);
                }
                if t.get(n).is_none_or(|s| s.display != Display::None) {
                    stack.extend(doc.children(n).into_iter().rev());
                }
            }
            assert_eq!(shown, want, "{html}");
        }
    }

    #[test]
    fn ua_center() {
        let (doc, t) = style("<center><p>x</p></center>", "");
        assert_eq!(t.computed(find(&doc, "p")).text_align, TextAlign::CenterBlocks);
    }

    #[test]
    fn ua_head_none() {
        let doc = parse("<html><head><title>t</title></head><body>x</body></html>");
        let t = style_tree(&doc, &[]);
        assert_eq!(t.computed(find(&doc, "head")).display, Display::None);
        if let Some(title) = find_opt(&doc, "title") {
            assert_eq!(t.computed(title).display, Display::None);
        }
    }

    #[test]
    fn ua_body_margin() {
        let doc = parse("<body>x</body>");
        let t = style_tree(&doc, &[]);
        assert_eq!(t.computed(find(&doc, "body")).margin_top, Length::Px(8.0));
    }

    #[test]
    fn ua_p_margin_with_author_color() {
        let (doc, t) = style("<p>hi</p>", "p { color: blue }");
        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.display, Display::Block);
        // UA margin 1em 0 retained.
        assert_eq!(p.margin_top, Length::Px(16.0));
        assert_eq!(p.margin_left, Length::Px(0.0));
        assert_eq!(p.color, blue());
    }

    #[test]
    fn ua_bold_for_strong() {
        let (doc, t) = style("<strong>x</strong>", "");
        assert_eq!(t.computed(find(&doc, "strong")).font_weight, FontWeight(700));
    }

    #[test]
    fn ua_bold_for_b() {
        let (doc, t) = style("<p>x<b>y</b></p>", "");
        assert_eq!(t.computed(find(&doc, "b")).font_weight, FontWeight(700));
        assert_eq!(t.computed(find(&doc, "p")).font_weight, FontWeight(400));
    }

    #[test]
    fn ua_list_margins() {
        for tag in ["ul", "ol", "menu", "dir"] {
            let (doc, t) = style(&format!("<{tag}><li>x</{tag}>"), "body { font-size: 20px }");
            let list = t.computed(find(&doc, tag));
            let (zero, em) = (Length::Px(0.0), Length::Px(20.0));
            assert_eq!(margins(list), [em, zero, em, zero], "{tag}");
            assert_eq!(paddings(list), [zero, zero, zero, Length::Px(40.0)], "{tag}");
        }
    }

    #[test]
    fn text_node_has_no_entry() {
        let (doc, t) = style("<p>hi</p>", "");
        let p = find(&doc, "p");
        let text = doc
            .children(p)
            .into_iter()
            .find(|c| matches!(doc.kind(*c), NodeKind::Text(_)))
            .expect("text node");
        assert!(t.get(text).is_none());
    }

    #[test]
    fn smoke_small_page() {
        let html = "<html><body>\
            <h1 id='title'>Hello</h1>\
            <div class='box'><p>Para</p><ul><li><a href='#'>link</a></li></ul></div>\
            </body></html>";
        let css = "body { font-family: Arial } \
                   .box { background-color: #ff0000; border: 1px solid #0000ff } \
                   p { color: green } a { color: blue }";
        let (doc, t) = style(html, css);

        let h1 = t.computed(find_id(&doc, "title"));
        assert_eq!(h1.display, Display::Block);
        assert_eq!(h1.font_size, 32.0); // UA h1
        assert_eq!(h1.font_weight, FontWeight(700));

        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.color, green());
        assert_eq!(p.display, Display::Block);
        assert_eq!(*p.font_family, vec!["Arial"]); // inherited from body

        let box_el = find_class(&doc, "box");
        let b = t.computed(box_el);
        assert_eq!(b.background_color, red());
        assert_eq!(b.border_top_width, 1.0);
        assert_eq!(b.border_style, [BorderStyle::Solid; 4]);
        assert_eq!(b.border_color, [blue(); 4]);

        let a = t.computed(find(&doc, "a"));
        assert_eq!(a.display, Display::Inline);
        assert_eq!(a.color, blue());

        let ul = t.computed(find(&doc, "ul"));
        assert_eq!(ul.padding_left, Length::Px(40.0));
    }

    // --- em values of the UA sheet ---

    #[test]
    fn ua_heading_margins_use_own_font_size() {
        let html = "<h1>a</h1><h2>b</h2><h3>c</h3><h4>d</h4><h5>e</h5><h6>f</h6>";
        let (doc, t) = style(html, "body { font-size: 20px }");
        for (tag, size, margin) in [
            ("h1", 2.0f32, 0.67f32),
            ("h2", 1.5, 0.83),
            ("h3", 1.17, 1.0),
            ("h4", 1.0, 1.33),
            ("h5", 0.83, 1.67),
            ("h6", 0.67, 2.33),
        ] {
            let h = t.computed(find(&doc, tag));
            assert_eq!(h.font_size, size * 20.0, "{tag}");
            assert_eq!(h.margin_top, Length::Px(margin * (size * 20.0)), "{tag}");
            assert_eq!(h.margin_bottom, h.margin_top, "{tag}");
        }
    }

    /// docs/examples/demo.html of starfish-rs @ 31d09d3, with its <style> taken out.
    #[test]
    fn demo_page() {
        let html = r#"<!DOCTYPE html>
<html>
<head>
</head>
<body>
  <h1>starfish-rs</h1>
  <div class="card">
    <p>A from-scratch <span class="tag">Rust</span> web engine.</p>
    <p>HTML, CSS, style, layout and paint — rendered to PNG.</p>
  </div>
  <p>The quick brown fox jumps over the lazy dog.</p>
</body>
</html>"#;
        let css = r#"
  body { margin: 16px; background-color: #f0f4f8; font-family: sans; }
  h1 { color: #1a3d6d; font-size: 28px; }
  .card {
    background-color: #ffffff;
    border: 4px solid #e07b39;
    padding: 12px;
    margin: 10px 0;
    width: 60%;
  }
  .tag { color: #2e8b57; font-weight: bold; }
  p { color: #333333; font-size: 16px; }
"#;
        let (doc, t) = style(html, css);
        let rgb = |r: u8, g: u8, b: u8| Rgba { r, g, b, a: 255 };

        let body = t.computed(find(&doc, "body"));
        assert_eq!(body.margin_top, Length::Px(16.0));
        assert_eq!(body.background_color, rgb(0xf0, 0xf4, 0xf8));

        let h1 = t.computed(find(&doc, "h1"));
        assert_eq!(h1.font_size, 28.0);
        assert_eq!(h1.margin_top, Length::Px(0.67 * 28.0));
        assert_eq!(h1.margin_bottom, Length::Px(0.67 * 28.0));
        assert_eq!(h1.margin_left, Length::Px(0.0));
        assert_eq!(h1.font_weight, FontWeight(700));
        assert_eq!(h1.color, rgb(0x1a, 0x3d, 0x6d));

        let card = t.computed(find_class(&doc, "card"));
        assert_eq!(card.width, Length::Percent(60.0));
        assert_eq!(card.margin_top, Length::Px(10.0));
        assert_eq!(card.margin_left, Length::Px(0.0));
        assert_eq!(card.padding_left, Length::Px(12.0));
        assert_eq!(card.border_left_width, 4.0);
        assert_eq!(card.border_style, [BorderStyle::Solid; 4]);
        assert_eq!(card.border_color, [rgb(0xe0, 0x7b, 0x39); 4]);

        let tag = t.computed(find_class(&doc, "tag"));
        assert_eq!(tag.display, Display::Inline);
        assert_eq!(tag.color, rgb(0x2e, 0x8b, 0x57));
        assert_eq!(tag.font_weight, FontWeight(700));
        assert_eq!(tag.font_size, 16.0);
        assert_eq!(*tag.font_family, vec!["sans"]);

        let p = t.computed(find(&doc, "p"));
        assert_eq!(p.margin_top, Length::Px(16.0));
        assert_eq!(p.color, rgb(0x33, 0x33, 0x33));
    }

    // --- all inherited and no other properties ---

    #[test]
    fn exactly_the_inherited_properties_inherit() {
        let (doc, t) = style(
            "<div><span>x</span></div>",
            "div { display: block; width: 1px; height: 2px; margin: 3px; padding: 4px; \
             border: 5px solid red; background: blue; \
             color: green; font-size: 20px; font-weight: bold; line-height: 2; \
             text-align: center; font-family: A, B; \
             box-sizing: border-box; min-width: 1px; min-height: 1px; max-width: 1px; max-height: 1px; \
             position: relative; clear: both; top: 1px; right: 1px; bottom: 1px; left: 1px; \
             flex-direction: column; flex-wrap: wrap; justify-content: center; align-items: center; \
             align-self: center; flex: 2 3 4px; gap: 5px; opacity: .5; list-style: square; \
             text-decoration: underline }",
        );
        let mut want = ComputedStyle::initial();
        want.color = green();
        want.border_color = [green(); 4]; // currentColor
        want.font_size = 20.0;
        want.font_size_kind = FontSizeKind::Absolute;
        want.font_weight = FontWeight(700);
        want.line_height = LineHeight::Number(2.0);
        want.text_align = TextAlign::Center;
        want.font_family = Rc::new(vec!["A".to_string(), "B".to_string()]);
        want.list_style_type = ListStyleType::Square;
        // Not inherited, but it propagates.
        let line = TextDecorationLine::UNDERLINE;
        want.decorations = Some(Rc::new(vec![Decoration { line, color: green(), font_size: 20.0 }]));
        assert_eq!(*t.computed(find(&doc, "span")), want);
    }

    // --- values ---

    /// The style of a <p> in a <div>, where `css` is the declarations of the <p>.
    fn p_style(css: &str) -> ComputedStyle {
        let (doc, t) = style("<div><p>x</p></div>", &format!("p {{ {css} }}"));
        t.computed(find(&doc, "p")).clone()
    }

    fn margins(s: &ComputedStyle) -> [Length; 4] {
        [s.margin_top, s.margin_right, s.margin_bottom, s.margin_left]
    }

    fn paddings(s: &ComputedStyle) -> [Length; 4] {
        [s.padding_top, s.padding_right, s.padding_bottom, s.padding_left]
    }

    fn border_widths(s: &ComputedStyle) -> [f32; 4] {
        [s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width]
    }

    #[test]
    fn each_side_has_its_own_property() {
        let s = p_style(
            "margin-top: 1px; margin-right: 2px; margin-bottom: 3px; margin-left: auto; \
             padding-top: 5px; padding-right: 6px; padding-bottom: 7px; padding-left: 8%; \
             border-style: solid; border-top-width: 9px; border-right-width: 10px; \
             border-bottom-width: 11px; border-left-width: 12px",
        );
        assert_eq!(margins(&s), [Length::Px(1.0), Length::Px(2.0), Length::Px(3.0), Length::Auto]);
        assert_eq!(paddings(&s), [Length::Px(5.0), Length::Px(6.0), Length::Px(7.0), Length::Percent(8.0)]);
        assert_eq!(border_widths(&s), [9.0, 10.0, 11.0, 12.0]);
    }

    #[test]
    fn shorthands_of_four_sides() {
        let px = |v: [f32; 4]| v.map(Length::Px);
        for (value, want) in [
            ("1px", [1.0, 1.0, 1.0, 1.0]),
            ("1px 2px", [1.0, 2.0, 1.0, 2.0]),
            ("1px 2px 3px", [1.0, 2.0, 3.0, 2.0]),
            ("1px 2px 3px 4px", [1.0, 2.0, 3.0, 4.0]),
            // Invalid, so the declaration before it stays.
            ("1px 2px 3px 4px 5px", [7.0, 7.0, 7.0, 7.0]),
            ("1px, 2px", [7.0, 7.0, 7.0, 7.0]),
            ("1px 2", [7.0, 7.0, 7.0, 7.0]),
        ] {
            let s = p_style(&format!(
                "border-style: solid; margin: 7px; padding: 7px; border-width: 7px; \
                 margin: {value}; padding: {value}; border-width: {value}"
            ));
            assert_eq!(margins(&s), px(want), "{value}");
            assert_eq!(paddings(&s), px(want), "{value}");
            assert_eq!(border_widths(&s), want, "{value}");
        }
    }

    #[test]
    fn keywords() {
        for (value, want) in [
            ("left", TextAlign::Left),
            ("right", TextAlign::Right),
            ("CENTER", TextAlign::Center),
            ("justify", TextAlign::Justify),
        ] {
            assert_eq!(p_style(&format!("text-align: {value}")).text_align, want);
        }
        for (value, want) in [
            ("block", Display::Block),
            ("inline", Display::Inline),
            ("inline-block", Display::InlineBlock),
            ("none", Display::None),
        ] {
            assert_eq!(p_style(&format!("display: {value}")).display, want);
        }
    }

    #[test]
    fn border_width_values() {
        for (value, want) in [
            ("thin", 1.0),
            ("medium", 3.0),
            ("thick", 5.0),
            ("0", 0.0),
            ("0.2px", 1.0),
            ("1.9px", 1.0),
            ("2.5em", 40.0),
            // Invalid, so the width stays the initial one.
            ("-1px", 3.0),
            ("5", 3.0),
            ("50%", 3.0),
        ] {
            let s = p_style(&format!("border-style: solid; border-width: {value}"));
            assert_eq!(border_widths(&s), [want; 4], "{value}");
            let s = p_style(&format!("border-style: solid; border-top-width: {value}"));
            assert_eq!(border_widths(&s), [want, 3.0, 3.0, 3.0], "{value}");
        }
    }

    #[test]
    fn border_without_a_style_has_no_width() {
        for css in ["border-width: 4px", "border: 4px red", "border: 4px none", "border: 4px hidden red"] {
            let s = p_style(css);
            assert_eq!(border_widths(&s), [0.0; 4], "{css}");
            assert_eq!(s.border_style, [BorderStyle::None; 4], "{css}");
        }
        let s = p_style("border: 4px solid; border-style: hidden");
        assert_eq!(border_widths(&s), [0.0; 4]);
        let s = p_style("border: 4px solid; border-style: bogus");
        assert_eq!(border_widths(&s), [4.0; 4]);
    }

    #[test]
    fn border_shorthand_resets_what_it_omits() {
        let border = |css: &str| {
            let s = p_style(&format!("color: green; {css}"));
            (border_widths(&s)[3], s.border_style[3], s.border_color[3])
        };
        let solid = BorderStyle::Solid;
        assert_eq!(border("border: 2px solid red; border: 1px solid"), (1.0, solid, green()));
        assert_eq!(border("border: 5px solid red; border: solid blue"), (3.0, solid, blue()));
        assert_eq!(border("border: 5px solid red; border: blue 2px"), (0.0, BorderStyle::None, blue()));
        assert_eq!(border("border: 2px solid red; border: 1px solid currentcolor"), (1.0, solid, green()));
        assert_eq!(border("border: 2px solid red; border-color: currentColor"), (2.0, solid, green()));
        assert_eq!(border("border: 1px solid PapayaWhip"), (1.0, solid, Rgba { r: 255, g: 239, b: 213, a: 255 }));
        assert_eq!(border("border: 1px solid hsl(240 100% 50%)"), (1.0, solid, blue()));
        // A color the engine doesn't know must not cost the border.
        for color in [
            "CanvasText", "ThreeDShadow", "hsl(calc(1) 2% 3%)", "hsla(from red h s l)", "OKLCH(1 2 3)", "rgb(calc(1) 2 3)",
            "rgb(From red r g b)", "rgba(calc(1) 2 3)", "Alpha(From red / 50%)", "color-mix(in srgb, red, blue)",
            "--f()", "--F(1)", "attr(x)", "if(else: red)",
        ] {
            let css = format!("border: 2px solid red; border: 1px solid {color}");
            assert_eq!(border(&css), (1.0, solid, green()), "{color}");
        }
        // The last one is not computed, and is as `medium`.
        for (width, want) in
            [("calc(4px + 1px)", 5.0), ("Min(1px, 5px)", 1.0), ("-WebKit-calc(4px)", 4.0), ("random(1px, 2px)", 3.0)]
        {
            let css = format!("border: 2px solid red; border: {width} solid blue");
            assert_eq!(border(&css), (want, solid, blue()), "{width}");
        }
        // A `var()` without a value is `unset`.
        for word in ["none", "initial", "unset", "Revert", "revert-layer", "var(--x)", "1px solid var(--x)", "1px solid env(x)"] {
            let css = format!("border: 2px solid red; border: {word}");
            assert_eq!(border(&css), (0.0, BorderStyle::None, green()), "{word}");
        }
        // Invalid, so the declaration before it stays.
        for bad in [
            "-1px solid", "1 solid", "1px 2px solid", "1px, solid", "10% solid", "1px solid red blue",
            "bogus", "1px wavy", "solid none", "thin thick", "solid bogus red", "solid red papayawhip",
            "solid currentcolor red", "initial solid",
            "foo(1)", "1px solid foo(1)", "url(x)", "linear-gradient(red, blue)", "1px solid rgb(1, 2)",
            "1px solid rgba(foo)", "1px solid hsl(x)", "1px solid hsla(1, 2, 3)", "calc(1px) 2px solid", "solid hsl(1 2% 3%) red", "1px solid red foo(1)",
            "calc(1) solid", "calc(1%) solid", "min(1, 2) solid", "calc() solid", "var() solid", "var(x) solid",
            "attr( ) solid", "env() solid", "if() solid", "--() solid", "1px solid alpha(red)",
            "-webkit-min(1px, 2px) solid", "calc(1px + 1) solid", "calc(1px + 1%) solid",
        ] {
            assert_eq!(border(&format!("border: 2px solid red; border: {bad}")), (2.0, solid, red()), "{bad}");
        }
    }

    #[test]
    fn negative_sizes_are_invalid() {
        for bad in ["-1px", "-1%", "-1em", "-1rem", "-1", "5"] {
            let s = p_style(&format!(
                "width: 7px; height: 7px; padding: 7px; padding-left: 7px; font-size: 20px; \
                 width: {bad}; height: {bad}; padding: {bad}; padding-left: {bad}; font-size: {bad}"
            ));
            assert_eq!([s.width, s.height], [Length::Px(7.0); 2], "{bad}");
            assert_eq!(paddings(&s), [Length::Px(7.0); 4], "{bad}");
            assert_eq!(s.font_size, 20.0, "{bad}");
        }
        assert_eq!(p_style("line-height: 2; line-height: -1").line_height, LineHeight::Number(2.0));
        assert_eq!(p_style("line-height: 2; line-height: -1px").line_height, LineHeight::Number(2.0));
        assert_eq!(margins(&p_style("margin: -1px")), [Length::Px(-1.0); 4]);
        assert_eq!(margins(&p_style("margin: 7px; margin: 5")), [Length::Px(7.0); 4]);
        // An `em` is 0 here, but the declaration is still invalid.
        assert_eq!(p_style("font-size: 0; width: 7px; width: -1em").width, Length::Px(7.0));
    }

    #[test]
    fn padding_auto_is_invalid() {
        assert_eq!(paddings(&p_style("padding: 7px; padding: auto")), [Length::Px(7.0); 4]);
    }

    #[test]
    fn line_height_percent_inherits_as_a_length() {
        let (doc, t) = style(
            "<div><p>x</p></div>",
            "div { font-size: 20px; line-height: 150% } p { font-size: 10px }",
        );
        assert_eq!(t.computed(find(&doc, "div")).line_height, LineHeight::Px(30.0));
        assert_eq!(t.computed(find(&doc, "p")).line_height, LineHeight::Px(30.0));
    }

    #[test]
    fn font_family_names() {
        for (value, want) in [
            ("Red Hat Display, serif", vec!["Red Hat Display", "serif"]),
            ("Arial   Black,'Blue, Green'", vec!["Arial Black", "Blue, Green"]),
            // Invalid, so the declaration before it stays.
            ("Arial,", vec!["before"]),
            ("Arial, , serif", vec!["before"]),
            ("'Arial' Black", vec!["before"]),
            ("Arial 2", vec!["before"]),
            ("Monospace any", vec!["before"]),
            ("Arial, serif x", vec!["before"]),
            ("x serif, ui-monospace x, initial x", vec!["x serif", "ui-monospace x", "initial x"]),
        ] {
            let s = p_style(&format!("font-family: before; font-family: {value}"));
            assert_eq!(*s.font_family, want, "{value}");
        }
    }

    #[test]
    fn elements_share_font_family_lists() {
        let (doc, t) = style("<p><b>x</b></p><i>y</i>", "p, i { font-family: A, B }");
        let list = |tag: &str| &t.computed(find(&doc, tag)).font_family;
        assert!(Rc::ptr_eq(list("p"), list("b")));
        assert!(Rc::ptr_eq(list("p"), list("i")));
    }

    #[test]
    fn font_family_lists_are_not_mixed_up() {
        // The same place in each sheet and rule, and the UA sheet comes before both.
        let sheet = |names: [&str; 4]| {
            let [a, b, c, d] = names;
            parse_stylesheet(&format!(
                "#{a} {{ font-family: {a} }} #{b} {{ font-family: {b} }}
                 #{c} {{ font-family: bad 1; font-family: {c}; font-family: bad 2 }}
                 #{d} {{ color: red; font-family: {d}; font-family: \"{d}\", {a} }}"
            ))
        };
        let doc = parse(&["a", "b", "c", "d", "e", "f", "g", "h"].map(|id| format!("<i id={id}></i>")).concat());
        let t = style_tree(&doc, &[sheet(["a", "b", "c", "d"]), sheet(["e", "f", "g", "h"])]);
        for (id, want) in [
            ("a", vec!["a"]), ("b", vec!["b"]), ("c", vec!["c"]), ("d", vec!["d", "a"]),
            ("e", vec!["e"]), ("f", vec!["f"]), ("g", vec!["g"]), ("h", vec!["h", "e"]),
        ] {
            assert_eq!(*t.computed(find_id(&doc, id)).font_family, want, "{id}");
        }
    }

    // --- documents and selectors built to be expensive ---

    #[test]
    fn matches_agrees_with_the_cascade() {
        let html = "<x><div class='b'><div class='wrap'><div class='b'><div class='c'>z</div></div></div></div></x>\
                    <p class='b'><i class='c b'>y</i></p>";
        let doc = parse(&format!("<!DOCTYPE html>{html}"));
        for selector in ["x > .b .c", "x > .b > .c", ".b .b", ".wrap > .b > *", "p > i.b.c", "body .b > .c", "* * .c"] {
            let sheet = parse_stylesheet(&format!("{selector} {{ width: 7px }}"));
            let t = style_tree(&doc, &[parse_stylesheet(&format!("{selector} {{ width: 7px }}"))]);
            for i in 0..doc.len() {
                let id = NodeId::from_index(i);
                if let Some(s) = t.get(id) {
                    let hit = matches(&doc, id, &sheet.rules[0].selectors[0]);
                    assert_eq!(hit, s.width == Length::Px(7.0), "{selector} on node {i}");
                }
            }
        }
    }

    /// The definition, without an index or a shared style: `parts` ends with the compound for `node`.
    fn matches_naively(doc: &Document, node: NodeId, parts: &[SelectorPart]) -> bool {
        let Some((SelectorPart::Compound(c), left)) = parts.split_last() else {
            return false;
        };
        if !compound_naively(doc, node, c) {
            return false;
        }
        let Some((SelectorPart::Combinator(combinator), left)) = left.split_last() else {
            return true;
        };
        let sibling = matches!(combinator, Combinator::Next | Combinator::Later);
        let step = |n: NodeId| if sibling { doc.prev_sibling(n) } else { doc.parent(n) };
        let mut at = step(node);
        while let Some(n) = at {
            // Text and comments are not in the way of `+`.
            if doc.tag_name(n).is_some() {
                if matches_naively(doc, n, left) {
                    return true;
                }
                if matches!(combinator, Combinator::Child | Combinator::Next) {
                    return false;
                }
            }
            at = step(n);
        }
        false
    }

    fn compound_naively(doc: &Document, node: NodeId, c: &Compound) -> bool {
        let class = doc.get_attribute(node, "class").unwrap_or("");
        let has = |name: &str| doc.get_attribute(node, name).is_some();
        let elements = |of_type: bool| -> Vec<NodeId> {
            let all = doc.parent(node).map_or(Vec::new(), |p| doc.children(p));
            let tag = |n: &NodeId| doc.tag_name(*n);
            all.into_iter().filter(|n| tag(n).is_some() && (!of_type || tag(n) == tag(&node))).collect()
        };
        c.tag.as_ref().is_none_or(|t| Some(t.as_str()) == doc.tag_name(node))
            && c.ids.iter().all(|id| Some(id.as_str()) == doc.get_attribute(node, "id"))
            && c.classes.iter().all(|want| class.split_ascii_whitespace().any(|c| c == want))
            && c.attrs.iter().all(|t| {
                let fold = |s: &str| if t.ignore_case { s.to_ascii_lowercase() } else { s.to_string() };
                let Some(value) = doc.get_attribute(node, &t.name).map(fold) else { return false };
                let want = fold(&t.value);
                match t.op {
                    AttrOp::Exists => true,
                    AttrOp::Equals => value == want,
                    AttrOp::Word => value.split_ascii_whitespace().any(|word| word == want),
                    AttrOp::Dash => value == want || value.starts_with(&format!("{want}-")),
                    AttrOp::Prefix => !want.is_empty() && value.starts_with(&want),
                    AttrOp::Suffix => !want.is_empty() && value.ends_with(&want),
                    AttrOp::Contains => !want.is_empty() && value.contains(&want),
                }
            })
            && c.pseudos.iter().all(|pseudo| match pseudo {
                Pseudo::Root => doc.tag_name(node) == Some("html"),
                Pseudo::Empty => doc.children(node).iter().all(|n| matches!(doc.kind(*n), NodeKind::Comment(_))),
                Pseudo::Nth { a, b, of_type, from_end } => {
                    let mut all = elements(*of_type);
                    if *from_end {
                        all.reverse();
                    }
                    let index = 1 + all.iter().position(|n| *n == node).unwrap() as i32;
                    (0..100).any(|n| a * n + b == index)
                }
                Pseudo::Link => doc.tag_name(node) == Some("a") && has("href"),
                Pseudo::Not(list) => !list.iter().any(|c| compound_naively(doc, node, c)),
                Pseudo::Is(list) => list.iter().any(|c| compound_naively(doc, node, c)),
                Pseudo::Checked | Pseudo::Disabled | Pseudo::Enabled | Pseudo::PlaceholderShown | Pseudo::Never => false,
            })
    }

    /// Pseudorandom numbers below the argument.
    fn random() -> impl FnMut(usize) -> usize {
        let mut state = 1u32;
        move |n: usize| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) as usize % n
        }
    }

    const TAGS: [&str; 22] = [
        "<b>", "<b>", "<b></b>", "<b class=x>", "<b class='y x x'>", "<i id=n>", "<i class=y id=n>", "<i></i>", "</b>",
        "</i>", "</b>", "t", "<!-- c -->", "<i title='x-Y z'>", "<b title=x></b>", "<b title=X></b>", "<b title=''></b>",
        "<a href=x>", "<a></a>", "</a>", "<b style='color: red'></b>", "<b align=x></b>",
    ];
    const COMPOUNDS: [&str; 44] = [
        "b", "i", "*", ".x", ".y", "#n", "i.y", ".x.y", "b.y.x", "#n.y", "i#n", "[title]", "b[title]", "[title=x]",
        "[title=x i]", "[title~=x-Y]", "[title|=x]", "[title^=X]", "[title$=z]", "[title*=y i]", "[title*='']",
        ":empty", "b:empty", ":first-child", ":last-child", "b:only-child", "i:first-of-type", ":last-of-type",
        ":only-of-type", ":nth-child(2n)", "b:nth-child(-n + 3)", ":nth-last-child(3n+2)", ":nth-of-type(2)",
        ":nth-last-of-type(2n+1)", ":not(b)", "b:not(.x, [title])", ":is(b, .y):not(:empty)", ":where(.x, #n)",
        ":not(:not(.x))", ":not(:first-child)", "a:link", ":root", "b:hover", ":is(:nth-child(2), a)",
    ];

    /// Pages and sheets of a few names, so that most selectors match somewhere.
    fn random_page(pick: &mut impl FnMut(usize) -> usize, compounds: &[&str], rules: usize) -> (String, String) {
        let html = (0..30).map(|_| TAGS[pick(TAGS.len())]).collect();
        let mut css = String::new();
        for i in 0..rules {
            for _ in 0..pick(2) {
                css.push_str(compounds[pick(compounds.len())]);
                css.push(',');
            }
            for _ in 0..pick(4) {
                css.push_str(compounds[pick(compounds.len())]);
                css.push_str([" ", ">", "+", "~"][pick(4)]);
            }
            css.push_str(&format!("{}{{width:{i}px;font-size:{}px}}", compounds[pick(compounds.len())], i + 100));
        }
        (html, css)
    }

    #[test]
    fn styles_agree_with_naive_matching() {
        let mut pick = random();
        let mut hits = vec![0; COMPOUNDS.len()];
        for _ in 0..600 {
            let (html, css) = random_page(&mut pick, &COMPOUNDS, 12);
            let doc = parse(&format!("<!DOCTYPE html>{html}"));
            let sheet = parse_stylesheet(&css);
            assert_eq!(sheet.rules.len(), 12, "{css}");
            let t = style_tree(&doc, &[parse_stylesheet(&css)]);
            for node in (0..doc.len()).map(NodeId::from_index) {
                let Some(s) = t.get(node) else { continue };
                let mut best = None;
                for (i, rule) in sheet.rules.iter().enumerate() {
                    for selector in &rule.selectors {
                        let hit = matches_naively(&doc, node, &selector.parts);
                        assert_eq!(hit, matches(&doc, node, selector), "{html} {css}");
                        if hit {
                            best = best.max(Some((selector.specificity, i)));
                        }
                    }
                }
                let want = best.map_or(Length::Auto, |(_, i)| Length::Px(i as f32));
                assert_eq!(s.width, want, "{html} {css}");
            }
            // That the test is worth it: each compound must match and fail somewhere.
            let alone = parse_stylesheet(&COMPOUNDS.map(|c| format!("{c} {{ x: 1 }}")).concat());
            for (count, rule) in hits.iter_mut().zip(&alone.rules) {
                let nodes = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n).is_some());
                *count += nodes.filter(|n| matches_naively(&doc, *n, &rule.selectors[0].parts)).count();
            }
        }
        for (count, compound) in hits.iter().zip(COMPOUNDS) {
            let never = ["b:hover", "[title*='']"].contains(&compound);
            assert_eq!(*count == 0, never, "{compound}");
        }
    }

    /// A shared style is the one that the element would have alone, whatever tells the siblings apart.
    #[test]
    fn sharing_changes_nothing_on_random_pages() {
        let mut pick = random();
        // How often siblings shared a style, with selectors that look at siblings and without. Few rules, or
        // most sheets have all kinds that forbid the short way.
        let (mut shared, mut boxes) = ([0, 0], 0);
        for i in 0..3000 {
            let simple = i % 2;
            let compounds: Vec<&str> =
                COMPOUNDS.iter().filter(|c| simple == 0 || !c.contains(":")).copied().collect();
            let (html, mut css) = random_page(&mut pick, &compounds, 1 + i / 2 % 6);
            if simple == 1 {
                css = css.replace(['+', '~'], ">").replace("[title>=", "[title~=");
            }
            for (i, end) in ["::before", "::after", "::before"].iter().enumerate() {
                let compound = compounds[pick(compounds.len())];
                css += &format!("{compound}{end} {{ content: '{i}' attr(title) open-quote; width: {i}px }}");
            }
            let doc = parse(&format!("<!DOCTYPE html>{html}"));
            let tree = |share: bool| cascade_tree(&doc, &[parse_stylesheet(&css)], &Media::default(), share);
            let ((with, made), (without, alone)) = (tree(true), tree(false));
            let parts = |made: &[Generated]| -> Vec<(NodeId, &'static str, String, ComputedStyle)> {
                made.iter().map(|g| (g.of, g.name, g.text.clone(), (*g.style).clone())).collect()
            };
            assert_eq!(parts(&made), parts(&alone), "{html} {css}");
            boxes += made.iter().filter(|g| Rc::strong_count(&g.style) > 1).count();
            for (a, b) in with.styles.iter().zip(&without.styles) {
                assert_eq!(a.as_deref(), b.as_deref(), "{html} {css}");
            }
            let styles: Vec<&Rc<ComputedStyle>> = with.styles.iter().flatten().collect();
            shared[simple] += styles.iter().filter(|s| Rc::strong_count(s) > 1).count();
            assert!(without.styles.iter().flatten().all(|s| Rc::strong_count(s) == 1));
        }
        assert!(shared[0] > 200 && shared[1] > 4000 && boxes > 1000, "{shared:?} {boxes}");
    }

    /// The style of the last of two siblings, which another element may keep apart.
    fn second(tag: &str, attrs: [&str; 2], between: &str) -> ComputedStyle {
        let css = "p { width: 7px } b p { color: blue }";
        let html = format!("<div><{tag} {}></{tag}>{between}<{tag} {}></{tag}></div>", attrs[0], attrs[1]);
        let (doc, t) = style(&html, css);
        let last = doc.last_child(find(&doc, "div")).unwrap();
        assert_eq!(doc.tag_name(last), Some(tag), "{html}");
        t.computed(last).clone()
    }

    /// If another attribute starts to count without being compared, the second <p> gets another style next
    /// to its twin than behind an element that is none.
    #[test]
    fn a_shared_style_is_the_one_without_sharing() {
        for attr in [
            "style='color: red; display: inline'", "hidden", "align=center", "title=x", "lang=ko", "dir=rtl",
            "data-x=1", "class=''", "id=x", "class=x", "", "width=9", "type=square", "href=x", "color=red",
        ] {
            for attrs in [["", attr], [attr, ""], [attr, attr]] {
                assert_eq!(second("p", attrs, ""), second("p", attrs, "<i></i>"), "{attrs:?}");
            }
        }
    }

    /// The same for the attributes that count: next to a sibling without it, or with another value.
    #[test]
    fn siblings_with_other_attributes_do_not_share() {
        for (tag, attrs) in [
            ("p", ["style='width: 1px'", "style='width: 2px'"]),
            ("img", ["width=1", "width=2"]),
            ("img", ["height=1", "height=2"]),
            ("img", ["border=1", "border=2"]),
            ("img", ["hspace=1", "hspace=2"]),
            ("img", ["vspace=1", "vspace=2"]),
            ("img", ["align=left", "align=right"]),
            ("p", ["align=center", "align=right"]),
            ("font", ["color=red", "color=blue"]),
            ("font", ["size=1", "size=2"]),
            ("font", ["face=A", "face=B"]),
            ("ul", ["type=circle", "type=square"]),
            ("a", ["name=x", "href=x"]),
        ] {
            let [first, other] = attrs;
            for attrs in [["", other], [first, other]] {
                let style = second(tag, attrs, "");
                assert_eq!(style, second(tag, attrs, "<i></i>"), "{tag} {attrs:?}");
                assert_ne!(style, second(tag, ["", attrs[0]], ""), "{tag} {attrs:?}");
            }
        }
    }

    #[test]
    fn equal_siblings_share_one_style() {
        let (_, t) = style("<p style='width: 1px'>a</p>b<p style='width: 1px'>c</p><a href=1>d</a><a href=2>e</a>", "");
        let styles: Vec<&Rc<ComputedStyle>> = t.styles.iter().flatten().collect();
        // html, head, body and the four.
        assert_eq!(styles.len(), 7);
        assert!(Rc::ptr_eq(styles[3], styles[4]));
        assert!(Rc::ptr_eq(styles[5], styles[6]));
        assert!(!Rc::ptr_eq(styles[4], styles[5]));
    }

    /// Three elements that only their place tells apart.
    #[test]
    fn equal_siblings_in_other_places_do_not_share() {
        for (selector, want) in [
            ("b + b", [false, true, true]), ("b ~ b", [false, true, true]), ("b + b + b", [false, false, true]),
            ("b:nth-child(2)", [false, true, false]), ("b:last-of-type", [false, false, true]),
            ("head ~ body b", [true, true, true]), ("b:empty", [true, true, true]),
        ] {
            let (doc, t) = style("<b></b><b></b><b></b>", &format!("{selector} {{ color: red }}"));
            let nodes = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("b"));
            let got: Vec<bool> = nodes.map(|n| t.computed(n).color == red()).collect();
            assert_eq!(got, want, "{selector}");
        }
    }

    #[test]
    fn many_equal_siblings_and_rules() {
        let (doc, t) = style(&"<p>x".repeat(20_000), &"p { color: red }".repeat(5_000));
        assert_eq!(t.computed(find(&doc, "p")).color, red());
    }

    #[test]
    fn many_classes_and_long_chains() {
        let classes: Vec<String> = (0..2000).map(|i| format!("c{i}")).collect();
        let mut html = format!("<div class='{}'>", classes.join(" "));
        html.push_str(&"<b></b>".repeat(2000));
        let (doc, t) = style(&html, &format!(".{} b {{ color: red }}", classes.join(".")));
        assert_eq!(t.computed(find(&doc, "b")).color, red());

        let html = format!("{}{}", "<b>".repeat(400), "<i></i>".repeat(2000));
        let rule = format!("q>{}b i {{ color: red }}", "b>".repeat(240));
        let (doc, t) = style(&html, &rule.repeat(20));
        assert_eq!(t.computed(find(&doc, "i")).color, black());
    }

    #[test]
    fn huge_numbers_stay_finite() {
        let sizes = ["0", "1px", "1e999px", "-1e999px", "1e999em", "1e999%", "1e30em"];
        let values = ["0em", "0rem", "0%", "1e999px", "-1e999px", "1e999em", "-1e999rem", "1e999%", "1e999"];
        for size in sizes {
            for v in values {
                let css = format!(
                    "html, div, p {{ font-size: {size} }} \
                     p {{ width: {v}; height: {v}; margin: {v}; padding: {v}; border-width: {v}; \
                          border: {v} solid; line-height: {v}; font-weight: {v} }}"
                );
                let (doc, t) = style("<div><p>x</p></div>", &css);
                let p = t.computed(find(&doc, "p"));
                let len = |l: Length| match l {
                    Length::Px(v) | Length::Percent(v) => v,
                    Length::Calc { percent, px } => percent + px,
                    Length::Auto => 0.0,
                };
                let line_height = match p.line_height {
                    LineHeight::Number(v) | LineHeight::Px(v) => v,
                    LineHeight::Normal => 0.0,
                };
                let numbers = [
                    p.font_size,
                    len(p.width),
                    len(p.height),
                    len(p.margin_top),
                    len(p.padding_left),
                    p.border_top_width,
                    line_height,
                ];
                assert!(numbers.iter().all(|n| n.is_finite()), "{css}: {numbers:?}");
            }
        }
    }

    #[test]
    fn transparent_borders_and_backgrounds() {
        let (doc, t) = style(
            "<p>x</p>",
            "p { color: red; background: red; border: 1px solid blue } \
             p { background: transparent; border: 2px solid transparent }",
        );
        let p = t.computed(find(&doc, "p"));
        let transparent = Rgba { r: 0, g: 0, b: 0, a: 0 };
        assert_eq!(p.background_color, transparent);
        assert_eq!(p.border_color, [transparent; 4]);
        assert_eq!(p.border_top_width, 2.0);
    }

    /// A chain of `depth` <div>s, and the innermost one.
    fn nested_divs(depth: usize) -> (Document, NodeId) {
        let mut doc = Document::new();
        let mut at = doc.root();
        for _ in 0..depth {
            let div = doc.create_element("div");
            doc.append_child(at, div);
            at = div;
        }
        (doc, at)
    }

    #[test]
    fn deep_nesting_does_not_recurse() {
        let (doc, innermost) = nested_divs(100_000);
        let t = style_tree(&doc, &[parse_stylesheet("div { color: red }")]);
        assert_eq!(t.computed(innermost).color, red());
    }

    /// Every element matches every compound here, so whatever is kept for each hit adds up.
    #[test]
    fn open_elements_keep_little_of_what_they_match() {
        let sheet = parse_stylesheet(&"b b > b { } * { }".repeat(1000));
        let mut matcher = Matcher::new(false);
        for (i, rule) in sheet.rules.iter().enumerate() {
            matcher.add(i, &rule.selectors[0]);
        }
        let doc = parse("<b>");
        let b = find(&doc, "b");
        let subject = matcher.subject(&doc, b);
        for _ in 0..500 {
            let hits = matcher.hits(&doc, b, &subject);
            matcher.enter(matcher.marks(&hits), &subject);
        }
        assert_eq!(matcher.hits(&doc, b, &subject).len(), 4000);
        assert!(matcher.kept_bytes() <= 500 * (4000 / 4 + 16), "{}", matcher.kept_bytes());
    }

    #[test]
    fn long_descendant_selectors_do_not_explode() {
        let (doc, innermost) = nested_divs(512);
        let fails = parse_stylesheet(&format!("p {}div {{ color: red }}", "div ".repeat(400)));
        assert!(!matches(&doc, innermost, &fails.rules[0].selectors[0]));
        let hits = parse_stylesheet(&format!("{}div {{ color: red }}", "div ".repeat(511)));
        assert!(matches(&doc, innermost, &hits.rules[0].selectors[0]));
        let too_long = parse_stylesheet(&format!("{}div {{ color: red }}", "div ".repeat(512)));
        assert!(!matches(&doc, innermost, &too_long.rules[0].selectors[0]));
    }
}
