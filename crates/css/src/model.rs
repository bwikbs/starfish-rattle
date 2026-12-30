// Ported from starfish-rs crates/css/src/model.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Stylesheet data model: the owned tree the parser produces.

/// Qualified rules in source order. At-rules are dropped, but for `@media`, `@import` and `@font-face`.
#[derive(Debug)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
    /// The addresses of the valid `@import`s whose media is true, in order. Their rules come before `rules`.
    pub imports: Vec<String>,
    /// The valid `@font-face`s, in order.
    pub font_faces: Vec<FontFace>,
}

/// One file or more for some of the text in a font family.
#[derive(Debug, Clone, PartialEq)]
pub struct FontFace {
    pub family: String,
    /// From and to.
    pub weight: (u16, u16),
    pub italic: bool,
    /// The characters, from and to. Empty for all.
    pub ranges: Vec<(u32, u32)>,
    /// The addresses in `src` whose `format()` can be read, in order.
    pub sources: Vec<String>,
}

/// A comma-separated selector list plus a `{ .. }` block.
#[derive(Debug)]
pub struct Rule {
    pub selectors: Vec<crate::selector::Selector>,
    pub declarations: Vec<Declaration>,
}

/// One `name: value` declaration. `name` is lowercase.
#[derive(Debug)]
pub struct Declaration {
    pub name: String,
    pub value: Value,
    pub important: bool,
}

/// `raw` is the source text, trimmed and without `!important`. Each run of whitespace and comments
/// between two tokens is one space. `components` classifies the same text.
#[derive(Debug)]
pub struct Value {
    pub raw: String,
    pub components: Vec<Component>,
}

#[derive(Debug, PartialEq)]
pub enum Component {
    /// An identifier that is not a color name, in its source case.
    Keyword(String),
    Number(f32),
    /// `50%` has the unit `"%"`. Units are lowercase.
    Dimension {
        value: f32,
        unit: String,
    },
    Color(Rgba),
    /// Any function that is not a valid color. `name` is lowercase, `raw_args` is written like `raw`.
    Function {
        name: String,
        raw_args: String,
    },
    Comma,
    /// A quoted string, without its quotes.
    Str(String),
    /// The text of any other token.
    Raw(String),
}

/// Straight (not premultiplied) RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}
