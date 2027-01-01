//! What a cop remembers from one callback to the next in a file. Values borrow
//! from the file, and what the engine keeps can't.

use super::value::{Const, Dict, Fallback, List, Text, Value};
use crate::cop::Cx;
use crate::source::Span;
use crate::tree::{Node, NodeId, Part};
use std::rc::Rc;

/// The state while a callback runs.
#[derive(Default)]
pub(super) struct FileState<'r> {
    pub(super) steps: u64,
    /// By their place in `Program::ivars`.
    pub(super) ivars: Vec<Value<'r>>,
    ignored: Vec<Node<'r>>,
}

impl<'r> FileState<'r> {
    pub(super) fn set_ivar(&mut self, index: usize, value: Value<'r>) {
        self.ivars[index] = value;
    }

    pub(super) fn ignore(&mut self, node: Node<'r>) {
        self.ignored.push(node);
    }

    /// RuboCop's `part_of_ignored_node?`.
    pub(super) fn is_part_of_ignored(&self, node: Node<'r>) -> bool {
        let span = node.span();
        self.ignored.iter().any(|ignored| {
            let end = ignored.loc(Part::HeredocEnd).unwrap_or(ignored.span()).end;
            ignored.span().start <= span.start && end >= span.end
        })
    }
}

/// The state between callbacks.
#[derive(Default)]
pub(super) struct Kept {
    started: bool,
    steps: u64,
    ivars: Vec<Stored>,
    ignored: Vec<NodeId>,
}

enum Stored {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Sym(Box<str>),
    Str(Box<str>),
    Array(Vec<Stored>, bool),
    Set(Vec<Stored>, bool),
    Hash(Vec<(Stored, Stored)>),
    /// The address of what a constant or setting holds.
    Const(usize),
    Node(NodeId),
    Location(NodeId),
    Range(Span),
    Comment(Span),
    Opaque(&'static str),
}

impl Kept {
    /// Whether this is the first callback in the file.
    pub(super) fn start(&mut self) -> bool {
        !std::mem::replace(&mut self.started, true)
    }

    /// `constants` is where to look for those that it refers to.
    pub(super) fn restore<'r, 'a: 'r>(
        &self,
        cx: &Cx<'a>,
        constants: [&'r [Const]; 2],
        ivars: &[String],
    ) -> FileState<'r> {
        let load = |value: &Stored| value.load(cx, constants);
        let mut state = FileState {
            steps: self.steps,
            ivars: self.ivars.iter().map(load).collect(),
            ignored: self.ignored.iter().map(|&id| cx.node(id)).collect(),
        };
        // Another file may have set what a module holds.
        for name in &ivars[state.ivars.len()..] {
            let is_own = name.starts_with('@');
            state.ivars.push(match is_own {
                true => Value::Nil,
                false => Value::Opaque("what another file may have set"),
            });
        }
        state
    }

    pub(super) fn keep(&mut self, state: FileState<'_>) {
        self.steps = state.steps;
        self.ignored.clear();
        self.ignored
            .extend(state.ignored.iter().map(|node| node.id()));
        let mut seen = Vec::new();
        self.ivars.clear();
        self.ivars
            .extend(state.ivars.iter().map(|value| Stored::of(value, &mut seen)));
    }
}

/// Where the values are. `None` for an empty list, which has no place.
fn address<T>(values: &[T]) -> Option<usize> {
    (!values.is_empty()).then(|| values.as_ptr().addr())
}

/// Finds an array, set or hash again by its place.
fn find(constants: &[Const], wanted: usize) -> Option<&Const> {
    constants.iter().find_map(|constant| match constant {
        Const::Array(values) | Const::Set(values) => match address(values) {
            Some(found) if found == wanted => Some(constant),
            _ => find(values, wanted),
        },
        Const::Hash(pairs) => match address(pairs) {
            Some(found) if found == wanted => Some(constant),
            _ => pairs
                .iter()
                .find_map(|(_, value)| find(std::slice::from_ref(value), wanted)),
        },
        _ => None,
    })
}

