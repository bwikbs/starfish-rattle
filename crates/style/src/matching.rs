// Ported from starfish-rs crates/style/src/matching.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector matching against the DOM, from the root down.
//!
//! The original walks up from each element and backtracks. Here an element's hits come from those of
//! its ancestors and of the siblings before it, so a page costs at most elements times compounds however it
//! is nested. An index by id, class, tag and attribute spares an element most compounds that can't match it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use starfish_css::{
    AttrOp, AttrTest, Combinator, Compound, Pseudo, PseudoElement, Selector, SelectorPart, Specificity,
};
use starfish_dom::{Document, Mode, NodeId, NodeKind};

use crate::hints;

/// Whether `element` (an element node) matches `selector`. Never for one with a pseudo-element.
pub fn matches(doc: &Document, element: NodeId, selector: &Selector) -> bool {
    let mut path = vec![element];
    let mut node = element;
    while let Some(p) = doc.parent(node).filter(|p| doc.tag_name(*p).is_some()) {
        path.push(p);
        node = p;
    }
    let mut matcher = Matcher::new(doc.mode == Mode::Quirks);
    matcher.add(0, selector);
    let mut hit = false;
    for node in path.into_iter().rev() {
        // First the siblings before it, which `+` and `~` ask for.
        let mut at = doc.parent(node).and_then(|p| doc.first_child(p));
        while let Some(sibling) = at {
            if doc.tag_name(sibling).is_some() {
                matcher.visit(doc, sibling);
                let subject = matcher.subject(doc, sibling);
                let hits = matcher.hits(doc, sibling, &subject);
                hit = !matcher.matched_rules(&hits, None).is_empty();
                matcher.enter(matcher.marks(&hits), &subject);
                if sibling == node {
                    break;
                }
                matcher.leave();
            }
            at = doc.next_sibling(sibling);
        }
    }
    hit
}

/// The name of an id or class. In quirks mode upper and lower case are the same.
fn name(s: &str, quirks: bool) -> Cow<'_, str> {
    if quirks && s.bytes().any(|b| b.is_ascii_uppercase()) {
        return Cow::Owned(s.to_ascii_lowercase());
    }
    Cow::Borrowed(s)
}

/// All that decides the style of an element but for its place in the document, looked up once.
#[derive(PartialEq)]
pub(crate) struct Subject<'a> {
    pub tag: &'a str,
    id: Option<Cow<'a, str>>,
    /// Sorted, each once.
    classes: Vec<Cow<'a, str>>,
    /// The attributes it has of those that a selector asks for, by name.
    attrs: Vec<(&'a str, &'a str)>,
    empty: bool,
    link: bool,
    checked: bool,
    placeholder: bool,
    /// `None` if it can't be, or no selector asks.
    disabled: Option<bool>,
    /// The `style` attribute.
    pub style: Option<&'a str>,
    /// The presentational attributes that count on this element, with their values.
    pub hints: Vec<(&'static str, &'a str)>,
}

impl Subject<'_> {
    /// Whether the two declare the same themselves.
    pub(crate) fn declares_like(&self, other: &Subject) -> bool {
        self.tag == other.tag && self.style == other.style && self.hints == other.hints
    }
}

/// What the selectors ask for besides tags, ids and classes. The rest is not looked up.
#[derive(Default)]
struct Uses<'a> {
    attrs: BTreeSet<&'a str>,
    link: bool,
    checked: bool,
    placeholder: bool,
    disabled: bool,
    empty: bool,
    nth: bool,
    next: bool,
    later: bool,
}

impl<'a> Uses<'a> {
    fn add(&mut self, compound: &'a Compound) {
        for test in &compound.attrs {
            self.attrs.insert(&test.name);
        }
        for pseudo in &compound.pseudos {
            match pseudo {
                Pseudo::Root | Pseudo::Never => {}
                Pseudo::Empty => self.empty = true,
                Pseudo::Nth { .. } => self.nth = true,
                Pseudo::Link => self.link = true,
                Pseudo::Checked => self.checked = true,
                Pseudo::PlaceholderShown => self.placeholder = true,
                Pseudo::Disabled | Pseudo::Enabled => self.disabled = true,
                Pseudo::Not(list) | Pseudo::Is(list) => {
                    for inner in list {
                        self.add(inner);
                    }
                }
            }
        }
    }
}

