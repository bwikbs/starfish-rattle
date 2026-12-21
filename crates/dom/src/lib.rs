/// `Document::nodes` 색인. 그 `Document` 안에서만 유효하고, 노드는 지워지지 않으므로 무효화되지 않는다.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(u32);

impl NodeId {
    pub fn index(self) -> usize { todo!() }
    /// `i`는 `Document::len()` 미만이어야 한다(옆 표를 `Vec`로 둘 때만 쓴다).
    pub fn from_index(i: usize) -> NodeId { todo!() }
}

#[derive(Debug)]
pub struct Node {
    pub kind: NodeKind,
    parent: Option<NodeId>,
    first_child: Option<NodeId>,
    last_child: Option<NodeId>,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
}

#[derive(Debug)]
pub enum NodeKind {
    Document,
    Doctype(Doctype),
    Element(Element),
    Text(String),
    Comment(String),
}

#[derive(Debug)]
pub struct Doctype { pub name: String }

/// `name`과 속성 이름은 소문자.
#[derive(Debug)]
pub struct Element { pub name: String, pub attrs: Vec<Attr> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr { pub name: String, pub value: String }

pub struct Document { nodes: Vec<Node>, root: NodeId }

impl Document {
    /// `Document` 루트 노드(`NodeId` 0) 하나만 있는 문서.
    pub fn new() -> Document { todo!() }
    pub fn root(&self) -> NodeId { todo!() }
    /// 노드 수(항상 1 이상). `NodeId::index()`의 상한.
    pub fn len(&self) -> usize { todo!() }

    // 생성: 떨어진(detached) 노드를 돌려준다. 이름은 소문자로 바꿔 저장한다.
    pub fn create_element(&mut self, name: &str) -> NodeId { todo!() }
    pub fn create_text(&mut self, data: &str) -> NodeId { todo!() }
    pub fn create_comment(&mut self, data: &str) -> NodeId { todo!() }
    pub fn create_doctype(&mut self, name: &str) -> NodeId { todo!() }

    /// `child`(떨어진 노드)를 `parent`의 마지막 자식으로 붙인다. O(1).
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) { todo!() }
    /// `parent`의 마지막 자식이 `Text`면 `s`를 덧붙이고 `true`.
    pub fn append_text(&mut self, parent: NodeId, s: &str) -> bool { todo!() }

    pub fn node(&self, id: NodeId) -> &Node { todo!() }
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node { todo!() }
    pub fn kind(&self, id: NodeId) -> &NodeKind { todo!() }
    pub fn parent(&self, id: NodeId) -> Option<NodeId> { todo!() }
    pub fn first_child(&self, id: NodeId) -> Option<NodeId> { todo!() }
    pub fn last_child(&self, id: NodeId) -> Option<NodeId> { todo!() }
    pub fn prev_sibling(&self, id: NodeId) -> Option<NodeId> { todo!() }
    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> { todo!() }
    /// 자식을 문서 순서로 모은다(할당함).
    pub fn children(&self, id: NodeId) -> Vec<NodeId> { todo!() }

    /// 요소면 태그 이름.
    pub fn tag_name(&self, id: NodeId) -> Option<&str> { todo!() }
    /// `name`(소문자)인 첫 속성의 값.
    pub fn get_attribute(&self, id: NodeId, name: &str) -> Option<&str> { todo!() }

    /// 테스트용 S-식 직렬화. 형식은 starfish-rs `31d09d3:crates/dom/src/lib.rs`의 `serialize_into`와 글자 단위로 같다.
    pub fn serialize(&self, id: NodeId) -> String { todo!() }
}
