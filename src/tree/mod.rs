//! The parser-gem-shaped tree cops see. Only this module may name Prism.

use crate::source::Span;

/// Parser-gem node types. `repr(u8)` so dispatch is an array index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Send,
    Csend,
}

/// A node's place in its file. Per-file state keeps these, not `Node`s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) u32);

/// A named piece of a node's source, as in RuboCop's `node.loc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Part {
    Keyword,
    Begin,
    End,
    Else,
    Selector,
    Dot,
    Operator,
    Name,
    HeredocBody,
    HeredocEnd,
}

pub(crate) struct Ast<'s> {
    src: &'s str,
}

/// Deliberately not `PartialEq`: RuboCop's `==` compares structure.
/// Use [`Node::is`] or [`Node::same_code`].
#[derive(Clone, Copy)]
pub struct Node<'a> {
    ast: &'a Ast<'a>,
    id: NodeId,
}

/// One positional child, as NodePattern sees it.
#[derive(Clone, Copy)]
pub enum Slot<'a> {
    Node(Node<'a>),
    Nil,
    Name(&'a str),
    Value(&'a str),
}

impl<'a> Node<'a> {
    pub fn id(self) -> NodeId {
        self.id
    }

    /// The same node of the same file.
    pub fn is(self, other: Node<'_>) -> bool {
        self.id == other.id
    }

    pub fn kind(self) -> Kind {
        unimplemented!()
    }

    pub fn span(self) -> Span {
        unimplemented!()
    }

    pub fn loc(self, _part: Part) -> Option<Span> {
        unimplemented!()
    }

    pub fn parent(self) -> Option<Node<'a>> {
        unimplemented!()
    }

    /// The same structure, wherever it is written.
    pub fn same_code(self, _other: Node<'_>) -> bool {
        unimplemented!()
    }
}

impl From<Node<'_>> for Span {
    fn from(node: Node<'_>) -> Span {
        node.span()
    }
}