/// A compound of a selector. The one on its left is the step before it.
struct Step<'a> {
    /// `None` if it asks for one thing, which the index has checked. That spares a look at the sheet.
    compound: Option<&'a Compound>,
    /// Between it and the one on its left, `None` for the first.
    combinator: Option<&'a Combinator>,
    /// The rule and the specificity of the selector, if this is its last compound.
    ends: Option<(usize, Specificity)>,
    /// What the selector styles instead of the element.
    pseudo: Option<PseudoElement>,
}

/// Something that an element needs to match a compound, and by which the compound is found.
enum Key<'a> {
    Id(&'a str),
    Class(&'a str),
    /// An attribute and its whole value.
    Value(&'a str, &'a str),
    Tag(&'a str),
    Attr(&'a str),
    None,
}

fn key(compound: &Compound) -> Key<'_> {
    if let Some(id) = compound.ids.first() {
        return Key::Id(id);
    }
    if let Some(class) = compound.classes.first() {
        return Key::Class(class);
    }
    if let Some(test) = compound.attrs.iter().find(|t| t.op == AttrOp::Equals && !t.ignore_case) {
        return Key::Value(&test.name, &test.value);
    }
    if let Some(tag) = &compound.tag {
        return Key::Tag(tag);
    }
    if let Some(test) = compound.attrs.first() {
        return Key::Attr(&test.name);
    }
    // As in `:where(.a)`.
    let inner = compound.pseudos.iter().find_map(|p| match p {
        Pseudo::Is(list) if list.len() == 1 => list.first(),
        _ => None,
    });
    inner.map_or(Key::None, key)
}

/// The place of an element among its siblings, from 1: from the start and from the end.
#[derive(Default, Clone, Copy)]
struct Place {
    any: [usize; 2],
    of_type: [usize; 2],
}

/// The elements among some siblings: how many the current is and how many there are.
struct Counts<'a> {
    any: [usize; 2],
    of_type: BTreeMap<&'a str, [usize; 2]>,
}

/// An element entered and not left, as its children see it. The first is the document.
#[derive(Default)]
struct Level<'a> {
    /// `None` for the document.
    marks: Option<Marks>,
    /// Of the child left last.
    previous: Option<Marks>,
    /// The steps that match on a child left, with one bit for each. Empty for none.
    earlier: Vec<u64>,
    /// Of its children, `None` before the first.
    counts: Option<Counts<'a>>,
    /// Whether it is a disabled <fieldset>, and whether it is in one.
    disables: bool,
    disabled: bool,
    /// Whether a child was a <legend>.
    legend: bool,
}

/// The selectors of all rules, and where their compounds match on the path to the current element.
pub(crate) struct Matcher<'a> {
    steps: Vec<Step<'a>>,
    /// Each step is in one of these, by its `Key`.
    by_id: BTreeMap<Cow<'a, str>, Vec<usize>>,
    by_class: BTreeMap<Cow<'a, str>, Vec<usize>>,
    by_value: BTreeMap<(&'a str, &'a str), Vec<usize>>,
    by_tag: BTreeMap<&'a str, Vec<usize>>,
    by_attr: BTreeMap<&'a str, Vec<usize>>,
    others: Vec<usize>,
    uses: Uses<'a>,
    /// Never empty.
    path: Vec<Level<'a>>,
    /// Of the element visited last.
    place: Place,
    /// Whether that one is in a disabled <fieldset>, and not in the first <legend> of it.
    disabled: bool,
    /// For `name`.
    quirks: bool,
}

