pub mod tokenizer {
    use starfish_dom::Attr;

    /// 태그·속성 이름은 소문자로 내보낸다. `Character`는 글자마다 하나.
    #[derive(Debug, PartialEq, Eq)]
    pub enum Token {
        Doctype { name: String },
        StartTag { name: String, attrs: Vec<Attr>, self_closing: bool },
        EndTag { name: String },
        Character(char),
        Comment(String),
        Eof,
    }

    pub struct Tokenizer<'a> { input: &'a str, pos: usize, pending: Vec<char> }

    impl<'a> Tokenizer<'a> {
        pub fn new(input: &'a str) -> Tokenizer<'a> { todo!() }
        /// 다음 토큰. 끝에서는 `Token::Eof`를 계속 돌려준다. 어떤 입력에도 panic 하지 않는다.
        /// `script`/`style` 시작 태그를 낸 뒤에는 RawText, `textarea`/`title` 뒤에는 RcData(문자 참조만 푼다)로
        /// 스스로 바뀌어 대응하는 끝 태그까지를 글자 토큰으로 낸다.
        pub fn next_token(&mut self) -> Token { todo!() }
    }
}

pub use starfish_dom::{Document, NodeId};

/// HTML → DOM. 실패하지 않는다. 요소 중첩 깊이는 `MAX_DEPTH`에서 자른다(더 깊은 요소는 형제로 붙인다).
pub fn parse(html: &str) -> Document { todo!() }

pub const MAX_DEPTH: usize = 512;