impl Stored {
    /// `seen` has the lists that were met before. Two variables that share one
    /// would each get their own.
    fn of<'r>(value: &Value<'r>, seen: &mut Vec<usize>) -> Self {
        let mut is_shared = |place: usize| {
            let is_shared = seen.contains(&place);
            seen.push(place);
            is_shared
        };
        match value {
            Value::Nil => Stored::Nil,
            Value::Bool(value) => Stored::Bool(*value),
            Value::Int(value) => Stored::Int(*value),
            Value::Float(value) => Stored::Float(*value),
            Value::Sym(name) => Stored::Sym((**name).into()),
            Value::Str(text) => Stored::Str((**text).into()),
            Value::Node(node) => Stored::Node(node.id()),
            Value::Location(node) => Stored::Location(node.id()),
            Value::Range(span) => Stored::Range(*span),
            Value::Comment(comment) => Stored::Comment(comment.span),
            Value::Array(list) | Value::Set(list) => {
                let frozen = match list {
                    List::Ref(values) => match address(values) {
                        Some(address) => return Stored::Const(address),
                        None => true,
                    },
                    List::Own(items) => {
                        if is_shared(Rc::as_ptr(items).addr()) && !items.frozen {
                            return Stored::Opaque("an array that two variables share");
                        }
                        items.frozen
                    }
                };
                let values = list.to_vec();
                let values = values.iter().map(|value| Stored::of(value, seen));
                match value {
                    Value::Array(_) => Stored::Array(values.collect(), frozen),
                    _ => Stored::Set(values.collect(), frozen),
                }
            }
            Value::Hash(Dict::Ref(pairs)) => match address(pairs) {
                Some(address) => Stored::Const(address),
                None => Stored::Opaque("an empty hash that can't change"),
            },
            Value::Hash(dict @ Dict::Own(pairs)) => {
                if is_shared(Rc::as_ptr(pairs).addr()) {
                    return Stored::Opaque("a hash that two variables share");
                }
                if !matches!(pairs.fallback, Fallback::Value(Value::Nil)) {
                    return Stored::Opaque("a hash with a default, in an instance variable");
                }
                let pairs = dict.to_vec();
                let mut of = |value| Stored::of(value, seen);
                let pairs = pairs.iter().map(|(key, value)| (of(key), of(value)));
                Stored::Hash(pairs.collect())
            }
            Value::Opaque(what) => Stored::Opaque(what),
            other => Stored::Opaque(other.class_name()),
        }
    }

    fn load<'r, 'a: 'r>(&self, cx: &Cx<'a>, constants: [&'r [Const]; 2]) -> Value<'r> {
        let load = |value: &Stored| value.load(cx, constants);
        let list = |values: &[Stored], frozen: bool| {
            let values: Vec<_> = values.iter().map(load).collect();
            if frozen {
                List::frozen(values)
            } else {
                List::new(values)
            }
        };
        match self {
            Stored::Nil => Value::Nil,
            Stored::Bool(value) => Value::Bool(*value),
            Stored::Int(value) => Value::Int(*value),
            Stored::Float(value) => Value::Float(*value),
            Stored::Sym(name) => Value::Sym(Text::Own(Rc::from(&**name))),
            Stored::Str(text) => Value::string(&**text),
            Stored::Array(values, frozen) => Value::Array(list(values, *frozen)),
            Stored::Set(values, frozen) => Value::Set(list(values, *frozen)),
            Stored::Hash(pairs) => {
                let pairs = pairs.iter().map(|(key, value)| (load(key), load(value)));
                Value::Hash(Dict::new(pairs.collect()))
            }
            Stored::Const(address) => {
                let mut found = constants.iter().filter_map(|all| find(all, *address));
                found
                    .next()
                    .map_or(Value::Opaque("a constant that is gone"), Value::of)
            }
            Stored::Node(id) => Value::Node(cx.node(*id)),
            Stored::Location(id) => Value::Location(cx.node(*id)),
            Stored::Range(span) => Value::Range(*span),
            Stored::Comment(span) => {
                let all = cx.comments();
                let found = all.iter().find(|comment| comment.span == *span);
                found.map_or(Value::Nil, Value::Comment)
            }
            Stored::Opaque(what) => Value::Opaque(what),
        }
    }
}
