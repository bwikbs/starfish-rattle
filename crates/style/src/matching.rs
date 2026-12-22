// Ported from starfish-rs crates/style/src/matching.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector matching against the DOM, from the root down.
//!
//! The original walks up from each element and backtracks. Here an element's hits come from those of
//! its ancestors, so a page costs at most elements times compounds however it is nested. An index by
//! id, class and tag spares an element most compounds that can't match it.

use std::collections::BTreeMap;

use starfish_css::{Combinator, Compound, Selector, SelectorPart, Specificity};
use starfish_dom::{Document, NodeId};

use crate::hints;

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

/// All of an element that decides its style, looked up once. Siblings with equal ones share a style.
#[derive(PartialEq)]
pub(crate) struct Subject<'a> {
    pub tag: &'a str,
    id: Option<&'a str>,
    /// Sorted, each once.
    classes: Vec<&'a str>,
    /// The `style` attribute.
    pub style: Option<&'a str>,
    /// The presentational attributes that count on this element, with their values.
    pub hints: Vec<(&'static str, &'a str)>,
}

impl<'a> Subject<'a> {
    pub(crate) fn new(doc: &'a Document, element: NodeId) -> Subject<'a> {
        let class = doc.get_attribute(element, "class").unwrap_or("");
        let mut classes: Vec<&'a str> = class.split_ascii_whitespace().collect();
        classes.sort();
        classes.dedup();
        let tag = doc.tag_name(element).unwrap_or("");
        Subject {
            tag,
            id: doc.get_attribute(element, "id"),
            classes,
            style: doc.get_attribute(element, "style"),
            hints: hints::attributes(doc, element, tag),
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

/// A set of steps, such as those that match on an element, with one bit for each step.
pub(crate) struct Hits(Vec<u64>);

impl Hits {
    fn add(&mut self, steps: &[usize]) {
        for &i in steps {
            self.0[i / 64] |= 1 << (i % 64);
        }
    }

    /// Asks in ascending order.
    fn retain(&mut self, keep: impl Fn(usize) -> bool) {
        for (i, word) in self.0.iter_mut().enumerate() {
            let mut rest = *word;
            while rest != 0 {
                let bit = rest.trailing_zeros();
                rest &= rest - 1;
                if !keep(i * 64 + bit as usize) {
                    *word &= !(1 << bit);
                }
            }
        }
    }

    /// In ascending order.
    pub(crate) fn each(&self, mut f: impl FnMut(usize)) {
        for (i, &word) in self.0.iter().enumerate() {
            let mut rest = word;
            while rest != 0 {
                f(i * 64 + rest.trailing_zeros() as usize);
                rest &= rest - 1;
            }
        }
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
            let parts = compound.ids.len() + compound.classes.len() + usize::from(compound.tag.is_some());
            steps.push(self.steps.len());
            self.steps.push(Step { compound: (parts > 1).then_some(compound), combinator, ends: None });
        }
        if let Some(last) = self.steps.last_mut() {
            last.ends = Some((rule, selector.specificity));
        }
    }

    /// `parent` is the element entered last, and `i` is from the index.
    // Inlined in both loops of `hits`, because a call for each step costs ordinary pages a tenth of their time.
    #[inline(always)]
    fn step_matches(&self, parent: Option<&Marks>, subject: &Subject, i: usize) -> bool {
        let step = &self.steps[i];
        let left = match step.combinator {
            None => true,
            Some(Combinator::Child) => parent.is_some_and(|p| p.here(i - 1)),
            Some(Combinator::Descendant) => parent.is_some_and(|p| p.here(i - 1) || p.above(i - 1)),
        };
        left && step.compound.is_none_or(|c| compound_matches(subject, c))
    }

    /// The steps that match on `subject`, a child of the element entered last.
    pub(crate) fn hits(&self, subject: &Subject) -> Hits {
        let parent = self.path.last();
        let mut hits = Hits(vec![0; self.steps.len().div_ceil(64)]);
        for class in &subject.classes {
            if let Some(steps) = self.by_class.get(class) {
                hits.add(steps);
            }
        }
        // Only now, in the order of the steps. With many classes that is far faster than class by class, as
        // neighbors are next to each other in memory.
        hits.retain(|i: usize| self.step_matches(parent, subject, i));
        let tag = self.by_tag.get(subject.tag);
        let id = subject.id.and_then(|id: &str| self.by_id.get(id));
        for steps in [Some(&self.others), tag, id].into_iter().flatten() {
            for &i in steps {
                if self.step_matches(parent, subject, i) {
                    hits.add(&[i]);
                }
            }
        }
        hits
    }

    /// The rules of the selectors that end in `hits`, with the highest specificity of each. Sorted.
    pub(crate) fn matched_rules(&self, hits: &Hits) -> Vec<(usize, Specificity)> {
        let mut rules: Vec<(usize, Specificity)> = Vec::new();
        // The steps are in the order of the rules.
        hits.each(|i: usize| match (self.steps[i].ends, rules.last_mut()) {
            (Some((rule, specificity)), Some(last)) if last.0 == rule => last.1 = last.1.max(specificity),
            (Some(end), _) => rules.push(end),
            (None, _) => {}
        });
        rules
    }

    /// The marks of a child of the element entered last, from its hits.
    pub(crate) fn marks(&self, hits: &Hits) -> Marks {
        Marks(match self.path.last() {
            Some(parent) => hits.0.iter().zip(&parent.0).map(|(&hit, &(here, above))| (hit, here | above)).collect(),
            None => hits.0.iter().map(|&hit| (hit, 0)).collect(),
        })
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
