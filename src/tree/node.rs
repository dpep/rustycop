//! Walking the tree.

use super::kind::Naming;
use super::number::same_number;
use super::{Ast, Kind, NAMED, NO_SPAN, NONE, NodeId, Number, Part, PartRec, Rec, Shape};
use crate::source::Span;

/// A node of the tree, in the shape of the parser gem's.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    pub(super) ast: &'a Ast,
    id: NodeId,
}

/// A literal's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Literal<'a> {
    Str(&'a str),
    /// A string that isn't valid UTF-8, such as `"\xff"`.
    Bytes(&'a [u8]),
    Int(i64),
    /// An integer past `i64`, as written.
    BigInt(&'a str),
    Float(f64),
    /// As written, `r` included.
    Rational(&'a str),
    /// As written, `i` included.
    Complex(&'a str),
}

/// One positional child, as NodePattern counts them.
#[derive(Clone, Copy, Debug)]
pub enum Slot<'a> {
    Node(Node<'a>),
    /// An optional child that isn't there.
    Nil,
    /// A Ruby symbol: a method or variable name, or a `sym`'s value.
    Name(&'a str),
    Value(Literal<'a>),
}

impl<'a> Node<'a> {
    pub(super) fn new(ast: &'a Ast, id: NodeId) -> Self {
        Self { ast, id }
    }

    /// Equal for equal names of one file. Only for kinds that have a name.
    pub(crate) fn name_index(self) -> u32 {
        self.rec().data
    }

    /// The index after its last descendant's.
    pub(crate) fn end_index(self) -> u32 {
        self.rec().next
    }

    #[inline]
    pub(super) fn rec(self) -> &'a Rec {
        self.ast.rec(self.id)
    }

    fn at(self, id: u32) -> Node<'a> {
        Node::new(self.ast, NodeId(id))
    }

    /// Another node of the same file.
    pub fn other(self, id: NodeId) -> Node<'a> {
        self.ast.node(id)
    }

    pub fn id(self) -> NodeId {
        self.id
    }

    #[inline]
    pub fn kind(self) -> Kind {
        self.rec().kind
    }

    /// Like RuboCop's `type?` with several types.
    pub fn is_any(self, kinds: &[Kind]) -> bool {
        kinds.contains(&self.kind())
    }

    /// A node RuboCop gives no range, such as the `args` of `foo { }`, has an
    /// empty span where it would be.
    pub fn span(self) -> Span {
        let rec = self.rec();
        Span::new(rec.start, rec.end)
    }

    /// Whether RuboCop has a range for it.
    pub fn has_span(self) -> bool {
        self.rec().flags & NO_SPAN == 0
    }

    pub fn source(self) -> &'a str {
        self.ast.source().slice(self.span())
    }

    /// The same node, not just the same code.
    pub fn is(self, other: Node<'_>) -> bool {
        self.id == other.id && std::ptr::eq(self.ast, other.ast)
    }

    // --- locations ---

    #[inline]
    fn parts(self) -> &'a [PartRec] {
        let id = self.id.0 as usize;
        let starts = &self.ast.tree.part_starts[id..id + 2];
        &self.ast.tree.parts[starts[0] as usize..starts[1] as usize]
    }

    /// A piece of the node's source, or `None` if it has no such piece.
    #[inline]
    pub fn loc(self, part: Part) -> Option<Span> {
        self.parts().iter().find(|p| p.part == part).map(|p| p.span)
    }

    /// Whether the piece is there and reads exactly so.
    pub fn loc_is(self, part: Part, text: &str) -> bool {
        self.loc(part)
            .is_some_and(|span| self.ast.source().slice(span) == text)
    }

    /// Every named piece, in no particular order.
    pub fn locs(self) -> impl Iterator<Item = (Part, Span)> {
        self.parts().iter().map(|p| (p.part, p.span))
    }

    pub fn first_line(self) -> u32 {
        self.ast.source().line(self.span().start)
    }

    pub fn last_line(self) -> u32 {
        self.ast.source().line(self.span().end)
    }

    /// RuboCop's `single_line?`. It asks a block only about its braces: what it is given to
    /// may be on other lines.
    pub fn is_single_line(self) -> bool {
        if self.kind().is_any_block() {
            let braces = self.loc(Part::Begin).zip(self.loc(Part::End));
            let source = self.ast.source();
            return braces
                .is_some_and(|(begin, end)| source.line(begin.start) == source.line(end.start));
        }
        self.ast
            .source()
            .is_on_line(self.span().end, self.first_line())
    }

    /// RuboCop's `multiline?`: the opposite of `is_single_line`, for a block too.
    pub fn is_multiline(self) -> bool {
        !self.is_single_line()
    }

    /// RuboCop's `line_count`.
    pub fn line_count(self) -> u32 {
        self.last_line() - self.first_line() + 1
    }

    // --- moving around ---

    pub fn parent(self) -> Option<Node<'a>> {
        let parent = self.rec().parent;
        (parent != NONE).then(|| self.at(parent))
    }

    /// From the parent up to the root.
    pub fn ancestors(self) -> impl Iterator<Item = Node<'a>> {
        std::iter::successors(self.parent(), |node| node.parent())
    }

    /// The nodes among its children. `slots` has the rest as well.
    #[inline]
    pub fn children(self) -> Children<'a> {
        Children {
            ast: self.ast,
            next: self.id.0 + 1,
            end: self.rec().next,
        }
    }

    pub fn first_child(self) -> Option<Node<'a>> {
        self.children().next()
    }

    /// Its `n`th child node, which is not its `n`th child in RuboCop when
    /// some are names or missing.
    pub fn child(self, n: usize) -> Option<Node<'a>> {
        self.children().nth(n)
    }

    /// Every node below this one, in source order of the tree.
    pub fn descendants(self) -> Descendants<'a> {
        Descendants {
            ast: self.ast,
            next: self.id.0 + 1,
            end: self.rec().next,
        }
    }

    /// RuboCop's `each_node`: this node, then its descendants.
    pub fn each_node(self) -> Descendants<'a> {
        Descendants {
            next: self.id.0,
            ..self.descendants()
        }
    }

    /// The heredocs below this one. Most files have few, so this is cheap to ask.
    pub fn heredocs(self) -> impl Iterator<Item = Node<'a>> {
        self.those_below(&self.ast.tree.heredocs)
    }

    /// Every `Kind::Block` below this one, in order, without a walk.
    pub fn blocks(self) -> impl Iterator<Item = Node<'a>> {
        self.those_below(&self.ast.tree.blocks)
    }

    fn those_below(self, all: &'a [NodeId]) -> impl Iterator<Item = Node<'a>> {
        let first = all.partition_point(|&id| id <= self.id);
        let nodes = all[first..].iter().map(move |&id| self.other(id));
        nodes.take_while(move |&node| self.contains(node))
    }

    pub fn contains(self, other: Node<'_>) -> bool {
        self.id < other.id && other.id.0 < self.rec().next
    }

    pub fn right_sibling(self) -> Option<Node<'a>> {
        let next = self.rec().next;
        (next < self.parent()?.rec().next).then(|| self.at(next))
    }

    pub fn left_sibling(self) -> Option<Node<'a>> {
        // The record before this one is the parent's, or the last one below the
        // left sibling. Climbing from there passes no other sibling.
        let parent = self.parent()?.id;
        let before = self.at(self.id.0 - 1);
        let above = std::iter::successors((before.id != parent).then_some(before), |n| n.parent());
        above.take_while(|node| node.id != parent).last()
    }

    pub fn right_siblings(self) -> Children<'a> {
        Children {
            ast: self.ast,
            next: self.rec().next,
            end: self.parent().map_or(0, |parent| parent.rec().next),
        }
    }

    pub fn left_siblings(self) -> impl Iterator<Item = Node<'a>> {
        let siblings = self.parent().into_iter().flat_map(Node::children);
        siblings.take_while(move |node| node.id != self.id)
    }

    /// Its place among its parent's `slots`, as in RuboCop. This counts all that
    /// are to the left: to know what is next to a node, ask `node_before` and `node_after`.
    pub fn sibling_index(self) -> Option<usize> {
        let parent = self.parent()?;
        let mut before = parent.children().position(|node| node.id == self.id)?;
        let mut optional = 0;
        // Names, values and missing children take a place as well.
        for (index, shape) in parent.kind().shape().iter().enumerate() {
            let has_node = match shape {
                Shape::One => true,
                Shape::Opt => {
                    optional += 1;
                    parent.has_optional(optional - 1)
                }
                // What can follow it comes right after the last of them.
                Shape::Rest => return Some(index + before),
                _ => false,
            };
            if has_node {
                if before == 0 {
                    return Some(index);
                }
                before -= 1;
            }
        }
        None
    }

    /// The node in the place before it. `None` if a name, a value or nothing is there.
    pub fn node_before(self) -> Option<Node<'a>> {
        let parent = self.parent()?;
        // All of its places hold nodes, and there can be many.
        if parent.kind() == Kind::Begin {
            return self.left_sibling();
        }
        parent.node_in(self.sibling_index()?.checked_sub(1)?)
    }

    /// The node in the place after it: RuboCop's `right_sibling`.
    pub fn node_after(self) -> Option<Node<'a>> {
        let parent = self.parent()?;
        if parent.kind() == Kind::Begin {
            return self.right_sibling();
        }
        parent.node_in(self.sibling_index()? + 1)
    }

    fn node_in(self, place: usize) -> Option<Node<'a>> {
        match self.slots().nth(place)? {
            Slot::Node(node) => Some(node),
            _ => None,
        }
    }

    // --- what the kind's shape says ---

    /// Its children by position, as in the parser gem's `children`: nodes,
    /// names, values, and a `Nil` for each optional node that is missing.
    pub fn slots(self) -> Slots<'a> {
        Slots {
            node: self,
            shape: self.kind().shape(),
            optional: 0,
            children: self.children(),
            letters: "",
        }
    }

    /// The name this kind carries: a method, variable, constant, parameter,
    /// or a symbol's value. `None` for other kinds, for an anonymous
    /// parameter, and for a symbol that isn't valid UTF-8.
    ///
    /// For an assignment with an operator, such as `a += 1`, its target's.
    pub fn name(self) -> Option<&'a str> {
        match self.kind() {
            Kind::OpAsgn | Kind::OrAsgn | Kind::AndAsgn => self.first_child()?.own_name(),
            _ => self.own_name(),
        }
    }

    #[inline]
    pub(super) fn own_name(self) -> Option<&'a str> {
        let rec = self.rec();
        let named = match rec.kind.naming() {
            Naming::Always => true,
            Naming::Maybe => rec.flags & NAMED != 0,
            Naming::Never => false,
        };
        if named {
            self.ast.text(rec.data).ok()
        } else {
            None
        }
    }

    /// The value of a literal number or string, or a symbol's text.
    pub fn value(self) -> Option<Literal<'a>> {
        let rec = self.rec();
        Some(match rec.kind {
            Kind::Str | Kind::Sym => self.text(),
            Kind::Int | Kind::Float | Kind::Rational | Kind::Complex => self.number(),
            _ => return None,
        })
    }

    /// The value of a `str`, when it is valid UTF-8.
    pub fn str_value(self) -> Option<&'a str> {
        match self.value() {
            Some(Literal::Str(text)) if self.kind() == Kind::Str => Some(text),
            _ => None,
        }
    }

    fn text(self) -> Literal<'a> {
        match self.ast.text(self.rec().data) {
            Ok(text) => Literal::Str(text),
            Err(bytes) => Literal::Bytes(bytes),
        }
    }

    /// Those of a `regopt`.
    fn letters(self) -> &'a str {
        self.ast.text(self.rec().data).unwrap_or("")
    }

    fn number(self) -> Literal<'a> {
        match self.ast.tree.numbers[self.rec().data as usize] {
            Number::Int(value) => Literal::Int(value),
            Number::Float(value) => Literal::Float(value),
            Number::Written => match self.kind() {
                Kind::Rational => Literal::Rational(self.source()),
                Kind::Complex => Literal::Complex(self.source()),
                _ => Literal::BigInt(self.source()),
            },
        }
    }

    #[inline]
    pub(super) fn has_optional(self, n: u8) -> bool {
        self.rec().flags & (1 << n) != 0
    }

    /// A bit for each optional child that is there, the first one lowest, and
    /// other flags above them.
    #[inline]
    pub(crate) fn optionals(self) -> u8 {
        self.rec().flags
    }

    /// Whether a node that always has a name has this one.
    #[inline]
    pub(crate) fn is_named(self, name: &str) -> bool {
        self.ast.text_is(self.rec().data, name)
    }

    /// Whether the name of a node that always has one does.
    #[inline]
    pub(super) fn starts_with_letter(self) -> bool {
        let first = self.ast.first_byte(self.rec().data);
        first.is_some_and(|byte| byte.is_ascii_alphabetic())
    }

    /// Its name or value, as the one slot that is no node.
    pub(crate) fn data(self) -> Slot<'a> {
        let rec = self.rec();
        match rec.kind.naming() {
            Naming::Maybe if rec.flags & NAMED == 0 => Slot::Nil,
            Naming::Always | Naming::Maybe => match self.text() {
                Literal::Str(name) => Slot::Name(name),
                bytes => Slot::Value(bytes),
            },
            Naming::Never => match self.value() {
                Some(value) => Slot::Value(value),
                None => Slot::Value(Literal::Int(rec.data.into())),
            },
        }
    }

    /// The same code, wherever it is and however it is laid out: RuboCop's
    /// `==` on nodes.
    pub fn same_code(self, other: Node<'_>) -> bool {
        let size = self.rec().next - self.id.0;
        if size != other.rec().next - other.id.0 {
            return false;
        }
        (0..size).all(|i| {
            let (a, b) = (self.at(self.id.0 + i), other.at(other.id.0 + i));
            let (ra, rb) = (a.rec(), b.rec());
            ra.kind == rb.kind
                && ra.next - a.id.0 == rb.next - b.id.0
                && (ra.flags ^ rb.flags) & !NO_SPAN == 0
                && a.same_data(b)
        })
    }

    fn same_data(self, other: Node<'_>) -> bool {
        let data = |shape: &Shape| !matches!(shape, Shape::One | Shape::Opt | Shape::Rest);
        match self.kind().shape().iter().find(|shape| data(shape)) {
            None => true,
            Some(Shape::Count) => self.rec().data == other.rec().data,
            Some(Shape::Value) if self.kind() != Kind::Str => match (self.number(), other.number())
            {
                (Literal::BigInt(a), Literal::BigInt(b))
                | (Literal::Rational(a), Literal::Rational(b))
                | (Literal::Complex(a), Literal::Complex(b)) => same_number(a, b),
                (a, b) => a == b,
            },
            Some(Shape::NameOrNil | Shape::NameIfAny) if self.rec().flags & NAMED == 0 => true,
            Some(_) => self.text() == other.text(),
        }
    }
}

