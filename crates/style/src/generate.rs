//! Generated content: what `content` puts before and after the children of an element.
//!
//! Each box is an element of its own in the document, `::before` or `::after`, with its text in it, so that layout
//! and paint need not know of it. The HTML parser never makes such names. The triangle of a `<summary>` is a `::marker`.

use std::rc::Rc;

use starfish_css::tokenizer::{Token, Tokenizer};
use starfish_css::{Component, Declaration, Rgba, Specificity, parse_components};
use starfish_dom::{Document, NodeId};

use crate::cascade::PlacedRule;
use crate::computed::{BorderStyle, ComputedStyle, Display, Length, ListStyleType};
use crate::vars::{CustomProps, VarCache};

/// The most bytes of the text of one box. What is longer is cut.
pub(crate) const MAX_TEXT: usize = 64 * 1024;
/// The same for all texts of a page.
pub(crate) const MAX_TEXTS: usize = 1024 * 1024;

/// A part of `content`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    Text(String),
    /// `fallback` is for an element without the attribute. `None` makes all of `content` invalid.
    Attr { name: String, fallback: Option<String> },
    /// `no-open-quote` and `no-close-quote` do not show, but count.
    Quote { opens: bool, shows: bool },
    // shortcut: an image or a counter leaves no trace but the box; upgrade with `background: url()` and
    // `counter-reset`.
    Nothing,
}

/// `None` is for `none` and all else that makes no box.
type Content = Option<Rc<Vec<Item>>>;

/// A valid `content` of a rule.
enum Declared<'a> {
    /// `none`, which makes no box, and for a `::marker` no marker. All other words make the usual one.
    Nothing,
    Known(Content),
    /// With a `var()`: valid, whatever comes out. `place` is its id for the `VarCache`, and `read` the last result.
    Var { place: usize, declaration: &'a Declaration, read: Option<(Rc<Declaration>, Content)> },
}

/// The valid `content` of each rule for a pseudo-element: the normal one and the `!important` one.
pub(crate) struct Contents<'a> {
    // Not a map: a look at one for each rule that matches took far longer than the cascade.
    of_rules: Vec<[Option<Declared<'a>>; 2]>,
    /// Those before it are of the UA sheet.
    first_author: usize,
}

