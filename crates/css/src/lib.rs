pub mod tokenizer {
    /// CSS Syntax 3 토큰의 실용 부분집합(20종).
    #[derive(Debug, Clone, PartialEq)]
    pub enum Token {
        Ident(String),
        Function(String),
        AtKeyword(String),
        Hash(String),
        Str(String),
        Number(f32),
        Percentage(f32),
        Dimension { value: f32, unit: String },
        Delim(char),
        Whitespace,
        Colon,
        Semicolon,
        Comma,
        LeftBrace,
        RightBrace,
        LeftParen,
        RightParen,
        LeftBracket,
        RightBracket,
        Eof,
    }

    pub struct Tokenizer<'a> { input: &'a str, pos: usize }

    impl<'a> Tokenizer<'a> {
        pub fn new(input: &'a str) -> Tokenizer<'a> { todo!() }
        /// 다음 토큰이 시작할 바이트 오프셋(파서가 `Value.raw`를 잘라 낼 때 쓴다).
        pub fn pos(&self) -> usize { todo!() }
        /// 주석을 건너뛰고 다음 토큰. 끝에서는 `Token::Eof`를 계속 돌려준다. panic 하지 않는다.
        pub fn next_token(&mut self) -> Token { todo!() }
    }
}

pub mod color {
    use crate::model::Rgba;
    /// `#` 뒤의 3/4/6/8자리 16진수.
    pub fn parse_hex(body: &str) -> Option<Rgba> { todo!() }
    /// CSS 기본 색 이름 16개(+`grey`, `transparent`). 소문자 입력.
    pub fn named(name: &str) -> Option<Rgba> { todo!() }
    /// `rgb()`/`rgba()`의 괄호 안 텍스트(쉼표 구분).
    pub fn parse_rgb(raw_args: &str) -> Option<Rgba> { todo!() }
    /// 위 셋을 묶은 진입점: `"#f0f4f8"`, `"red"`, `"rgb(1, 2, 3)"`.
    pub fn parse_color(s: &str) -> Option<Rgba> { todo!() }
}

pub mod model {
    /// 소스 순서의 규칙 목록. at-rule은 M1에서 버린다.
    #[derive(Debug)]
    pub struct Stylesheet { pub rules: Vec<Rule> }

    #[derive(Debug)]
    pub struct Rule {
        pub selectors: Vec<crate::selector::Selector>,
        pub declarations: Vec<Declaration>,
    }

    /// `name`은 소문자.
    #[derive(Debug)]
    pub struct Declaration { pub name: String, pub value: Value, pub important: bool }

    /// `raw`가 원문(양끝 공백·주석·`!important` 제거), `components`는 그 분류.
    #[derive(Debug)]
    pub struct Value { pub raw: String, pub components: Vec<Component> }

    #[derive(Debug, PartialEq)]
    pub enum Component {
        Keyword(String),
        Number(f32),
        /// `50%`는 `unit == "%"`. 단위는 소문자.
        Dimension { value: f32, unit: String },
        Color(Rgba),
        Function { name: String, raw_args: String },
        Comma,
        Str(String),
        Raw(String),
    }

    /// 미리 곱하지 않은(straight) RGBA.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Rgba { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
}

pub mod selector {
    #[derive(Debug)]
    pub struct Selector { pub parts: Vec<SelectorPart>, pub specificity: Specificity }

    /// 소스 순서로 Compound, Combinator, Compound, … (항상 Compound로 시작하고 끝난다).
    #[derive(Debug)]
    pub enum SelectorPart { Compound(Compound), Combinator(Combinator) }

    #[derive(Debug, PartialEq, Eq)]
    pub enum Combinator { Descendant, Child }

    #[derive(Debug)]
    pub struct Compound {
        pub tag: Option<String>,
        pub universal: bool,
        pub ids: Vec<String>,
        pub classes: Vec<String>,
    }

    /// (id 수, class 수, 타입 수). 사전식 비교.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Specificity { pub a: u32, pub b: u32, pub c: u32 }
}

pub use color::parse_color;
pub use model::{Component, Declaration, Rgba, Rule, Stylesheet, Value};
pub use selector::{Combinator, Compound, Selector, SelectorPart, Specificity};

/// CSS → `Stylesheet`. 실패하지 않는다: at-rule은 건너뛰고 잘못된 규칙·선언은 버린다.
pub fn parse_stylesheet(css: &str) -> Stylesheet { todo!() }
