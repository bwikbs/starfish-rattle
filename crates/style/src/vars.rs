//! Custom properties.

use std::collections::BTreeMap;
use std::rc::Rc;

use starfish_css::tokenizer::{Token, Tokenizer};
use starfish_css::{Component, Declaration, Value, parse_components};

use crate::grid::{self, GridStyle};
use crate::properties::{FontFamilies, is_word};
use crate::values::Units;

/// The `--name` values of an element: its own, and those it inherits along `around`.
#[derive(Debug, PartialEq)]
pub struct CustomProps {
    /// By name. `None` is a value that is not there, such as a `var()` without one.
    pub(crate) own: Vec<(String, Option<String>)>,
    pub(crate) around: Option<Rc<CustomProps>>,
}

impl CustomProps {
    pub fn get(&self, name: &str) -> Option<&str> {
        let mut props = Some(self);
        while let Some(p) = props {
            if let Ok(i) = p.own.binary_search_by(|(n, _)| n.as_str().cmp(name)) {
                return p.own[i].1.as_deref();
            }
            props = p.around.as_deref();
        }
        None
    }
}

/// The most bytes that a value has with all that is put in for a `var()` in it.
pub(crate) const MAX_VALUE: usize = 64 * 1024;

/// The most bytes that all `var()`s of a page make, with those of the components read from them, and those of grids.
// shortcut: the properties after that are `unset`; raise it if a page needs more.
const MAX_SPENT: usize = 16 * 1024 * 1024;

/// This much of each value is not counted. A page can have a short one for each of its elements.
const FREE: usize = 64;

/// What a component counts, about its size, and how many of a value are not counted.
const COMPONENT: usize = 64;
const FREE_COMPONENTS: usize = 8;

/// The most values in all lists of a page.
// shortcut: those after them are as if not there; raise it if a page needs more.
const MAX_KEPT: usize = 1 << 20;

/// Counts `bytes` of a value. `None` when the page has no more.
fn spend(bytes: usize, spent: &mut usize) -> Option<()> {
    *spent = spent.saturating_add(bytes.saturating_sub(FREE));
    (*spent <= MAX_SPENT).then_some(())
}

/// `raw` with the values of its `var()`s and `env()`s in their place. `None` makes the property `unset`.
/// Adds what it makes to `spent`.
pub(crate) fn substitute(raw: &str, props: Option<&CustomProps>, spent: &mut usize) -> Option<String> {
    let mut reader = Reader::new(raw);
    while let Some(name) = reader.next_var() {
        reader.give(props.and_then(|p| p.get(&name)));
    }
    reader.finish(spent)
}

fn is_var(tok: &Token) -> bool {
    matches!(tok, Token::Function(name) if name.eq_ignore_ascii_case("var"))
}

fn is_env(tok: &Token) -> bool {
    matches!(tok, Token::Function(name) if name.eq_ignore_ascii_case("env"))
}

/// The value of the `env()` with this name: those that Chrome has on a desktop.
fn env(name: &str) -> Option<&'static str> {
    let sides = ["top", "right", "bottom", "left"];
    let inset = ["safe-area-inset-", "safe-area-max-inset-", "keyboard-inset-"].iter().find_map(|p| name.strip_prefix(p));
    let known = inset.is_some_and(|side| sides.contains(&side)) || matches!(name, "keyboard-inset-width" | "keyboard-inset-height");
    if name == "preferred-text-scale" { Some("1") } else { known.then_some("0px") }
}

/// Whether `value` has a `var()` or `env()`. The parser has dropped those with a malformed one.
pub(crate) fn has_var(value: &Value) -> bool {
    value.components.iter().any(|c| match c {
        // What is in an unquoted url is text.
        Component::Function { name, raw_args } if name != "url" => {
            // Few pass the first test, and only the tokens tell a string or a url from a function.
            let may = raw_args.contains('\\') || raw_args.as_bytes().windows(4).any(|w| w.eq_ignore_ascii_case(b"var(") || w.eq_ignore_ascii_case(b"env("));
            name == "var" || name == "env" || (may && text_has_var(raw_args))
        }
        _ => false,
    })
}

