// Ported from starfish-rs crates/css/src/selector.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector model: plain data, without a link to the DOM.

/// One complex selector: a single entry of a selector list.
#[derive(Debug)]
pub struct Selector {
    /// Compounds and the combinators between them, in source order. Starts and ends with a compound.
    pub parts: Vec<SelectorPart>,
    pub specificity: Specificity,
    /// The box beside the content of the element that it styles instead of the element.
    pub pseudo: Option<PseudoElement>,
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
    /// `+`
    Next,
    /// `~`
    Later,
}

/// The simple selectors that apply to one element, as in `div.item#main`.
#[derive(Debug)]
pub struct Compound {
    /// Lowercase.
    pub tag: Option<String>,
    pub universal: bool,
    pub ids: Vec<String>,
    pub classes: Vec<String>,
    pub attrs: Vec<AttrTest>,
    pub pseudos: Vec<Pseudo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttrOp {
    /// `[a]`
    Exists,
    /// `=`
    Equals,
    /// `~=`
    Word,
    /// `|=`
    Dash,
    /// `^=`
    Prefix,
    /// `$=`
    Suffix,
    /// `*=`
    Contains,
}

#[derive(Debug)]
pub struct AttrTest {
    /// Lowercase.
    pub name: String,
    pub op: AttrOp,
    /// Empty for `Exists`.
    pub value: String,
    pub ignore_case: bool,
}

#[derive(Debug)]
pub enum Pseudo {
    /// Also `:scope`.
    Root,
    Empty,
    /// `an+b`, counted from 1. `:only-child` is two of these.
    Nth { a: i32, b: i32, of_type: bool, from_end: bool },
    Link,
    Checked,
    Disabled,
    Enabled,
    /// An empty text field with a `placeholder`.
    PlaceholderShown,
    /// None of these. One with a combinator is left out.
    // shortcut: `:not(a b)` matches all; upgrade when `Matcher` can take steps in a list.
    Not(Vec<Compound>),
    /// `:is()` and `:where()`: any of these. What is invalid or has a combinator is left out.
    Is(Vec<Compound>),
    /// Valid, but nothing here matches it, such as `:hover`.
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoElement {
    Before,
    After,
    /// Only its `content` counts, and only for a `<summary>`.
    Marker,
}

impl Compound {
    pub(crate) fn new() -> Compound {
        Compound {
            tag: None,
            universal: false,
            ids: Vec::new(),
            classes: Vec::new(),
            attrs: Vec::new(),
            pseudos: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.tag.is_none()
            && !self.universal
            && self.ids.is_empty()
            && self.classes.is_empty()
            && self.attrs.is_empty()
            && self.pseudos.is_empty()
    }
}

/// Counts of (ids, classes, types), compared in that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity {
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

impl Specificity {
    pub(crate) const ZERO: Specificity = Specificity { a: 0, b: 0, c: 0 };
    /// That of a class, an attribute or a pseudo-class.
    pub(crate) const CLASS: Specificity = Specificity { a: 0, b: 1, c: 0 };

    pub(crate) fn plus(self, other: Specificity) -> Specificity {
        Specificity {
            a: self.a.saturating_add(other.a),
            b: self.b.saturating_add(other.b),
            c: self.c.saturating_add(other.c),
        }
    }
}

impl Selector {
    /// The only compound, `None` if there is a combinator.
    pub(crate) fn into_compound(self) -> Option<Compound> {
        let mut parts = self.parts.into_iter();
        match (parts.next(), parts.next()) {
            (Some(SelectorPart::Compound(c)), None) => Some(c),
            _ => None,
        }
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
    specificity: Specificity,
    pseudo: Option<PseudoElement>,
    /// The name of the last pseudo-element, after which little is valid.
    element: Option<String>,
}

impl SelectorBuilder {
    pub(crate) fn new() -> SelectorBuilder {
        SelectorBuilder {
            parts: Vec::new(),
            current: Compound::new(),
            pending: None,
            invalid: false,
            specificity: Specificity::ZERO,
            pseudo: None,
            element: None,
        }
    }