impl From<Node<'_>> for Span {
    fn from(node: Node<'_>) -> Span {
        node.span()
    }
}

impl std::fmt::Debug for Node<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let span = self.span();
        write!(f, "{}@{}..{}", self.kind().name(), span.start, span.end)
    }
}

#[derive(Clone)]
pub struct Children<'a> {
    ast: &'a Ast,
    next: u32,
    end: u32,
}

impl<'a> Children<'a> {
    pub(super) fn none(node: Node<'a>) -> Self {
        Self {
            ast: node.ast,
            next: 0,
            end: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.next >= self.end
    }
}

impl<'a> Iterator for Children<'a> {
    type Item = Node<'a>;

    #[inline]
    fn next(&mut self) -> Option<Node<'a>> {
        if self.next >= self.end {
            return None;
        }
        let node = Node::new(self.ast, NodeId(self.next));
        self.next = node.rec().next;
        Some(node)
    }

    /// Climbs from the last record below, without a walk over the others.
    fn last(self) -> Option<Node<'a>> {
        if self.is_empty() {
            return None;
        }
        let at = |id| Node::new(self.ast, id);
        let parent = at(NodeId(self.next)).rec().parent;
        let mut last = at(NodeId(self.end - 1));
        while last.rec().parent != parent {
            last = at(NodeId(last.rec().parent));
        }
        Some(last)
    }
}

