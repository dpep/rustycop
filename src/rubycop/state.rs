//! What a cop remembers from one callback to the next in a file.

use super::value::Value;
use crate::tree::{Node, Part};

pub(super) struct FileState<'r> {
    /// By their place in `Program::ivars`.
    pub(super) ivars: Vec<Value<'r>>,
    ignored: Vec<Node<'r>>,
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
        }
    }

    pub(super) fn set_ivar(&mut self, index: usize, value: Value<'r>) {
        self.ivars[index] = value;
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