    /// A type selector, `None` for `*`.
    pub(crate) fn set_type(&mut self, name: Option<String>) {
        self.before_simple(Specificity { a: 0, b: 0, c: u32::from(name.is_some()) });
        // It is the first of its compound.
        if !self.current.is_empty() {
            self.invalid = true;
        }
        self.current.universal = name.is_none();
        self.current.tag = name;
    }

    pub(crate) fn push_id(&mut self, id: String) {
        self.before_simple(Specificity { a: 1, b: 0, c: 0 });
        self.current.ids.push(id);
    }

    pub(crate) fn push_class(&mut self, class: String) {
        self.before_simple(Specificity::CLASS);
        self.current.classes.push(class);
    }

    pub(crate) fn push_attr(&mut self, test: AttrTest) {
        self.before_simple(Specificity::CLASS);
        self.current.attrs.push(test);
    }

    /// The pseudo-class `name`, which can take more than one test.
    pub(crate) fn push_pseudos(&mut self, name: &str, pseudos: Vec<Pseudo>, specificity: Specificity) {
        let Some(element) = self.element.take() else {
            self.before_simple(specificity);
            self.current.pseudos.extend(pseudos);
            return;
        };
        // As in Chrome. All that can be true of these boxes is a state that never is here.
        let valid = match element.as_str() {
            _ if matches!(name, "is" | "where") => true,
            "selection" => name == "window-inactive",
            _ if element == "part" || element.starts_with("-webkit-scrollbar") => {
                matches!(pseudos[..], [Pseudo::Never])
            }
            _ => false,
        };
        if !valid || self.pending.is_some() {
            self.invalid = true;
        }
        self.current.pseudos.push(Pseudo::Never);
        self.element = Some(element);
    }

    /// `pseudo` is `None` for one that has no box here.
    pub(crate) fn set_element(&mut self, name: String, pseudo: Option<PseudoElement>) {
        let inner = match self.element.take().as_deref() {
            None => false,
            Some("part" | "slotted") => true,
            Some("before" | "after") if name == "marker" => true,
            Some(_) => {
                self.invalid = true;
                true
            }
        };
        self.before_simple(Specificity { a: 0, b: 0, c: 1 });
        if self.current.is_empty() {
            self.current.universal = true;
        }
        if inner || pseudo.is_none() {
            self.current.pseudos.push(Pseudo::Never);
        }
        self.pseudo = pseudo;
        self.element = Some(name);
    }

    /// Emits the pending combinator, so that the next simple selector starts a new compound.
    fn before_simple(&mut self, specificity: Specificity) {
        // Nothing follows a pseudo-element.
        if self.element.is_some() {
            self.invalid = true;
        }
        self.specificity = self.specificity.plus(specificity);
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
            (None | Some(Combinator::Descendant), _) => self.pending = Some(combinator),
            (Some(_), Combinator::Descendant) => {}
            (Some(_), _) => self.invalid = true,
        }
    }

    fn flush_current(&mut self) {
        let mut done = std::mem::replace(&mut self.current, Compound::new());
        // What is kept has no room to grow: a vector has some for four more, which took most of the memory of a sheet.
        done.ids.shrink_to_fit();
        done.classes.shrink_to_fit();
        done.attrs.shrink_to_fit();
        done.pseudos.shrink_to_fit();
        self.parts.push(SelectorPart::Compound(done));
    }

    /// `None` when the selector is invalid or empty.
    pub(crate) fn finish(mut self) -> Option<Selector> {
        // A `>` still pending has nothing on its right, as in `div >`.
        if self.invalid || !matches!(self.pending, None | Some(Combinator::Descendant)) {
            return None;
        }
        if !self.current.is_empty() {
            self.flush_current();
        }
        if self.parts.is_empty() {
            return None;
        }
        self.parts.shrink_to_fit();
        Some(Selector { parts: self.parts, specificity: self.specificity, pseudo: self.pseudo })
    }
}