impl<'a> Contents<'a> {
    pub(crate) fn new(rules: &[PlacedRule<'a>], first_author: usize) -> Contents<'a> {
        let mut of_rules = Vec::with_capacity(rules.len());
        for placed in rules {
            let mut of_rule = [None, None];
            if placed.rule.selectors.iter().any(|s| s.pseudo.is_some()) {
                let all = placed.rule.declarations.iter().enumerate();
                for (i, declaration) in all.filter(|(_, d)| matches!(d.name.as_str(), "content" | "all")) {
                    let is_none = matches!(&declaration.value.components[..], [Component::Keyword(w)] if w.eq_ignore_ascii_case("none"));
                    let declared = if is_none && declaration.name == "content" {
                        Some(Declared::Nothing)
                    } else if placed.vars[i] {
                        Some(Declared::Var { place: placed.source_order + i, declaration, read: None })
                    } else {
                        content_of(&declaration.value.components).map(Declared::Known)
                    };
                    if declared.is_some() {
                        of_rule[usize::from(declaration.important)] = declared;
                    }
                }
            }
            of_rules.push(of_rule);
        }
        Contents { of_rules, first_author }
    }

    pub(crate) fn has_rule(&self, rule: usize) -> bool {
        self.of_rules[rule].iter().any(|c| c.is_some())
    }

    /// The `content` that wins in the cascade of the rules `matched`, for [`Contents::read`]. `None` if it makes no box.
    // `cascade()` does not read it, because it is of no use in a `ComputedStyle`.
    pub(crate) fn winner(&self, matched: &[(usize, Specificity)]) -> Option<(usize, bool)> {
        let (rule, important) = self.strongest(matched)?;
        let none = matches!(self.of_rules[rule][usize::from(important)], Some(Declared::Known(None) | Declared::Nothing));
        (!none).then_some((rule, important))
    }

    /// Whether the rules `matched` for the `::marker` of an element with `props` take the usual marker away.
    // shortcut: a text for it is not shown; needs a box with that text and the few properties that a marker heeds.
    pub(crate) fn hides_marker(&mut self, matched: &[(usize, Specificity)], props: Option<&Rc<CustomProps>>, vars: &mut VarCache) -> bool {
        let Some((rule, important)) = self.strongest(matched) else { return false };
        matches!(self.of_rules[rule][usize::from(important)], Some(Declared::Nothing)) || self.read((rule, important), props, vars).is_some()
    }

    fn strongest(&self, matched: &[(usize, Specificity)]) -> Option<(usize, bool)> {
        let mut best = None;
        for &(rule, specificity) in matched {
            for important in [false, true] {
                if self.of_rules[rule][usize::from(important)].is_some() {
                    best = best.max(Some((important, rule >= self.first_author, specificity, rule)));
                }
            }
        }
        best.map(|(important, _, _, rule)| (rule, important))
    }

    /// The content of a winner, where `props` are the custom properties of the pseudo-element.
    pub(crate) fn read(
        &mut self,
        (rule, important): (usize, bool),
        props: Option<&Rc<CustomProps>>,
        vars: &mut VarCache,
    ) -> Content {
        match self.of_rules[rule][usize::from(important)].as_mut()? {
            Declared::Nothing => None,
            Declared::Known(content) => content.clone(),
            Declared::Var { place, declaration, read } => {
                let found = vars.declaration(Some(*place), declaration, props)?;
                if let Some((last, content)) = read
                    && Rc::ptr_eq(last, &found)
                {
                    return content.clone();
                }
                let content = content_of(&found.value.components).flatten();
                *read = Some((found, content.clone()));
                content
            }
        }
    }
}

/// Reads the value of `content`. The outer `None` is an invalid one, which leaves the declaration before it.
fn content_of(components: &[Component]) -> Option<Content> {
    if let [Component::Keyword(word)] = components {
        let words = ["none", "normal", "inherit", "initial", "unset", "revert", "revert-layer"];
        if words.iter().any(|w| word.eq_ignore_ascii_case(w)) {
            return Some(None);
        }
    }
    let read = |list: &[Component]| -> Option<Vec<Option<Item>>> { list.iter().map(item).collect() };
    // After a slash there is a text for screen readers.
    let slash = components.iter().position(|c| matches!(c, Component::Raw(text) if text == "/"));
    let shown = &components[..slash.unwrap_or(components.len())];
    if let Some(at) = slash {
        let spoken = read(&components[at + 1..])?;
        if spoken.is_empty() || spoken.iter().any(|i| matches!(i, Some(Item::Quote { .. }))) {
            return None;
        }
    }
    if shown.is_empty() {
        return None;
    }
    Some(read(shown)?.into_iter().collect::<Option<Vec<Item>>>().map(Rc::new))
}

/// One part of a list. The outer `None` is an invalid one, and the inner one is valid, but makes all of the list `none`.
fn item(c: &Component) -> Option<Option<Item>> {
    let quote = |opens: bool, shows: bool| Some(Some(Item::Quote { opens, shows }));
    match c {
        Component::Str(text) => Some(Some(Item::Text(text.clone()))),
        Component::Keyword(word) => match word.to_ascii_lowercase().as_str() {
            "open-quote" => quote(true, true),
            "close-quote" => quote(false, true),
            "no-open-quote" => quote(true, false),
            "no-close-quote" => quote(false, false),
            _ => None,
        },
        Component::Function { name, raw_args } => match name.as_str() {
            "attr" => attr(raw_args),
            "counter" | "counters" => {
                let args = parse_components(raw_args);
                let style = match &args[..] {
                    [Component::Keyword(_), rest @ ..] if name == "counter" => rest,
                    [Component::Keyword(_), Component::Comma, Component::Str(_), rest @ ..] if name == "counters" => rest,
                    _ => return None,
                };
                matches!(style, [] | [Component::Comma, Component::Keyword(_)]).then_some(Some(Item::Nothing))
            }
            "url" => Some(Some(Item::Nothing)),
            _ if name.ends_with("-gradient") || name.ends_with("image-set") => Some(Some(Item::Nothing)),
            _ => None,
        },
        _ => None,
    }
}

/// `attr(name)`, also with `raw-string` and texts as a fallback. Returns the same as [`item`].
fn attr(args: &str) -> Option<Option<Item>> {
    let mut tokenizer = Tokenizer::new(args);
    // Of all tokens but whitespace.
    let mut next = || loop {
        match tokenizer.next_token() {
            Token::Whitespace => {}
            token => return token,
        }
    };
    let Token::Ident(name) = next() else { return None };
    let mut token = next();
    if matches!(&token, Token::Ident(word) if word.eq_ignore_ascii_case("raw-string")) {
        token = next();
    }
    let fallback = match token {
        // Without one it is an empty text.
        Token::Eof => Some(String::new()),
        Token::Comma => {
            let mut text = None;
            loop {
                match next() {
                    Token::Str(s) => text.get_or_insert_with(String::new).push_str(&s),
                    Token::Eof => break text,
                    _ => break None,
                }
            }
        }
        // shortcut: a type makes no box, though `type(<string>)` could; add it when a page needs it.
        _ => return Some(None),
    };
    Some(Some(Item::Attr { name: name.to_ascii_lowercase(), fallback }))
}

/// What the texts of a page need of those before them.
#[derive(Default)]
pub(crate) struct Texts {
    /// How many quotes are open.
    quotes: usize,
    /// The bytes of all texts so far, and the empty parts.
    spent: usize,
}

impl Texts {
    /// The text that `items` give at `element`, `None` if they are invalid there. Call it in document order.
    pub(crate) fn text(&mut self, items: &[Item], doc: &Document, element: NodeId) -> Option<String> {
        let quotes = self.quotes;
        let mut out = String::new();
        for item in items {
            let room = MAX_TEXT.saturating_sub(out.len()).min(MAX_TEXTS.saturating_sub(self.spent));
            if room == 0 {
                break;
            }
            let part = match item {
                Item::Text(text) => text,
                Item::Attr { name, fallback } => match doc.get_attribute(element, name).or(fallback.as_deref()) {
                    Some(text) => text,
                    None => {
                        // Without a box its quotes do not count.
                        self.quotes = quotes;
                        return None;
                    }
                },
                Item::Quote { opens, shows } => self.quote(*opens).filter(|_| *shows).unwrap_or(""),
                Item::Nothing => "",
            };
            let part = cut(part, room);
            // An empty part counts too, as each element looks at all of them.
            self.spent += part.len().max(1);
            out.push_str(part);
        }
        Some(out)
    }

    /// The mark of the next quote. One that closes nothing has none.
    // shortcut: those of English and Korean, whatever `quotes` and `lang` say; upgrade when pages need others.
    fn quote(&mut self, opens: bool) -> Option<&'static str> {
        if opens {
            self.quotes += 1;
            return Some(if self.quotes == 1 { "\u{201c}" } else { "\u{2018}" });
        }
        self.quotes = self.quotes.checked_sub(1)?;
        Some(if self.quotes == 0 { "\u{201d}" } else { "\u{2019}" })
    }
}

/// The start of `text`, of at most `max` bytes.
pub(crate) fn cut(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Whether there can be boxes in `element`, as in Chrome: not in what stands for something else.
pub(crate) fn has_content(doc: &Document, element: NodeId) -> bool {
    match doc.tag_name(element).unwrap_or("") {
        "input" => {
            let kind = doc.get_attribute(element, "type").unwrap_or("");
            kind.eq_ignore_ascii_case("checkbox") || kind.eq_ignore_ascii_case("radio")
        }
        tag => !matches!(
            tag,
            "img" | "br" | "wbr" | "select" | "textarea" | "option" | "optgroup" | "iframe" | "video" | "audio" | "canvas"
                | "object" | "embed" | "svg" | "meter" | "progress" | "col" | "colgroup" | "frameset"
        ),
    }
}

/// A text to be put into the element `of`, in a box of its own: its last child if that is an `::after`, else its first.
pub(crate) struct Generated {
    pub of: NodeId,
    pub name: &'static str,
    pub text: String,
    pub style: Rc<ComputedStyle>,
}

/// The triangle of the first `<summary>` of a `<details>`: a box in its text, with borders of which only one is seen.
// shortcut: its edges have steps, and are smooth in Chrome; upgrade with a `PaintCmd` for it. A <summary>
// has no other marker, and none outside; those need the markers of layout inside of a line.
pub(crate) fn triangle(doc: &Document, summary: NodeId, style: &ComputedStyle) -> Option<Generated> {
    if !style.list_item || !style.list_inside || style.list_style_type != ListStyleType::Disclosure {
        return None;
    }
    let details = doc.parent(summary).filter(|p| doc.tag_name(*p) == Some("details"))?;
    let mut before = doc.prev_sibling(summary);
    while let Some(node) = before {
        if doc.tag_name(node) == Some("summary") {
            return None;
        }
        before = doc.prev_sibling(node);
    }
    // The box is .66em wide and .4em before the text, and the triangle has equal sides.
    let em = |of: f32| (of * style.font_size * 64.0).trunc() / 64.0;
    let (half, height) = ((0.33 * style.font_size).round(), (0.5715 * style.font_size).round());
    let mut s = style.inherit_from();
    s.display = Display::InlineBlock;
    s.decorations = None;
    s.border_style = [BorderStyle::Solid; 4];
    s.border_color = [Rgba { a: 0, ..s.color }; 4];
    let width;
    if doc.get_attribute(details, "open").is_some() {
        (s.border_left_width, s.border_right_width, s.border_top_width) = (half, half, height);
        s.border_color[0] = s.color;
        s.margin_bottom = Length::Px((0.045 * style.font_size).round());
        width = 2.0 * half;
    } else {
        (s.border_top_width, s.border_bottom_width, s.border_left_width) = (half, half, height);
        s.border_color[3] = s.color;
        width = height;
    }
    s.margin_right = Length::Px(em(0.66) + em(0.4) - width);
    Some(Generated { of: summary, name: "::marker", text: String::new(), style: Rc::new(s) })
}

/// Puts the boxes into the document, and their styles into `styles`. The nodes get the numbers after all others.
pub(crate) fn generate(doc: &mut Document, made: Vec<Generated>, styles: &mut Vec<Option<Rc<ComputedStyle>>>) {
    for Generated { of, name, text, style } in made {
        let element = doc.create_element(name);
        styles.push(Some(style));
        if !text.is_empty() {
            let text = doc.create_text(&text);
            doc.append_child(element, text);
            styles.push(None);
        }
        let before = doc.first_child(of).filter(|_| name != "::after");
        doc.insert_before(of, element, before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_cut_keeps_whole_characters() {
        let of = |max: usize| cut("a\u{2014}b", max);
        assert_eq!([0, 1, 3, 4, 5, 9].map(of), ["", "a", "a", "a\u{2014}", "a\u{2014}b", "a\u{2014}b"]);
    }

    #[test]
    fn texts_have_limits() {
        let doc = Document::new();
        let mut texts = Texts::default();
        let long = |bytes: usize| vec![Item::Text("x".repeat(bytes)), Item::Text("yz".to_string())];
        let mut len = |bytes: usize| texts.text(&long(bytes), &doc, doc.root()).unwrap().len();
        assert_eq!([len(MAX_TEXT - 3), len(MAX_TEXT - 1), len(MAX_TEXT + 1)], [MAX_TEXT - 1, MAX_TEXT, MAX_TEXT]);
        let all: usize = (0..300).map(|_| len(MAX_TEXT)).sum();
        assert_eq!(all, 1024 * 1024 - 3 * MAX_TEXT + 1);
        assert_eq!(len(5), 0);
    }
}
