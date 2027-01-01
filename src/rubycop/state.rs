//! What a cop remembers from one callback to the next in a file.

use super::value::{Dict, List, Value};
use crate::tree::{Node, Part};
use rustc_hash::FxHashMap;

pub(super) struct FileState<'r> {
    /// By their place in `Program::ivars`.
    pub(super) ivars: Vec<Value<'r>>,
    ignored: Vec<Node<'r>>,
    /// Whether a method says yes to a name, for those with `Method::depends_on`.
    answers: FxHashMap<(usize, &'r str), bool>,
}

impl<'r> FileState<'r> {
    pub(super) fn new(ivars: &[String]) -> Self {
        // Another file may have set what a module holds.
        let first = |name: &String| match name.starts_with('@') {
            true => Value::Nil,
            false => Value::Opaque("what another file may have set"),
        };
        Self {
            ivars: ivars.iter().map(first).collect(),
            ignored: Vec::new(),
            answers: FxHashMap::default(),
        }
    }

    pub(super) fn set_ivar(&mut self, index: usize, value: Value<'r>) {
        self.ivars[index] = value;
        self.answers.clear();
    }

    pub(super) fn answer(&self, method: usize, name: &'r str) -> Option<bool> {
        self.answers.get(&(method, name)).copied()
    }

    /// Keeps an answer that came from these instance variables, if nothing can
    /// change inside of them.
    pub(super) fn keep(&mut self, method: usize, name: &'r str, from: &[usize], answer: bool) {
        let is_fixed = |index: &usize| {
            matches!(
                self.ivars[*index],
                Value::Nil
                    | Value::Bool(_)
                    | Value::Sym(_)
                    | Value::Hash(Dict::Ref(_))
                    | Value::Array(List::Ref(_))
                    | Value::Set(List::Ref(_))
            )
        };
        if from.iter().all(is_fixed) {
            self.answers.insert((method, name), answer);
        }
    }

    pub(super) fn ignore(&mut self, node: Node<'r>) {
        self.ignored.push(node);
    }

    pub(super) fn is_ignored(&self, node: Node<'r>) -> bool {
        self.ignored.iter().any(|ignored| ignored.is(node))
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