fn text_has_var(raw: &str) -> bool {
    let mut tokens = Tokenizer::new(raw);
    loop {
        match tokens.next_token() {
            Token::Eof => return false,
            tok if is_var(&tok) || is_env(&tok) => return true,
            _ => {}
        }
    }
}

/// Copies a value and stops at each `var()` for its value. That of an `env()` it knows.
struct Reader<'a> {
    raw: &'a str,
    tokens: Tokenizer<'a>,
    out: String,
    /// For each open block or function, whether it is a `var()` or `env()` whose fallback is being copied.
    open: Vec<bool>,
    /// Whether the last `var()` or `env()` has a fallback.
    has_fallback: bool,
    failed: bool,
}

impl<'a> Reader<'a> {
    fn new(raw: &'a str) -> Reader<'a> {
        let (tokens, out) = (Tokenizer::new(raw), String::new());
        Reader { raw, tokens, out, open: Vec::new(), has_fallback: false, failed: false }
    }

    /// The name in the next `var()`, which [`Reader::give`] has to follow. `None` at the end.
    fn next_var(&mut self) -> Option<String> {
        loop {
            let start = self.tokens.pos();
            match self.tokens.next_token() {
                Token::Eof => return None,
                tok if is_var(&tok) => return Some(self.arguments()),
                tok if is_env(&tok) => {
                    let name = self.arguments();
                    self.give(env(&name));
                    continue;
                }
                Token::Function(_) | Token::LeftParen | Token::LeftBracket | Token::LeftBrace => self.open.push(false),
                Token::RightParen | Token::RightBracket | Token::RightBrace => {
                    if self.open.pop() == Some(true) {
                        continue;
                    }
                }
                _ => {}
            }
            self.write(&self.raw[start..self.tokens.pos()]);
        }
    }

    fn arguments(&mut self) -> String {
        let mut name = String::new();
        loop {
            match self.tokens.next_token() {
                Token::Ident(word) => name = word,
                Token::Whitespace => {}
                // Only an `env()` has them, and none that is known.
                Token::Number(_) => name.push(' '),
                end => {
                    self.has_fallback = end == Token::Comma;
                    return name;
                }
            }
        }
    }

    /// Puts `value` in for the last `var()` or `env()`, or its fallback if there is none.
    fn give(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.write(value);
                let mut depth = usize::from(self.has_fallback);
                while depth > 0 {
                    match self.tokens.next_token() {
                        Token::Function(_) | Token::LeftParen | Token::LeftBracket | Token::LeftBrace => depth += 1,
                        Token::RightParen | Token::RightBracket | Token::RightBrace => depth -= 1,
                        Token::Eof => return,
                        _ => {}
                    }
                }
            }
            None if self.has_fallback => self.open.push(true),
            None => self.failed = true,
        }
    }

    fn write(&mut self, text: &str) {
        self.failed |= self.out.len() + text.len() > MAX_VALUE;
        if self.failed {
            return;
        }
        // Two tokens stay two: `var(--n)px` is no length.
        if let (Some(a), Some(b)) = (self.out.chars().next_back(), text.chars().next())
            && (is_name(a) || "#@+./\\<".contains(a))
            && (is_name(b) || "(%*.+>!\\".contains(b))
        {
            self.out.push_str("/**/");
        }
        self.out.push_str(text);
    }

    fn finish(self, spent: &mut usize) -> Option<String> {
        spend(self.raw.len().max(self.out.len()), spent)?;
        (!self.failed).then_some(self.out)
    }
}

/// A char of a name or number.
pub(crate) fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii()
}