/// Where steps match, as seen from an element's children: a (here, above) pair for each 64 steps, with
/// one bit for each. `here` is on the element, `above` on an ancestor of it.
// Bits, because each open element has them: a list of hits takes far more on a deep page that most
// selectors match.
#[derive(PartialEq)]
pub(crate) struct Marks(Vec<(u64, u64)>);

impl Marks {
    fn here(&self, step: usize) -> bool {
        self.0[step / 64].0 >> (step % 64) & 1 != 0
    }

    fn above(&self, step: usize) -> bool {
        self.0[step / 64].1 >> (step % 64) & 1 != 0
    }
}

impl<'a> Matcher<'a> {
    pub(crate) fn new(quirks: bool) -> Matcher<'a> {
        Matcher {
            steps: Vec::new(),
            by_id: BTreeMap::new(),
            by_class: BTreeMap::new(),
            by_value: BTreeMap::new(),
            by_tag: BTreeMap::new(),
            by_attr: BTreeMap::new(),
            others: Vec::new(),
            uses: Uses::default(),
            path: vec![Level::default()],
            place: Place::default(),
            disabled: false,
            quirks,
        }
    }

    pub(crate) fn add(&mut self, rule: usize, selector: &'a Selector) {
        let never = |part: &SelectorPart| match part {
            SelectorPart::Compound(c) => c.pseudos.iter().any(|p| matches!(p, Pseudo::Never)),
            SelectorPart::Combinator(_) => false,
        };
        if selector.parts.iter().any(never) {
            return;
        }
        let mut combinator = None;
        for part in &selector.parts {
            let compound = match part {
                SelectorPart::Compound(c) => c,
                SelectorPart::Combinator(c) => {
                    self.uses.next |= *c == Combinator::Next;
                    self.uses.later |= *c == Combinator::Later;
                    combinator = Some(c);
                    continue;
                }
            };
            self.uses.add(compound);
            let steps = match key(compound) {
                Key::Id(id) => self.by_id.entry(name(id, self.quirks)).or_default(),
                Key::Class(class) => self.by_class.entry(name(class, self.quirks)).or_default(),
                Key::Value(name, value) => self.by_value.entry((name, value)).or_default(),
                Key::Tag(tag) => self.by_tag.entry(tag).or_default(),
                Key::Attr(name) => self.by_attr.entry(name).or_default(),
                Key::None => &mut self.others,
            };
            let parts = compound.ids.len() + compound.classes.len() + usize::from(compound.tag.is_some());
            let more = parts > 1 || !compound.attrs.is_empty() || !compound.pseudos.is_empty();
            steps.push(self.steps.len());
            self.steps.push(Step { compound: more.then_some(compound), combinator, ends: None, pseudo: None });
        }
        if let Some(last) = self.steps.last_mut() {
            last.ends = Some((rule, selector.specificity));
            last.pseudo = selector.pseudo;
        }
    }

    /// `element`, the one visited last, as the selectors see it.
    pub(crate) fn subject(&self, doc: &'a Document, element: NodeId) -> Subject<'a> {
        let class = doc.get_attribute(element, "class").unwrap_or("");
        let mut classes: Vec<Cow<'a, str>> = class.split_ascii_whitespace().map(|c| name(c, self.quirks)).collect();
        classes.sort();
        classes.dedup();
        let tag = doc.tag_name(element).unwrap_or("");
        let mut attrs: Vec<(&'a str, &'a str)> = Vec::new();
        if let NodeKind::Element(e) = doc.kind(element) {
            for attr in &e.attrs {
                if self.uses.attrs.contains(attr.name.as_str()) {
                    attrs.push((&attr.name, &attr.value));
                }
            }
        }
        attrs.sort_by_key(|a| a.0);
        let has = |name: &str| doc.get_attribute(element, name).is_some();
        let kind = || doc.get_attribute(element, "type").unwrap_or("").to_ascii_lowercase();
        let button = || matches!(kind().as_str(), "checkbox" | "radio");
        let disabled = || match tag {
            "button" | "input" | "select" | "textarea" | "fieldset" => Some(has("disabled") || self.disabled),
            "optgroup" => Some(has("disabled")),
            "option" => {
                let group = doc.parent(element).filter(|p| doc.tag_name(*p) == Some("optgroup"));
                Some(has("disabled") || group.is_some_and(|p| doc.get_attribute(p, "disabled").is_some()))
            }
            _ => None,
        };
        let empty = || {
            let mut child = doc.first_child(element);
            while child.is_some_and(|n| matches!(doc.kind(n), NodeKind::Comment(_))) {
                child = child.and_then(|n| doc.next_sibling(n));
            }
            child.is_none()
        };
        // As in Chrome, where an empty `placeholder` will do. What HTML takes out of a value does not count.
        let blank = || {
            let value = doc.get_attribute(element, "value").unwrap_or("");
            match kind().as_str() {
                "date" | "time" | "month" | "week" | "datetime-local" | "range" | "color" | "checkbox" | "radio"
                | "file" | "hidden" | "submit" | "image" | "reset" | "button" => false,
                "number" => !value.parse::<f64>().is_ok_and(|n| n.is_finite()),
                "email" | "url" => value.trim_ascii().is_empty(),
                _ => value.bytes().all(|b| matches!(b, b'\n' | b'\r')),
            }
        };
        Subject {
            tag,
            id: doc.get_attribute(element, "id").map(|id| name(id, self.quirks)),
            classes,
            attrs,
            empty: self.uses.empty && empty(),
            link: self.uses.link && matches!(tag, "a" | "area") && has("href"),
            checked: self.uses.checked
                && ((tag == "input" && has("checked") && button()) || (tag == "option" && has("selected"))),
            placeholder: self.uses.placeholder
                && has("placeholder")
                && ((tag == "input" && blank()) || (tag == "textarea" && empty())),
            disabled: if self.uses.disabled { disabled() } else { None },
            style: doc.get_attribute(element, "style"),
            hints: hints::attributes(doc, element, tag),
        }
    }

    /// Whether siblings with equal subjects can match different selectors.
    pub(crate) fn tells_siblings_apart(&self) -> bool {
        self.uses.nth || self.uses.next || self.uses.later
    }

    /// Goes on to `element`, a child of the one entered last. Call it for each child, in order.
    pub(crate) fn visit(&mut self, doc: &'a Document, element: NodeId) {
        let Some(level) = self.path.last_mut() else { return };
        let tag = doc.tag_name(element).unwrap_or("");
        if self.uses.disabled {
            let first_legend = tag == "legend" && !level.legend;
            level.legend |= first_legend;
            self.disabled = level.disabled || (level.disables && !first_legend);
        }
        if !self.uses.nth {
            return;
        }
        let counts = level.counts.get_or_insert_with(|| {
            let mut counts = Counts { any: [0, 0], of_type: BTreeMap::new() };
            let mut at = doc.parent(element).and_then(|p| doc.first_child(p));
            while let Some(node) = at {
                if let Some(tag) = doc.tag_name(node) {
                    counts.any[1] += 1;
                    counts.of_type.entry(tag).or_insert([0, 0])[1] += 1;
                }
                at = doc.next_sibling(node);
            }
            counts
        });
        let next = |c: &mut [usize; 2]| {
            c[0] += 1;
            [c[0], (c[1] + 1).saturating_sub(c[0])]
        };
        self.place = Place { any: next(&mut counts.any), of_type: next(counts.of_type.entry(tag).or_insert([0, 0])) };
    }

    /// The steps that match on `element`, the one visited last. Sorted.
    pub(crate) fn hits(&self, doc: &Document, element: NodeId, subject: &Subject) -> Vec<usize> {
        let mut of_classes = Vec::new();
        for class in &subject.classes {
            if let Some(steps) = self.by_class.get(class) {
                of_classes.extend_from_slice(steps);
            }
        }
        // To look at the steps in their own order is far faster than class by class if there are many, as
        // neighbors are next to each other in memory.
        of_classes.sort();
        let candidate = Candidate { doc, element, subject, place: self.place, quirks: self.quirks };
        // To grow it for a reset with `*::before` took a third more time for all styles.
        let mut hits = Vec::with_capacity(16);
        self.collect(&candidate, &of_classes, &mut hits);
        self.collect(&candidate, &self.others, &mut hits);
        let tag = self.by_tag.get(subject.tag);
        let id = subject.id.as_ref().and_then(|id| self.by_id.get(id));
        for steps in [tag, id].into_iter().flatten() {
            self.collect(&candidate, steps, &mut hits);
        }
        for attr in &subject.attrs {
            for steps in [self.by_attr.get(attr.0), self.by_value.get(attr)].into_iter().flatten() {
                self.collect(&candidate, steps, &mut hits);
            }
        }
        hits.sort();
        hits
    }

    fn collect(&self, candidate: &Candidate, steps: &[usize], hits: &mut Vec<usize>) {
        let Some(level) = self.path.last() else { return };
        let parent = level.marks.as_ref();
        for &i in steps {
            let step = &self.steps[i];
            let left = match step.combinator {
                None => true,
                Some(Combinator::Child) => parent.is_some_and(|p| p.here(i - 1)),
                Some(Combinator::Descendant) => parent.is_some_and(|p| p.here(i - 1) || p.above(i - 1)),
                Some(Combinator::Next) => level.previous.as_ref().is_some_and(|p| p.here(i - 1)),
                Some(Combinator::Later) => {
                    level.earlier.get((i - 1) / 64).is_some_and(|word| word >> ((i - 1) % 64) & 1 != 0)
                }
            };
            if left && step.compound.is_none_or(|c| candidate.matches(c)) {
                hits.push(i);
            }
        }
    }

    /// Whether one of the selectors that end in `hits` is for a pseudo-element, and `counts` is true of its rule.
    pub(crate) fn any_pseudo_rule(&self, hits: &[usize], counts: impl Fn(usize) -> bool) -> bool {
        let steps = hits.iter().map(|i| &self.steps[*i]);
        steps.filter(|s| s.pseudo.is_some()).any(|s| s.ends.is_some_and(|(rule, _)| counts(rule)))
    }

    /// The rules for `pseudo` of the selectors that end in `hits`, with the highest specificity of each. Sorted.
    /// `None` is for the element itself.
    pub(crate) fn matched_rules(&self, hits: &[usize], pseudo: Option<PseudoElement>) -> Vec<(usize, Specificity)> {
        let mut rules: Vec<(usize, Specificity)> = Vec::new();
        for &i in hits.iter().filter(|i| self.steps[**i].pseudo == pseudo) {
            // The steps are in the order of the rules.
            match (self.steps[i].ends, rules.last_mut()) {
                (Some((rule, specificity)), Some(last)) if last.0 == rule => last.1 = last.1.max(specificity),
                (Some(end), _) => rules.push(end),
                (None, _) => {}
            }
        }
        rules
    }

    /// The marks of a child of the element entered last, from its hits.
    pub(crate) fn marks(&self, hits: &[usize]) -> Marks {
        let mut marks = match self.path.last().and_then(|level| level.marks.as_ref()) {
            Some(parent) => parent.0.iter().map(|&(here, above)| (0, here | above)).collect(),
            None => vec![(0, 0); self.steps.len().div_ceil(64)],
        };
        for &i in hits {
            marks[i / 64].0 |= 1 << (i % 64);
        }
        Marks(marks)
    }

    /// The marks of the child left last, for a sibling that nothing tells apart from it.
    pub(crate) fn take_previous(&mut self) -> Option<Marks> {
        self.path.last_mut()?.previous.take()
    }

    pub(crate) fn previous(&self) -> Option<&Marks> {
        self.path.last()?.previous.as_ref()
    }

    /// Goes into the element visited last.
    pub(crate) fn enter(&mut self, marks: Marks, subject: &Subject) {
        let disables = subject.tag == "fieldset" && subject.disabled == Some(true);
        self.path.push(Level { marks: Some(marks), disables, disabled: self.disabled, ..Level::default() });
    }

    #[cfg(test)]
    pub(crate) fn kept_bytes(&self) -> usize {
        let pairs = |m: &Option<Marks>| m.as_ref().map_or(0, |m| m.0.capacity()) * std::mem::size_of::<(u64, u64)>();
        self.path.iter().map(|l| pairs(&l.marks) + pairs(&l.previous) + l.earlier.capacity() * 8).sum()
    }

    /// Leaves the element entered last.
    pub(crate) fn leave(&mut self) {
        let left = self.path.pop().and_then(|level| level.marks);
        let (Some(marks), Some(level)) = (left, self.path.last_mut()) else { return };
        if self.uses.later {
            level.earlier.resize(marks.0.len(), 0);
            for (word, (here, _)) in level.earlier.iter_mut().zip(&marks.0) {
                *word |= here;
            }
        }
        level.previous = Some(marks);
    }
}

