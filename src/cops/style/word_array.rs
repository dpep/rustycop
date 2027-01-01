//! Adapted from RuboCop's `style/word_array.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_array::PercentArrays;
use crate::cops::support::util::to_string_literal;
use crate::plugin::{
    ConfigError, Cop, CopDef, Cx, Interests, Kind, Literal, Node, NodeId, RubyRegex, Value,
};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/WordArray", |config| {
        let word = match config.get("WordRegex") {
            Some(Value::Regexp(literal)) => RubyRegex::from_literal(literal),
            Some(Value::Str(source)) => RubyRegex::new(source),
            _ => Err("WordRegex is not a regexp".into()),
        };
        Ok(WordArray {
            arrays: PercentArrays::new(config, 'w', "words")?,
            word: word.map_err(ConfigError)?,
        })
    })
}

struct WordArray {
    arrays: PercentArrays,
    word: RubyRegex,
}

/// Whether an array is a list of arrays of which one has words that need quotes.
#[derive(Default)]
struct Matrices(HashMap<NodeId, bool>);

impl Cop for WordArray {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_percent_string_array() {
            let needs_brackets = node.children().any(|item| is_unfit(item));
            self.arrays
                .check_percent(node, needs_brackets, to_string_literal, cx);
        } else if node.has_square_brackets()
            && node.first_child().is_some()
            && node.children().all(|item| item.kind() == Kind::Str)
            && !node.children().any(Node::is_heredoc)
            && !self.is_complex(node)
            && !self.is_in_matrix(node, cx)
        {
            self.arrays.check_bracketed(node, cx);
        }
    }
}

impl WordArray {
    /// `complex_content?`
    fn is_complex(&self, array: Node<'_>) -> bool {
        array.children().any(|item| {
            let is_word = |text| self.word.is_match(text);
            is_unfit(item) || item.str_value().is_some_and(|text| !is_word(text))
        })
    }

    /// `within_matrix_of_complex_content?`
    fn is_in_matrix<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) -> bool {
        let Some(matrix) = node.parent().filter(|parent| parent.kind() == Kind::Array) else {
            return false;
        };
        if let Some(&known) = cx.state::<Matrices>().0.get(&matrix.id()) {
            return known;
        }
        let is_matrix = matrix.children().all(|row| row.kind() == Kind::Array)
            && matrix.children().any(|row| self.is_complex(row));
        cx.state::<Matrices>().0.insert(matrix.id(), is_matrix);
        is_matrix
    }
}

/// A string with a space, or one that isn't UTF-8.
fn is_unfit(item: Node<'_>) -> bool {
    match item.value() {
        Some(Literal::Str(text)) => text.contains(' '),
        Some(Literal::Bytes(_)) => item.kind() == Kind::Str,
        _ => false,
    }
}