/// The last properties and result for each declaration with a `var()`, by its place in the cascade.
#[derive(Default)]
pub(crate) struct VarCache {
    read: BTreeMap<usize, (Option<Rc<CustomProps>>, Option<Rc<Declaration>>)>,
    /// The same for the custom properties of an element, by the places of all their declarations.
    made: BTreeMap<Vec<usize>, (Option<Rc<CustomProps>>, Option<Rc<CustomProps>>)>,
    /// How many places the keys of `made` have.
    places: usize,
    /// The families of the declarations in `read`.
    pub families: FontFamilies,
    /// What the last units make of each declaration of a grid: by its place, or by its text if it has none.
    grids: BTreeMap<(Option<usize>, String), (Units, Option<Rc<GridStyle>>)>,
    spent: usize,
    /// How many values all lists have.
    kept: usize,
}

/// Whether two are the same list, and not only equal.
fn same(a: Option<&Rc<CustomProps>>, b: Option<&Rc<CustomProps>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl VarCache {
    /// `decl`, which has a `var()`, with the values of `props`. `None` makes its property `unset`.
    pub(crate) fn declaration(
        &mut self,
        place: Option<usize>,
        decl: &Declaration,
        props: Option<&Rc<CustomProps>>,
    ) -> Option<Rc<Declaration>> {
        if let Some((last, read)) = place.and_then(|p| self.read.get(&p))
            && same(last.as_ref(), props)
        {
            return read.clone();
        }
        let read = self.substituted(decl, props).map(Rc::new);
        if let Some(place) = place {
            self.read.insert(place, (props.cloned(), read.clone()));
            self.families.remove(&place);
            self.grids.remove(&(Some(place), String::new()));
        }
        read
    }

    /// What the declaration `name: raw` of a grid sets, which all elements of a rule, or with the same text in their
    /// `style=`, share while their units are the same. `None` if it is not valid. What is read again counts for the
    /// page, as the results of `var()` do.
    pub(crate) fn grid(&mut self, place: Option<usize>, name: &str, raw: &str, units: &Units) -> Option<Rc<GridStyle>> {
        let key = (place, if place.is_none() { format!("{name}:{raw}") } else { String::new() });
        if let Some((last, grid)) = self.grids.get(&key)
            && last == units
        {
            return grid.clone();
        }
        let within = raw.len() <= grid::MAX_VALUE && spend(raw.len(), &mut self.spent).is_some();
        let mut named = 0;
        let grid = within.then(|| grid::parse(name, raw, units, &mut named)).flatten();
        // The lines took their time also if the value is not valid.
        let count = named / 16 + grid.as_ref().map_or(0, GridStyle::components);
        let grid = self.spend_components(count).and(grid).map(Rc::new);
        self.grids.insert(key, (*units, grid.clone()));
        grid
    }

    fn spend_components(&mut self, count: usize) -> Option<()> {
        spend(count.saturating_sub(FREE_COMPONENTS) * COMPONENT, &mut self.spent)
    }

    fn substituted(&mut self, decl: &Declaration, props: Option<&Rc<CustomProps>>) -> Option<Declaration> {
        let raw = substitute(&decl.value.raw, props.map(|p| &**p), &mut self.spent)?;
        let components = parse_components(&raw);
        self.spend_components(components.len())?;
        Some(Declaration { name: decl.name.clone(), value: Value { raw, components }, important: decl.important })
    }

    /// The custom properties of an element that inherits `around`. `declared` is what it declares, and the last
    /// of a name counts. `places` is where, `None` if that is not only in rules.
    pub(crate) fn custom(
        &mut self,
        places: Option<Vec<usize>>,
        declared: &[&Declaration],
        around: Option<&Rc<CustomProps>>,
    ) -> Option<Rc<CustomProps>> {
        if let Some((last, made)) = places.as_ref().and_then(|p| self.made.get(p))
            && same(last.as_ref(), around)
        {
            return made.clone();
        }
        let made = self.resolve(declared, around);
        // Without a place left it is only slower.
        if let Some(places) = places
            && self.places + places.len() <= MAX_KEPT
        {
            self.places += places.len();
            self.made.insert(places, (around.cloned(), made.clone()));
        }
        made
    }

    fn resolve(&mut self, declared: &[&Declaration], around: Option<&Rc<CustomProps>>) -> Option<Rc<CustomProps>> {
        let inherited = |name: &str| around.and_then(|p| p.get(name));
        let winners: BTreeMap<&str, &Declaration> = declared.iter().map(|d| (d.name.as_str(), *d)).collect();
        let winners: Vec<(&str, &Declaration)> = winners.into_iter().collect();
        let mut states: Vec<State> = Vec::with_capacity(winners.len());
        for (name, Declaration { value, .. }) in &winners {
            states.push(if has_var(value) {
                State::Waiting
            } else if spend(value.raw.len(), &mut self.spent).is_none() {
                State::Done(None)
            } else {
                State::Done(computed(name, value.raw.clone(), &value.components, around))
            });
        }
        // A `var()` waits for the one it names. A loop, because a chain can be as long as the page.
        let mut stack: Vec<Asking> = Vec::new();
        for first in 0..winners.len() {
            if matches!(states[first], State::Waiting) {
                states[first] = State::Open(0);
                stack.push(Asking::new(first, &winners[first].1.value.raw));
            }
            while let Some(top) = stack.last_mut() {
                let Some(name) = top.reader.next_var() else {
                    let depth = stack.len() - 1;
                    let Some(Asking { index, reader, reaches }) = stack.pop() else { break };
                    let text = reader.finish(&mut self.spent).filter(|_| reaches > depth);
                    let value = text.and_then(|text| {
                        // No keyword is longer, and to read a long value takes more time than to make it.
                        let components = if text.len() > FREE { Vec::new() } else { parse_components(&text) };
                        computed(winners[index].0, text, &components, around)
                    });
                    if let Some(asker) = stack.last_mut() {
                        asker.reader.give(value.as_deref());
                        asker.reaches = asker.reaches.min(reaches);
                    }
                    states[index] = State::Done(value);
                    continue;
                };
                match winners.binary_search_by(|(n, _)| (*n).cmp(&name)) {
                    Err(_) => top.reader.give(inherited(&name)),
                    Ok(i) => match &states[i] {
                        State::Done(value) => top.reader.give(value.as_deref()),
                        State::Open(depth) => {
                            top.reaches = top.reaches.min(*depth);
                            // Not even its fallback is looked at, as in Chrome.
                            top.reader.give(Some(""));
                        }
                        State::Waiting => {
                            states[i] = State::Open(stack.len());
                            stack.push(Asking::new(i, &winners[i].1.value.raw));
                        }
                    },
                }
            }
        }
        let mut own = Vec::new();
        for ((name, _), state) in winners.iter().zip(states) {
            let State::Done(value) = state else { continue };
            // Most elements that a `*` rule sets have what their parents have.
            if value.as_deref() == inherited(name) {
                continue;
            }
            self.kept += 1;
            if self.kept > MAX_KEPT || spend(name.len(), &mut self.spent).is_none() {
                break;
            }
            own.push((name.to_string(), value));
        }
        if own.is_empty() {
            return around.cloned();
        }
        Some(Rc::new(CustomProps { own, around: around.cloned() }))
    }
}

/// How far a custom property is.
enum State {
    Waiting,
    /// On the stack, at this depth.
    Open(usize),
    Done(Option<String>),
}

/// A custom property on the stack.
struct Asking<'a> {
    index: usize,
    reader: Reader<'a>,
    /// The least depth of one that it or one above it asks for. At its own or less it is in a cycle, which has no
    /// value, not even that of a fallback.
    reaches: usize,
}

