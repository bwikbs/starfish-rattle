// Ported from starfish-rs crates/style/src/matching.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector matching against the DOM, from the root down.
//!
//! The original walks up from each element and backtracks. Here an element's marks come from its
//! parent's alone, so a page costs at most elements times selector parts however it is nested.

use starfish_css::{Combinator, Compound, Selector, SelectorPart};
use starfish_dom::{Document, NodeId};

/// Mark of a compound: the selector up to it matches with the compound on this element.
const HERE: u8 = 1;
/// The same with the compound on an ancestor.
const ABOVE: u8 = 2;

/// Whether `element` (an element node) matches `selector`.
pub fn matches(doc: &Document, element: NodeId, selector: &Selector) -> bool {
    let mut path = vec![element];
    let mut node = element;
    while let Some(p) = doc.parent(node).filter(|p| doc.tag_name(*p).is_some()) {
        path.push(p);
        node = p;
    }
    let mut hit = false;
    let mut above = vec![0; selector.parts.len()];
    for node in path.into_iter().rev() {
        let mut marks = vec![0; selector.parts.len()];
        hit = match_step(&Subject::new(doc, node), &selector.parts, &above, &mut marks);
        above = marks;
    }
    hit
}

/// What selectors ask of an element, looked up once.
pub(crate) struct Subject<'a> {
    tag: &'a str,
    id: Option<&'a str>,
    /// Sorted.
    classes: Vec<&'a str>,
}

impl<'a> Subject<'a> {
    pub(crate) fn new(doc: &'a Document, element: NodeId) -> Subject<'a> {
        let class = doc.get_attribute(element, "class").unwrap_or("");
        let mut classes: Vec<&'a str> = class.split_ascii_whitespace().collect();
        classes.sort();
        Subject {
            tag: doc.tag_name(element).unwrap_or(""),
            id: doc.get_attribute(element, "id"),
            classes,
        }
    }
}

/// Sets the element's `marks` for one selector (one per part, zero at first) from its parent's.
/// Returns whether the element matches the whole selector.
pub(crate) fn match_step(subject: &Subject, parts: &[SelectorPart], parent: &[u8], marks: &mut [u8]) -> bool {
    let mut hit = false;
    // Whether the parts before `i` match around this element.
    let mut left = true;
    for (i, part) in parts.iter().enumerate() {
        match part {
            SelectorPart::Compound(c) => {
                hit = left && compound_matches(subject, c);
                marks[i] = if hit { HERE } else { 0 } | if parent[i] != 0 { ABOVE } else { 0 };
            }
            // A combinator always follows a compound.
            SelectorPart::Combinator(Combinator::Child) => left = parent[i - 1] & HERE != 0,
            SelectorPart::Combinator(Combinator::Descendant) => left = parent[i - 1] != 0,
        }
    }
    hit
}

/// All simple selectors in `c` must hold (AND).
fn compound_matches(subject: &Subject, c: &Compound) -> bool {
    // `universal` and no tag impose no constraint. Tags are lowercase on both sides.
    c.tag.as_ref().is_none_or(|t| t == subject.tag)
        && c.ids.iter().all(|want| Some(want.as_str()) == subject.id)
        && c.classes.iter().all(|want| subject.classes.binary_search(&want.as_str()).is_ok())
}
