//! The insertion modes of tables (HTML 13.2.6.4.9 to 13.2.6.4.15).
//!
//! The standard keeps the mode in a variable. Here it is read off the open elements after each tag,
//! as its "reset the insertion mode appropriately" does, because it never says anything else.

use super::{Token, TreeBuilder, holds_html_in_svg};
use starfish_dom::NodeId;

/// The part of a table that the open elements are in.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Part {
    #[default]
    None,
    Table,
    Columns,
    /// `<tbody>`, `<thead>` or `<tfoot>`
    Body,
    Row,
    Caption,
    /// `<td>` or `<th>`
    Td,
    /// Right in a `<template>`, which can hold any part.
    Template,
}

#[derive(Default)]
pub(super) struct Tables {
    /// Whether there was a `<table>` or a `<template>`. Without one there is no part to look for.
    pub(super) any: bool,
    part: Part,
    /// Whether what is inserted into a table, but not into a cell, goes before the table
    /// ("foster parenting").
    before_table: bool,
    /// The characters right in a table since the last other token.
    text: String,
}

const BODIES: &[&str] = &["tbody", "tfoot", "thead"];

/// Whether text and other elements can't be children of this one.
fn holds_no_text(tag: Option<&str>) -> bool {
    matches!(tag, Some("table" | "tbody" | "tfoot" | "thead" | "tr"))
}

impl TreeBuilder {
    pub(super) fn find_table_part(&mut self) {
        self.tables.part = Part::None;
        if !self.tables.any {
            return;
        }
        for i in self.html_from_the_top() {
            let part = match self.doc.tag_name(self.open[i]) {
                Some("table") => Part::Table,
                Some("colgroup") => Part::Columns,
                Some("tbody" | "tfoot" | "thead") => Part::Body,
                Some("tr") => Part::Row,
                Some("caption") => Part::Caption,
                Some("td" | "th") => Part::Td,
                Some("template") => Part::Template,
                _ => continue,
            };
            self.tables.part = part;
            return;
        }
    }

    /// Where in `open` there are elements of HTML, the innermost first. An element of SVG is another
    /// one than that of HTML with its name.
    fn html_from_the_top(&self) -> Vec<usize> {
        let mut found = Vec::new();
        let mut in_svg = self.in_svg(&self.open);
        for (i, &n) in self.open.iter().enumerate().rev() {
            let tag = self.doc.tag_name(n);
            in_svg |= tag.is_some_and(holds_html_in_svg) && self.in_svg(&self.open[..i]);
            if in_svg {
                in_svg = tag != Some("svg");
            } else {
                found.push(i);
            }
        }
        found
    }

    pub(super) fn in_body_or_table(&mut self, token: Token) {
        if let Token::Character(c) = token {
            let part = self.tables.part;
            if matches!(part, Part::Table | Part::Body | Part::Row)
                && holds_no_text(self.doc.tag_name(self.current()))
                && !self.in_svg(&self.open)
            {
                if c != '\0' {
                    self.tables.text.push(c);
                }
                return;
            }
            if part == Part::Columns && !c.is_ascii_whitespace() && self.leaves_columns() {
                return self.in_body_or_table(token);
            }
            return self.in_body(token);
        }
        self.end_table_text();
        if self.leaves_svg(&token) {
            return;
        }
        // An end tag that closes nothing in SVG is one of HTML.
        if self.in_svg(&self.open) && !matches!(token, Token::EndTag { .. }) {
            return self.in_body(token);
        }
        let token = match self.tables.part {
            Part::None => Some(token),
            Part::Template => self.in_template(token),
            Part::Td => self.in_cell(token),
            Part::Caption => self.in_caption(token),
            Part::Columns => self.in_columns(token),
            Part::Row => self.in_row(token),
            Part::Body => self.in_table_body(token),
            Part::Table => self.in_table(token),
        };
        if let Some(token) = token {
            self.tables.before_table =
                matches!(self.tables.part, Part::Table | Part::Body | Part::Row);
            self.in_body(token);
            self.tables.before_table = false;
        }
    }