/// An element that compounds are tried on.
struct Candidate<'b, 'a> {
    doc: &'b Document,
    element: NodeId,
    subject: &'b Subject<'a>,
    place: Place,
    quirks: bool,
}

impl Candidate<'_, '_> {
    /// All simple selectors in `c` must hold (AND).
    fn matches(&self, c: &Compound) -> bool {
        let subject = self.subject;
        // `universal` and no tag impose no constraint. Tags are lowercase on both sides.
        c.tag.as_ref().is_none_or(|t| t == subject.tag)
            && c.ids.iter().all(|want| subject.id == Some(name(want, self.quirks)))
            && c.classes.iter().all(|want| subject.classes.binary_search(&name(want, self.quirks)).is_ok())
            && c.attrs.iter().all(|test| {
                subject.attrs.iter().find(|(name, _)| *name == test.name).is_some_and(|(_, v)| attr_matches(v, test))
            })
            && c.pseudos.iter().all(|pseudo| self.is(pseudo))
    }

    /// Recurses as deep as the parser lets functions nest.
    fn is(&self, pseudo: &Pseudo) -> bool {
        match pseudo {
            Pseudo::Root => self.doc.parent(self.element) == Some(self.doc.root()),
            Pseudo::Empty => self.subject.empty,
            Pseudo::Nth { a, b, of_type, from_end } => {
                let place = if *of_type { self.place.of_type } else { self.place.any };
                let (a, b) = (i64::from(*a), i64::from(*b));
                let distance = place[usize::from(*from_end)] as i64 - b;
                // `n` counts from 0.
                if a == 0 { distance == 0 } else { distance % a == 0 && distance / a >= 0 }
            }
            Pseudo::Link => self.subject.link,
            Pseudo::Checked => self.subject.checked,
            Pseudo::PlaceholderShown => self.subject.placeholder,
            Pseudo::Disabled => self.subject.disabled == Some(true),
            Pseudo::Enabled => self.subject.disabled == Some(false),
            Pseudo::Not(list) => !list.iter().any(|c| self.matches(c)),
            Pseudo::Is(list) => list.iter().any(|c| self.matches(c)),
            Pseudo::Never => false,
        }
    }
}

fn attr_matches(value: &str, test: &AttrTest) -> bool {
    let want = test.value.as_bytes();
    // An empty part is in no value (Selectors 4, 6.2).
    let some = !want.is_empty();
    let same = |s: &[u8]| if test.ignore_case { s.eq_ignore_ascii_case(want) } else { s == want };
    let value = value.as_bytes();
    let (len, max) = (want.len(), value.len());
    match test.op {
        AttrOp::Exists => true,
        AttrOp::Equals => same(value),
        AttrOp::Word => some && value.split(|b| b.is_ascii_whitespace()).any(same),
        AttrOp::Dash => value.get(..len).is_some_and(same) && matches!(value.get(len), None | Some(b'-')),
        AttrOp::Prefix => some && value.get(..len).is_some_and(same),
        AttrOp::Suffix => some && len <= max && same(&value[max - len..]),
        AttrOp::Contains => some && value.windows(len).any(same),
    }
}