#[derive(Clone)]
pub struct Descendants<'a> {
    ast: &'a Ast,
    next: u32,
    end: u32,
}

impl Descendants<'_> {
    /// Passes over everything below the node that came last.
    pub fn skip_children(&mut self) {
        let last = Node::new(self.ast, NodeId(self.next - 1));
        self.next = last.rec().next;
    }
}

impl<'a> Iterator for Descendants<'a> {
    type Item = Node<'a>;

    #[inline]
    fn next(&mut self) -> Option<Node<'a>> {
        if self.next >= self.end {
            return None;
        }
        let node = Node::new(self.ast, NodeId(self.next));
        self.next += 1;
        Some(node)
    }
}

pub struct Slots<'a> {
    node: Node<'a>,
    shape: &'static [Shape],
    optional: u8,
    children: Children<'a>,
    /// What is left of a `regopt`.
    letters: &'a str,
}

impl<'a> Slots<'a> {
    fn optional(&mut self) -> Slot<'a> {
        let there = self.node.has_optional(self.optional);
        self.optional += 1;
        // Looking before asking: `next` would use up the child of a later slot.
        if there && let Some(node) = self.children.next() {
            Slot::Node(node)
        } else {
            Slot::Nil
        }
    }

    /// The next of any number of nodes, leaving one for an `Opt` that follows.
    fn rest(&mut self) -> Option<Slot<'a>> {
        let mut ahead = self.children.clone();
        let node = ahead.next()?;
        let last = ahead.next >= ahead.end;
        let reserved = self.shape.len() > 1 && self.node.has_optional(self.optional);
        if last && reserved {
            return None;
        }
        self.children = ahead;
        Some(Slot::Node(node))
    }
}

