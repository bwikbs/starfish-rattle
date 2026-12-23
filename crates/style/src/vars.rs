//! Custom properties.

use std::collections::BTreeMap;
use std::rc::Rc;

use starfish_css::Component;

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

/// The most bytes that a value has, and all that is put in for a `var()` in it.
#[allow(dead_code)] // For VARS.
pub(crate) const MAX_VALUE: usize = 64 * 1024;

/// `raw` with the values of its `var()`s in their place. `None` makes the property `unset`.
/// Adds what it makes to `spent`.
// shortcut: always `None`, and nothing calls it; VARS fills it in.
#[allow(dead_code)]
pub(crate) fn substitute(_raw: &str, _props: Option<&CustomProps>, _spent: &mut usize) -> Option<String> {
    None
}

/// The last properties and result for each declaration with a `var()`, by its place in the cascade.
#[derive(Default)]
#[allow(dead_code)]
pub(crate) struct VarCache {
    read: BTreeMap<usize, (Option<Rc<CustomProps>>, Option<Rc<Vec<Component>>>)>,
    spent: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_properties_hide_those_around() {
        let own = |all: &[(&str, Option<&str>)]| -> Vec<(String, Option<String>)> {
            all.iter().map(|(n, v)| (n.to_string(), v.map(|v| v.to_string()))).collect()
        };
        let around = CustomProps { own: own(&[("--a", Some("1")), ("--b", Some("2")), ("--c", Some("3"))]), around: None };
        let p = CustomProps { own: own(&[("--b", None), ("--c", Some("4"))]), around: Some(Rc::new(around)) };
        assert_eq!(["--a", "--b", "--c", "--d"].map(|n| p.get(n)), [Some("1"), None, Some("4"), None]);
    }
}
