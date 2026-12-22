// Ported from starfish-rs crates/css/src/selector.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector model: plain data, without a link to the DOM.

/// One complex selector: a single entry of a selector list.
#[derive(Debug)]
pub struct Selector {
    /// Compounds and the combinators between them, in source order. Starts and ends with a compound.
    pub parts: Vec<SelectorPart>,
    pub specificity: Specificity,
}

#[derive(Debug)]
pub enum SelectorPart {
    Compound(Compound),
    Combinator(Combinator),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Combinator {
    /// Whitespace, as in `div p`.
    Descendant,
    /// `>`
    Child,
}

/// The simple selectors that apply to one element, as in `div.item#main`.
#[derive(Debug)]
pub struct Compound {
    /// Lowercase.
    pub tag: Option<String>,
    pub universal: bool,
    pub ids: Vec<String>,
    pub classes: Vec<String>,
}

impl Compound {
    fn new() -> Compound {
        Compound {
            tag: None,
            universal: false,
            ids: Vec::new(),
            classes: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.tag.is_none() && !self.universal && self.ids.is_empty() && self.classes.is_empty()
    }
}

/// Counts of (ids, classes, types), compared in that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity {
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

impl Selector {
    fn from_parts(parts: Vec<SelectorPart>) -> Selector {
        let mut specificity = Specificity { a: 0, b: 0, c: 0 };
        for part in &parts {
            if let SelectorPart::Compound(c) = part {
                specificity.a += c.ids.len() as u32;
                specificity.b += c.classes.len() as u32;
                specificity.c += c.tag.is_some() as u32;
            }
        }
        Selector { parts, specificity }
    }
}

/// Builds one complex selector from the simple selectors and combinators the parser feeds it.
///
/// A combinator stays pending until the next simple selector arrives, so that the whitespace
/// around a `>` does not count as a descendant combinator.
pub(crate) struct SelectorBuilder {
    parts: Vec<SelectorPart>,
    current: Compound,
    pending: Option<Combinator>,
    invalid: bool,
}

impl SelectorBuilder {
    pub(crate) fn new() -> SelectorBuilder {
        SelectorBuilder {
            parts: Vec::new(),
            current: Compound::new(),
            pending: None,
            invalid: false,
        }
    }

    pub(crate) fn invalidate(&mut self) {
        self.invalid = true;
    }

    pub(crate) fn set_tag(&mut self, name: String) {
        self.before_simple();
        // A compound has at most one type selector.
        if self.current.tag.is_some() {
            self.invalid = true;
        }
        self.current.tag = Some(name);
    }

    pub(crate) fn set_universal(&mut self) {
        self.before_simple();
        self.current.universal = true;
    }

    pub(crate) fn push_id(&mut self, id: String) {
        self.before_simple();
        self.current.ids.push(id);
    }

    pub(crate) fn push_class(&mut self, class: String) {
        self.before_simple();
        self.current.classes.push(class);
    }

    /// Emits the pending combinator, so that the next simple selector starts a new compound.
    fn before_simple(&mut self) {
        if let Some(combinator) = self.pending.take() {
            if self.current.is_empty() {
                // Nothing on the left of the combinator, as in `> p`.
                self.invalid = true;
                return;
            }
            self.flush_current();
            self.parts.push(SelectorPart::Combinator(combinator));
        }
    }

    pub(crate) fn push_combinator(&mut self, combinator: Combinator) {
        match (&self.pending, &combinator) {
            (Some(Combinator::Child), Combinator::Descendant) => {}
            (Some(Combinator::Child), Combinator::Child) => self.invalid = true,
            _ => self.pending = Some(combinator),
        }
    }

    fn flush_current(&mut self) {
        let done = std::mem::replace(&mut self.current, Compound::new());
        self.parts.push(SelectorPart::Compound(done));
    }

    /// `None` when the selector is invalid or empty.
    pub(crate) fn finish(mut self) -> Option<Selector> {
        // A `>` still pending has nothing on its right, as in `div >`.
        if self.invalid || self.pending == Some(Combinator::Child) {
            return None;
        }
        if !self.current.is_empty() {
            self.flush_current();
        }
        if self.parts.is_empty() {
            return None;
        }
        Some(Selector::from_parts(self.parts))
    }
}