impl<'a> Asking<'a> {
    fn new(index: usize, raw: &'a str) -> Asking<'a> {
        Asking { index, reader: Reader::new(raw), reaches: usize::MAX }
    }
}

/// The value of the custom property `name` for the text `raw`, which can be a CSS-wide keyword.
fn computed(name: &str, raw: String, components: &[Component], around: Option<&Rc<CustomProps>>) -> Option<String> {
    let [c] = components else { return Some(raw) };
    if is_word(c, "initial") {
        return None;
    }
    // The UA sheet has none to go back to.
    if ["inherit", "unset", "revert", "revert-layer"].iter().any(|word| is_word(c, word)) {
        return around.and_then(|p| p.get(name)).map(|value| value.to_string());
    }
    Some(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_css::parse_declarations;

    #[test]
    fn custom_properties_hide_those_around() {
        let own = |all: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> {
            all.iter().map(|(n, v)| (n.to_string(), v.map(|v| v.to_string()))).collect()
        };
        let around = CustomProps { own: own(&[("--a", Some("1")), ("--b", Some("2")), ("--c", Some("3"))]), around: None };
        let p = CustomProps { own: own(&[("--b", None), ("--c", Some("4"))]), around: Some(Rc::new(around)) };
        assert_eq!(["--a", "--b", "--c", "--d"].map(|n| p.get(n)), [Some("1"), None, Some("4"), None]);
    }

    /// The bytes that `css` counts, whose last declaration has a `var()`, and whether that has a value, if the
    /// page has `left` bytes left.
    fn spent(css: &str, left: usize) -> (usize, bool) {
        let all = parse_declarations(css);
        let (last, custom) = all.split_last().unwrap();
        let before = MAX_SPENT - left;
        let mut cache = VarCache { spent: before, ..VarCache::default() };
        let props = cache.custom(None, &custom.iter().collect::<Vec<_>>(), None);
        let found = cache.declaration(None, last, props.as_ref()).is_some();
        (cache.spent - before, found)
    }

    #[test]
    fn a_page_has_a_limit_for_all_values() {
        // Short ones are free.
        assert_eq!(spent("--a: 1px 2px; --b: var(--a) 3px; margin: var(--b) 4px", 0), (0, true));
        // 36 for the value and the same for the result.
        let long = format!("--a: {}; color: var(--a)", "x".repeat(100));
        assert_eq!(spent(&long, 1000), (72, true));
        assert_eq!(spent(&long, 72), (72, true));
        assert_eq!(spent(&long, 71), (72, false));
        assert!(!spent(&long, 0).1);
        // 80 bytes of text and 40 components.
        let many = format!("--a: {}; margin: var(--a)", "1 ".repeat(40));
        assert_eq!(spent(&many, 10_000), (15 + 15 + 32 * 64 - 64, true));
        assert!(!spent(&many, 1000).1);
        // A fallback that is skipped costs too, and so does a long name.
        assert_eq!(spent(&format!("--a: 1; margin: var(--a, {})", "x".repeat(100)), 1000), (46, true));
        assert_eq!(spent(&format!("--{}: 1; margin: var(--b, 1)", "x".repeat(98)), 1000), (36, true));
    }

    #[test]
    fn a_declaration_is_read_once_for_a_list() {
        let all = parse_declarations("--a: 1; margin: var(--a,2)");
        let mut cache = VarCache::default();
        let props = cache.custom(None, &[&all[0]], None);
        for (props, raw) in [(None, "2"), (props.as_ref(), "1"), (None, "2")] {
            let [a, b] = [0, 1].map(|_| cache.declaration(Some(5), &all[1], props).unwrap());
            assert_eq!(a.value.raw, raw);
            assert!(Rc::ptr_eq(&a, &b));
        }
    }

    #[test]
    fn a_page_has_a_limit_for_its_lists() {
        let all = parse_declarations("--a: 1; --b: 2");
        let all: Vec<&Declaration> = all.iter().collect();
        let mut cache = VarCache { kept: MAX_KEPT - 1, ..VarCache::default() };
        let made = cache.custom(Some(vec![1, 2]), &all, None).unwrap();
        assert_eq!((made.get("--a"), made.get("--b")), (Some("1"), None));
        assert_eq!((cache.places, cache.made.len()), (2, 1));
        let mut cache = VarCache { places: MAX_KEPT - 1, ..VarCache::default() };
        assert!(cache.custom(Some(vec![1, 2]), &all, None).is_some());
        assert_eq!((cache.places, cache.made.len()), (MAX_KEPT - 1, 0));
    }
}
