// Ported from starfish-rs crates/style/src/matching.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector matching against the DOM, from the root down.
//!
//! The original walks up from each element and backtracks. Here an element's hits come from those of
//! its ancestors, so a page costs at most elements times compounds however it is nested. An index by
//! id, class and tag spares an element most compounds that can't match it.

use std::collections::BTreeMap;

use starfish_css::{Combinator, Compound, Selector, SelectorPart, Specificity};
use starfish_dom::{Document, NodeId};

/// Whether `element` (an element node) matches `selector`.
pub fn matches(doc: &Document, element: NodeId, selector: &Selector) -> bool {
    let mut path = vec![element];
    let mut node = element;
    while let Some(p) = doc.parent(node).filter(|p| doc.tag_name(*p).is_some()) {
        path.push(p);
        node = p;
    }
    let mut matcher = Matcher::default();
    matcher.add(0, selector);
    let mut hit = false;
    for node in path.into_iter().rev() {
        let hits = matcher.hits(&Subject::new(doc, node));
        hit = !matcher.matched_rules(&hits).is_empty();
        matcher.enter(matcher.marks(&hits));
    }
    hit
}

/// What selectors ask of an element, looked up once. Siblings with equal ones match the same.
#[derive(PartialEq)]
pub(crate) struct Subject<'a> {
    tag: &'a str,
    id: Option<&'a str>,
    /// Sorted, each once.
    classes: Vec<&'a str>,
}

impl<'a> Subject<'a> {
    pub(crate) fn new(doc: &'a Document, element: NodeId) -> Subject<'a> {
        let class = doc.get_attribute(element, "class").unwrap_or("");
        let mut classes: Vec<&'a str> = class.split_ascii_whitespace().collect();
        classes.sort();
        classes.dedup();
        Subject {
            tag: doc.tag_name(element).unwrap_or(""),
            id: doc.get_attribute(element, "id"),
            classes,
        }
    }
}

/// A compound of a selector. The one on its left is the step before it.
struct Step<'a> {
    compound: &'a Compound,
    /// Between it and the one on its left, `None` for the first.
    combinator: Option<&'a Combinator>,
    /// The rule and the specificity of the selector, if this is its last compound.
    ends: Option<(usize, Specificity)>,
}

/// The selectors of all rules, and where their compounds match on the path to the current element.
#[derive(Default)]
pub(crate) struct Matcher<'a> {
    steps: Vec<Step<'a>>,
    /// Each step is in one of these, by the first it has: an id, a class, a tag or nothing.
    by_id: BTreeMap<&'a str, Vec<usize>>,
    by_class: BTreeMap<&'a str, Vec<usize>>,
    by_tag: BTreeMap<&'a str, Vec<usize>>,
    others: Vec<usize>,
    /// The marks of each element entered and not left.
    path: Vec<Marks>,
}

/// Where steps match, as seen from an element's children: a (here, above) pair for each 64 steps, with
/// one bit for each. `here` is on the element, `above` on an ancestor of it.
// Bits, because each open element has them: a list of hits takes far more on a deep page that most
// selectors match.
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
    pub(crate) fn add(&mut self, rule: usize, selector: &'a Selector) {
        let mut combinator = None;
        for part in &selector.parts {
            let compound = match part {
                SelectorPart::Compound(c) => c,
                SelectorPart::Combinator(c) => {
                    combinator = Some(c);
                    continue;
                }
            };
            let steps = match (compound.ids.first(), compound.classes.first(), &compound.tag) {
                (Some(id), _, _) => self.by_id.entry(id).or_default(),
                (_, Some(class), _) => self.by_class.entry(class).or_default(),
                (_, _, Some(tag)) => self.by_tag.entry(tag).or_default(),
                _ => &mut self.others,
            };
            steps.push(self.steps.len());
            self.steps.push(Step { compound, combinator, ends: None });
        }
        if let Some(last) = self.steps.last_mut() {
            last.ends = Some((rule, selector.specificity));
        }
    }

    /// The steps that match on `subject`, a child of the element entered last. Sorted.
    pub(crate) fn hits(&self, subject: &Subject) -> Vec<usize> {
        let mut hits = Vec::new();
        self.collect(subject, &self.others, &mut hits);
        if let Some(steps) = self.by_tag.get(subject.tag) {
            self.collect(subject, steps, &mut hits);
        }
        if let Some(steps) = subject.id.and_then(|id: &str| self.by_id.get(id)) {
            self.collect(subject, steps, &mut hits);
        }
        for class in &subject.classes {
            if let Some(steps) = self.by_class.get(class) {
                self.collect(subject, steps, &mut hits);
            }
        }
        hits.sort();
        hits
    }

    fn collect(&self, subject: &Subject, steps: &[usize], hits: &mut Vec<usize>) {
        let parent = self.path.last();
        for &i in steps {
            let step = &self.steps[i];
            let left = match step.combinator {
                None => true,
                Some(Combinator::Child) => parent.is_some_and(|p| p.here(i - 1)),
                Some(Combinator::Descendant) => parent.is_some_and(|p| p.here(i - 1) || p.above(i - 1)),
            };
            if left && compound_matches(subject, step.compound) {
                hits.push(i);
            }
        }
    }

    /// The rules of the selectors that end in `hits`, with the highest specificity of each. Sorted.
    pub(crate) fn matched_rules(&self, hits: &[usize]) -> Vec<(usize, Specificity)> {
        let mut rules: Vec<(usize, Specificity)> = Vec::new();
        for &i in hits {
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
        let mut marks = match self.path.last() {
            Some(parent) => parent.0.iter().map(|&(here, above)| (0, here | above)).collect(),
            None => vec![(0, 0); self.steps.len().div_ceil(64)],
        };
        for &i in hits {
            marks[i / 64].0 |= 1 << (i % 64);
        }
        Marks(marks)
    }

    pub(crate) fn enter(&mut self, marks: Marks) {
        self.path.push(marks);
    }

    #[cfg(test)]
    pub(crate) fn kept_bytes(&self) -> usize {
        self.path.iter().map(|m| m.0.capacity() * std::mem::size_of::<(u64, u64)>()).sum()
    }

    /// Returns the marks of the element it leaves.
    pub(crate) fn leave(&mut self) -> Option<Marks> {
        self.path.pop()
    }
}

/// All simple selectors in `c` must hold (AND).
fn compound_matches(subject: &Subject, c: &Compound) -> bool {
    // `universal` and no tag impose no constraint. Tags are lowercase on both sides.
    c.tag.as_ref().is_none_or(|t| t == subject.tag)
        && c.ids.iter().all(|want| Some(want.as_str()) == subject.id)
        && c.classes.iter().all(|want| subject.classes.binary_search(&want.as_str()).is_ok())
}