    /// Insert the text that was right in a table: before the table, unless it is only whitespace.
    pub(super) fn end_table_text(&mut self) {
        if self.tables.text.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.tables.text);
        if text.contains(|c: char| !c.is_ascii_whitespace()) {
            self.tables.before_table = true;
            if !self.formatting_is_open {
                self.reopen_formatting();
            }
        }
        self.insert_text(&text);
        self.tables.before_table = false;
    }

    /// Where a child of `parent` goes: the parent and what follows it there.
    pub(super) fn place_in(&self, parent: NodeId) -> (NodeId, Option<NodeId>) {
        if !self.tables.before_table || !holds_no_text(self.doc.tag_name(parent)) {
            return (parent, None);
        }
        let holds = |n: &NodeId| matches!(self.doc.tag_name(*n), Some("table" | "template"));
        let Some(i) = self.open.iter().rposition(holds) else {
            return (parent, None);
        };
        let table = self.open[i];
        if self.doc.tag_name(table) == Some("template") {
            return (table, None);
        }
        match self.doc.parent(table) {
            Some(above) => (above, Some(table)),
            None => (self.open[i.saturating_sub(1)], None),
        }
    }

    /// The token again, after the open elements have changed.
    fn again(&mut self, token: Token) -> Option<Token> {
        self.find_table_part();
        self.in_body_or_table(token);
        None
    }

    fn in_table_scope(&self, names: &[&str]) -> bool {
        for i in self.html_from_the_top() {
            match self.doc.tag_name(self.open[i]) {
                Some(tag) if names.contains(&tag) => return true,
                Some("html" | "table" | "template") => return false,
                _ => {}
            }
        }
        false
    }

    /// Close what is open inside the innermost of these.
    fn back_to(&mut self, names: &[&str]) {
        for i in self.html_from_the_top() {
            let tag = self.doc.tag_name(self.open[i]).unwrap_or("html");
            if names.contains(&tag) || matches!(tag, "html" | "template") {
                return self.open.truncate(i + 1);
            }
        }
    }

    fn close_cell(&mut self) {
        self.back_to(&["td", "th"]);
        self.open.pop();
    }

    fn in_table(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                match name.as_str() {
                    "caption" | "colgroup" | "tbody" | "tfoot" | "thead" => {
                        self.back_to(&["table"]);
                        self.open_element(&name, attrs);
                        return None;
                    }
                    "col" | "td" | "th" | "tr" => {
                        self.back_to(&["table"]);
                        self.open_element(
                            if name == "col" { "colgroup" } else { "tbody" },
                            Vec::new(),
                        );
                        return self.again(Token::StartTag {
                            name,
                            attrs,
                            self_closing,
                        });
                    }
                    "table" => {
                        if !self.in_table_scope(&["table"]) {
                            return None;
                        }
                        self.close_element("table");
                        return self.again(Token::StartTag {
                            name,
                            attrs,
                            self_closing,
                        });
                    }
                    "script" | "style" | "template" => {
                        self.open_element(&name, attrs);
                        return None;
                    }
                    "input" => {
                        let is_hidden = |a: &starfish_dom::Attr| {
                            a.name == "type" && a.value.eq_ignore_ascii_case("hidden")
                        };
                        if attrs.iter().any(is_hidden) {
                            self.insert_element(&name, attrs);
                            return None;
                        }
                    }
                    "form" => {
                        if self.form.is_none() && !self.open_has("template") {
                            self.form = Some(self.insert_element(&name, attrs));
                        }
                        return None;
                    }
                    _ => {}
                }
                Some(Token::StartTag {
                    name,
                    attrs,
                    self_closing,
                })
            }
            Token::EndTag { ref name } => match name.as_str() {
                "table" => {
                    if self.in_table_scope(&["table"]) {
                        self.close_element("table");
                    }
                    None
                }
                "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot"
                | "th" | "thead" | "tr" => None,
                _ => Some(token),
            },
            other => Some(other),
        }
    }

    fn in_table_body(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::StartTag { name, attrs, .. } if name == "tr" => {
                self.back_to(BODIES);
                self.open_element("tr", attrs);
                None
            }
            Token::StartTag { ref name, .. } if name == "td" || name == "th" => {
                self.back_to(BODIES);
                self.open_element("tr", Vec::new());
                self.again(token)
            }
            Token::EndTag { ref name } if BODIES.contains(&name.as_str()) => {
                if self.in_table_scope(&[name.as_str()]) {
                    self.back_to(BODIES);
                    self.open.pop();
                }
                None
            }
            Token::EndTag { ref name } if name == "tr" => None,
            token if ends_part(&token) => {
                self.back_to(BODIES);
                self.open.pop();
                self.again(token)
            }
            token => self.in_table(token),
        }
    }

    fn in_row(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::StartTag { name, attrs, .. } if name == "td" || name == "th" => {
                self.back_to(&["tr"]);
                self.open_element(&name, attrs);
                None
            }
            Token::EndTag { ref name }
                if BODIES.contains(&name.as_str()) && !self.in_table_scope(&[name.as_str()]) =>
            {
                None
            }
            token if ends_row(&token) => {
                self.back_to(&["tr"]);
                self.open.pop();
                if matches!(&token, Token::EndTag { name } if name == "tr") {
                    return None;
                }
                self.again(token)
            }
            token => self.in_table(token),
        }
    }

    fn in_cell(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::EndTag { ref name } => match name.as_str() {
                "td" | "th" => {
                    if self.in_table_scope(&[name.as_str()]) {
                        self.close_element(name);
                    }
                    None
                }
                "body" | "caption" | "col" | "colgroup" | "html" => None,
                "table" | "tbody" | "tfoot" | "thead" | "tr" => {
                    if !self.in_table_scope(&[name.as_str()]) {
                        return None;
                    }
                    self.close_cell();
                    self.again(token)
                }
                _ => Some(token),
            },
            Token::StartTag { ref name, .. } if is_part(name) => {
                self.close_cell();
                self.again(token)
            }
            other => Some(other),
        }
    }

    fn in_caption(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::EndTag { ref name } if name == "caption" || name == "table" => {
                self.close_element("caption");
                if name == "table" {
                    self.again(token)
                } else {
                    None
                }
            }
            Token::StartTag { ref name, .. } if is_part(name) => {
                self.close_element("caption");
                self.again(token)
            }
            other => Some(other),
        }
    }

    fn in_columns(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::StartTag { name, attrs, .. } if name == "col" => {
                self.insert_element("col", attrs);
                None
            }
            Token::EndTag { ref name } if name == "col" => None,
            Token::EndTag { ref name } if name == "colgroup" => {
                self.leaves_columns();
                None
            }
            Token::StartTag { ref name, .. } | Token::EndTag { ref name } if name != "template" => {
                if self.leaves_columns() {
                    return self.again(token);
                }
                None
            }
            other => Some(other),
        }
    }

    /// Close the `<colgroup>`, if it is the current element.
    fn leaves_columns(&mut self) -> bool {
        let leaves = self.doc.tag_name(self.current()) == Some("colgroup");
        if leaves {
            self.open.pop();
            self.find_table_part();
        }
        leaves
    }

    /// The first part in a template decides what the others can be.
    // shortcut: later parts right in the template are read by the same rule; the standard then
    // expects a sibling. Nothing in a template is shown.
    fn in_template(&mut self, token: Token) -> Option<Token> {
        match token {
            Token::StartTag { name, attrs, .. } if is_part(&name) => {
                self.back_to(&[]);
                if name == "col" {
                    self.insert_element(&name, attrs);
                } else {
                    self.open_element(&name, attrs);
                }
                None
            }
            Token::EndTag { ref name } if is_part(name) => None,
            other => Some(other),
        }
    }
}

/// The parts of a table, which end a cell or a caption.
fn is_part(name: &str) -> bool {
    matches!(
        name,
        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    )
}

/// Whether the token ends a `<tbody>` or the like that is not named by it.
fn ends_part(token: &Token) -> bool {
    match token {
        Token::StartTag { name, .. } => matches!(
            name.as_str(),
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead"
        ),
        Token::EndTag { name } => name == "table",
        _ => false,
    }
}

fn ends_row(token: &Token) -> bool {
    match token {
        Token::StartTag { name, .. } => name == "tr" || ends_part(token),
        Token::EndTag { name } => {
            matches!(name.as_str(), "table" | "tbody" | "tfoot" | "thead" | "tr")
        }
        _ => false,
    }
}
