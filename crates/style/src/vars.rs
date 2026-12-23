//! Custom properties.

use std::rc::Rc;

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
