//! Ruby's objects, as far as cops use them.

use super::facts::Kinds;
use super::ir::{Class, Given};
use super::regex::{Match, Regex};
use super::variables::Part;
use crate::source::{Comment, Span};
use crate::tree::{Literal, Node, Slot};
use std::cell::RefCell;
use std::rc::Rc;

/// No symbol, whatever RuboCop it is.
pub(super) const ADDED: &str = "the result of `add_offense`";

/// A string or a symbol's name.
#[derive(Clone)]
pub(super) enum Text<'r> {
    Ref(&'r str),
    Own(Rc<str>),
}

impl std::ops::Deref for Text<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        match self {
            Text::Ref(text) => text,
            Text::Own(text) => text,
        }
    }
}

impl From<String> for Text<'_> {
    fn from(text: String) -> Self {
        Text::Own(text.into())
    }
}

/// What a constant holds. It outlives the files that the cop looks at.
#[derive(Clone, Debug)]
pub(super) enum Const {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Sym(Box<str>),
    Str(Box<str>),
    Array(Box<[Const]>),
    Set(Box<[Const]>),
    Hash(Box<[(Const, Const)]>),
    Regex(Box<Regex>),
    /// `->(_) { true }`
    Anything,
    /// `lambda(&:send_type?)`
    OfKind(Kinds),
    /// See `Value::Opaque`.
    Opaque(&'static str),
    /// See `Value::Partly`.
    Partly(Box<[Const]>),
    Class(Class),
}

#[derive(Clone)]
pub(super) enum Value<'r> {
    Nil,
    Bool(bool),
    /// The answer to a question, when we don't know which object Ruby has for
    /// it: `false` or `nil`, `true` or a node.
    Truth(bool),
    Int(i64),
    Float(f64),
    Sym(Text<'r>),
    Str(Text<'r>),
    Array(List<'r>),
    Set(List<'r>),
    Hash(Dict<'r>),
    /// An enumerator, or anything that can be gone through but not indexed.
    Each(Rc<[Value<'r>]>),
    /// From, to, and whether it leaves the last out.
    Ints(Option<i64>, Option<i64>, bool),
    Node(Node<'r>),
    /// `node.loc`
    Location(Node<'r>),
    /// A `Parser::Source::Range`.
    Range(Span),
    Comment(&'r Comment),
    /// A comment's `loc`.
    Spot(Span),
    /// By its place in `processed_source.tokens`.
    Token(u32),
    /// A symbol, one of these.
    OneOf(&'static [&'static str]),
    /// `processed_source.ast_with_comments`
    Associated,
    /// A block that was given to a method.
    Block(BlockRef<'r>),
    Regex(RegexRef<'r>),
    Match(Rc<Match<'r>>),
    Class(Class),
    Object(Rc<Object<'r>>),
    /// `processed_source`
    Source,
    /// `processed_source.buffer`
    Buffer,
    Corrector,
    /// `->(_) { true }`, which a pattern compares with.
    Anything,
    /// `lambda(&:send_type?)`, likewise.
    OfKind(Kinds),
    /// An array or set with these, and maybe others that only Ruby knows.
    Partly(List<'r>),
    /// `s(:lvar, name)`, which a node is compared with.
    Lvar(Text<'r>),
    /// RuboCop's `MagicComment.parse` of a line.
    Magic(Text<'r>),
    /// An enumerator that hands over arrays, each as one value.
    Groups(Rc<[Value<'r>]>),
    /// Of `VariableForce`.
    Part(Rc<Part<'r>>),
    /// Something real that nothing here can be done with. It says what it is.
    Opaque(&'static str),
}

/// An object of a class whose source we have.
pub(super) struct Object<'r> {
    /// Its place in `Program::types`.
    pub(super) class: usize,
    pub(super) fields: RefCell<Vec<Value<'r>>>,
}

#[derive(Clone)]
pub(super) enum RegexRef<'r> {
    Ref(&'r Regex),
    Own(Rc<Regex>),
}

impl std::ops::Deref for RegexRef<'_> {
    type Target = Regex;

    fn deref(&self) -> &Regex {
        match self {
            RegexRef::Ref(regex) => regex,
            RegexRef::Own(regex) => regex,
        }
    }
}

/// The elements of an array or a set.
#[derive(Clone)]
pub(super) enum List<'r> {
    /// A constant's.
    Ref(&'r [Const]),
    Own(Rc<Items<'r>>),
}

pub(super) struct Items<'r> {
    pub(super) values: RefCell<Vec<Value<'r>>>,
    /// Changing it raises in Ruby.
    pub(super) frozen: bool,
}

/// A block, and the method call whose local variables it sees.
#[derive(Clone, Copy)]
pub(super) struct BlockRef<'r> {
    pub(super) given: &'r Given,
    pub(super) base: usize,
    /// Which call of a method that was.
    pub(super) frame: u64,
}

/// The pairs of a hash, in their order.
#[derive(Clone)]
pub(super) enum Dict<'r> {
    /// A constant's, or a setting's.
    Ref(&'r [(Const, Const)]),
    Own(Rc<Pairs<'r>>),
}

pub(super) struct Pairs<'r> {
    pub(super) values: RefCell<Vec<(Value<'r>, Value<'r>)>>,
    pub(super) fallback: Fallback<'r>,
}

/// What a hash has for a key that isn't there.
pub(super) enum Fallback<'r> {
    Value(Value<'r>),
    Block(BlockRef<'r>),
}

impl<'r> Dict<'r> {
    pub(super) fn new(values: Vec<(Value<'r>, Value<'r>)>) -> Self {
        Self::with(values, Fallback::Value(Value::Nil))
    }

    pub(super) fn with(values: Vec<(Value<'r>, Value<'r>)>, fallback: Fallback<'r>) -> Self {
        Dict::Own(Rc::new(Pairs {
            values: RefCell::new(values),
            fallback,
        }))
    }

    pub(super) fn len(&self) -> usize {
        match self {
            Dict::Ref(pairs) => pairs.len(),
            Dict::Own(pairs) => pairs.values.borrow().len(),
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<(Value<'r>, Value<'r>)> {
        match self {
            Dict::Ref(pairs) => pairs
                .get(index)
                .map(|(key, value)| (Value::of(key), Value::of(value))),
            Dict::Own(pairs) => pairs.values.borrow().get(index).cloned(),
        }
    }

    pub(super) fn to_vec(&self) -> Vec<(Value<'r>, Value<'r>)> {
        (0..).map_while(|n| self.get(n)).collect()
    }

    pub(super) fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Dict::Ref(a), Dict::Ref(b)) => std::ptr::eq(*a, *b),
            (Dict::Own(a), Dict::Own(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl<'r> List<'r> {
    pub(super) fn new(values: Vec<Value<'r>>) -> Self {
        List::Own(Rc::new(Items {
            values: RefCell::new(values),
            frozen: false,
        }))
    }

    /// For lists that RuboCop freezes, such as a node's children.
    pub(super) fn frozen(values: Vec<Value<'r>>) -> Self {
        List::Own(Rc::new(Items {
            values: RefCell::new(values),
            frozen: true,
        }))
    }

    pub(super) fn len(&self) -> usize {
        match self {
            List::Ref(values) => values.len(),
            List::Own(items) => items.values.borrow().len(),
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<Value<'r>> {
        match self {
            List::Ref(values) => values.get(index).map(Value::of),
            List::Own(items) => items.values.borrow().get(index).cloned(),
        }
    }

    pub(super) fn to_vec(&self) -> Vec<Value<'r>> {
        match self {
            List::Ref(values) => values.iter().map(Value::of).collect(),
            List::Own(items) => items.values.borrow().clone(),
        }
    }

    pub(super) fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (List::Ref(a), List::Ref(b)) => std::ptr::eq(*a, *b),
            (List::Own(a), List::Own(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl<'r> Value<'r> {
    pub(super) fn of(constant: &'r Const) -> Self {
        match constant {
            Const::Nil => Value::Nil,
            Const::Bool(value) => Value::Bool(*value),
            Const::Int(value) => Value::Int(*value),
            Const::Float(value) => Value::Float(*value),
            Const::Sym(name) => Value::Sym(Text::Ref(name)),
            Const::Str(text) => Value::Str(Text::Ref(text)),
            Const::Array(values) => Value::Array(List::Ref(values)),
            Const::Set(values) => Value::Set(List::Ref(values)),
            Const::Hash(pairs) => Value::Hash(Dict::Ref(pairs)),
            Const::Regex(regex) => Value::Regex(RegexRef::Ref(regex)),
            Const::Opaque(what) => Value::Opaque(what),
            Const::Partly(values) => Value::Partly(List::Ref(values)),
            Const::Anything => Value::Anything,
            Const::OfKind(kinds) => Value::OfKind(*kinds),
            Const::Class(class) => Value::Class(*class),
        }
    }

    /// `None` for what a constant can't hold here.
    pub(super) fn to_const(&self) -> Option<Const> {
        let list = |list: &List<'r>| -> Option<Box<[Const]>> {
            list.to_vec().iter().map(Value::to_const).collect()
        };
        Some(match self {
            Value::Nil => Const::Nil,
            Value::Bool(value) => Const::Bool(*value),
            Value::Int(value) => Const::Int(*value),
            Value::Float(value) => Const::Float(*value),
            Value::Sym(name) => Const::Sym((**name).into()),
            Value::Str(text) => Const::Str((**text).into()),
            Value::Array(values) => Const::Array(list(values)?),
            Value::Set(values) => Const::Set(list(values)?),
            Value::Partly(values) => Const::Partly(list(values)?),
            Value::Hash(dict) => {
                if let Dict::Own(pairs) = dict
                    && !matches!(pairs.fallback, Fallback::Value(Value::Nil))
                {
                    return None;
                }
                let pairs = dict.to_vec().into_iter();
                let pairs = pairs.map(|(key, value)| Some((key.to_const()?, value.to_const()?)));
                Const::Hash(pairs.collect::<Option<_>>()?)
            }
            Value::Regex(regex) => Const::Regex(Box::new((**regex).clone())),
            Value::Class(class) => Const::Class(*class),
            Value::Anything => Const::Anything,
            Value::OfKind(kinds) => Const::OfKind(*kinds),
            _ => return None,
        })
    }

    pub(super) fn array(values: impl IntoIterator<Item = Value<'r>>) -> Self {
        Value::Array(List::new(values.into_iter().collect()))
    }

    pub(super) fn nodes(nodes: impl IntoIterator<Item = Node<'r>>) -> Self {
        Value::Array(List::frozen(nodes.into_iter().map(Value::Node).collect()))
    }

    pub(super) fn node(node: Option<Node<'r>>) -> Self {
        node.map_or(Value::Nil, Value::Node)
    }

    pub(super) fn range(range: Option<Span>) -> Self {
        range.map_or(Value::Nil, Value::Range)
    }

    pub(super) fn sym(name: &'r str) -> Self {
        Value::Sym(Text::Ref(name))
    }

    pub(super) fn str(text: &'r str) -> Self {
        Value::Str(Text::Ref(text))
    }

    pub(super) fn string(text: impl Into<String>) -> Self {
        Value::Str(Text::from(text.into()))
    }

    /// What Ruby calls it, for a message.
    pub(super) fn class_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(true) => "true",
            Value::Bool(false) => "false",
            Value::Truth(_) => "a truth value",
            Value::Int(_) => "an Integer",
            Value::Float(_) => "a Float",
            Value::Sym(_) => "a Symbol",
            Value::Str(_) => "a String",
            Value::Array(_) => "an Array",
            Value::Set(_) => "a Set",
            Value::Hash(_) => "a Hash",
            Value::Comment(_) => "a comment",
            Value::Spot(_) => "a comment's loc",
            Value::Token(_) => "a token",
            Value::OneOf(_) => "the type of a token",
            Value::Associated => "the comments of nodes",
            Value::Block(_) => "a block",
            Value::Each(_) | Value::Groups(_) => "an Enumerator",
            Value::Ints(..) => "a Range",
            Value::Node(_) => "a node",
            Value::Location(_) => "a node's loc",
            Value::Range(_) => "a source range",
            Value::Regex(_) => "a Regexp",
            Value::Match(_) => "a MatchData",
            Value::Class(_) => "a class",
            Value::Object(_) => "an object",
            Value::Source => "processed_source",
            Value::Buffer => "a source buffer",
            Value::Corrector => "the corrector",
            Value::Opaque(what) => what,
            Value::Anything | Value::OfKind(_) => "a lambda",
            Value::Partly(_) => "a list that only Ruby has all of",
            Value::Lvar(_) => "a node that the cop makes",
            Value::Part(part) => match **part {
                Part::Scope(_) => "a scope",
                Part::Variable(_) => "a variable",
                Part::Assignment(_) => "an assignment",
                Part::Reference(_) => "a reference",
            },
            Value::Magic(_) => "a magic comment",
        }
    }
}

/// A node's child, by position.
impl<'r> From<Slot<'r>> for Value<'r> {
    fn from(slot: Slot<'r>) -> Self {
        match slot {
            Slot::Node(node) => Value::Node(node),
            Slot::Nil => Value::Nil,
            Slot::Name(name) => Value::sym(name),
            Slot::Value(value) => value.into(),
        }
    }
}

impl<'r> From<Literal<'r>> for Value<'r> {
    fn from(value: Literal<'r>) -> Self {
        match value {
            Literal::Str(text) => Value::str(text),
            Literal::Int(value) => Value::Int(value),
            Literal::Float(value) => Value::Float(value),
            Literal::Bytes(_) => Value::Opaque("a string that isn't UTF-8"),
            Literal::BigInt(_) => Value::Opaque("a very large integer"),
            Literal::Rational(_) => Value::Opaque("a Rational"),
            Literal::Complex(_) => Value::Opaque("a Complex"),
        }
    }
}
