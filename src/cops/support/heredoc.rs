//! RuboCop's `Heredoc`.

use super::util::is_space;
use crate::plugin::{Cx, Node};

/// The heredocs of a file, as `on_heredoc` gets them.
pub fn all<'a>(cx: &Cx<'a>) -> impl Iterator<Item = Node<'a>> + use<'a> {
    let root = cx.root().into_iter();
    root.flat_map(|root| {
        let itself = Some(root).filter(|root| root.is_heredoc());
        itself.into_iter().chain(root.heredocs())
    })
}

/// The least indentation of the lines that aren't blank.
pub fn indent_level(code: &str) -> usize {
    let lines = code.split_inclusive('\n');
    let indentations = lines.filter_map(|line| {
        line.find(|c| !is_space(c)).or_else(|| {
            // The last line has no newline that makes it blank.
            (!line.ends_with('\n')).then_some(line.len())
        })
    });
    indentations.min().unwrap_or(0)
}
