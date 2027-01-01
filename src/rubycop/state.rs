//! What a cop remembers from one callback to the next in a file. Values borrow
//! from the file, and what the engine keeps can't.

use super::value::{Items, List, Text, Value};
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
    /// Ruby has to do this file, so there is no point in going on.
    pub(super) is_handed_over: bool,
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
    Node(NodeId),
    Location(NodeId),
    Range(Span),
    Opaque(&'static str),
}

impl Kept {
    pub(super) fn handed_over() -> Self {
        Self {
            is_handed_over: true,
            ..Self::default()
        }
    }

    /// Whether this is the first callback in the file.
    pub(super) fn start(&mut self) -> bool {
        !std::mem::replace(&mut self.started, true)
    }

    pub(super) fn restore<'r, 'a: 'r>(&self, cx: &Cx<'a>, ivars: usize) -> FileState<'r> {
        let mut state = FileState {
            steps: self.steps,
            ivars: self.ivars.iter().map(|value| value.load(cx)).collect(),
            ignored: self.ignored.iter().map(|&id| cx.node(id)).collect(),
        };
        state.ivars.resize_with(ivars, || Value::Nil);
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

impl Stored {
    /// `seen` has the lists that were met before. Two variables that share one
    /// would each get their own.
    fn of<'r>(value: &Value<'r>, seen: &mut Vec<*const Items<'r>>) -> Self {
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
            Value::Array(list) | Value::Set(list) => {
                let frozen = match list {
                    List::Ref(_) => true,
                    List::Own(items) => {
                        if !items.frozen && seen.contains(&Rc::as_ptr(items)) {
                            return Stored::Opaque("an array that two variables share");
                        }
                        seen.push(Rc::as_ptr(items));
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
            Value::Opaque(what) => Stored::Opaque(what),
            other => Stored::Opaque(other.class_name()),
        }
    }

    fn load<'r, 'a: 'r>(&self, cx: &Cx<'a>) -> Value<'r> {
        let list = |values: &[Stored], frozen: bool| {
            let values: Vec<_> = values.iter().map(|value| value.load(cx)).collect();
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
            Stored::Node(id) => Value::Node(cx.node(*id)),
            Stored::Location(id) => Value::Location(cx.node(*id)),
            Stored::Range(span) => Value::Range(*span),
            Stored::Opaque(what) => Value::Opaque(what),
        }
    }
}