impl<'a> Iterator for Slots<'a> {
    type Item = Slot<'a>;

    #[inline]
    fn next(&mut self) -> Option<Slot<'a>> {
        // Most slots are arguments, statements and elements.
        if let [Shape::Rest] = self.shape {
            return self.children.next().map(Slot::Node);
        }
        self.next_of_any()
    }

    /// Passes over what doesn't have to be made into a slot.
    fn count(self) -> usize {
        let mut optional = self.optional;
        let mut others = 0;
        for shape in self.shape {
            others += match shape {
                Shape::One | Shape::Rest => 0,
                Shape::Opt => {
                    optional += 1;
                    usize::from(!self.node.has_optional(optional - 1))
                }
                Shape::NameIfAny => usize::from(self.node.rec().flags & NAMED != 0),
                Shape::Name | Shape::NameOrNil | Shape::Value | Shape::Count => 1,
                Shape::Letters => self.node.letters().len(),
            };
        }
        others + self.letters.len() + self.children.count()
    }
}

impl<'a> Slots<'a> {
    fn next_of_any(&mut self) -> Option<Slot<'a>> {
        loop {
            if let Some(letter) = self.letters.get(..1) {
                self.letters = &self.letters[1..];
                return Some(Slot::Name(letter));
            }
            let (&shape, after) = self.shape.split_first()?;
            if shape == Shape::Rest
                && let Some(slot) = self.rest()
            {
                return Some(slot);
            }
            self.shape = after;
            let named = self.node.rec().flags & NAMED != 0;
            return Some(match shape {
                Shape::One => Slot::Node(self.children.next()?),
                Shape::Opt => self.optional(),
                Shape::NameOrNil if !named => Slot::Nil,
                Shape::NameIfAny if !named => continue,
                Shape::Name | Shape::NameOrNil | Shape::NameIfAny => match self.node.text() {
                    Literal::Str(name) => Slot::Name(name),
                    bytes => Slot::Value(bytes),
                },
                Shape::Value => Slot::Value(self.node.value()?),
                Shape::Count => Slot::Value(Literal::Int(self.node.rec().data.into())),
                Shape::Rest => continue,
                Shape::Letters => {
                    self.letters = self.node.letters();
                    continue;
                }
            });
        }
    }
}
