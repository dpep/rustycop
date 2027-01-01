//! How far the parts of a hash are from where a style wants them: RuboCop's
//! `HashAlignmentStyles`.

use super::util::begins_its_line;
use crate::plugin::{Cx, Kind, Node, Part};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HashStyle {
    /// Keys to the left, and one space before each value.
    Key,
    /// Keys to the left, and values in a column.
    Table,
    /// Keys to the right, so that separators are in a column.
    Separator,
}

/// How far to the right each part has to go. All zeros where there is nothing to do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deltas {
    pub key: i64,
    pub separator: i64,
    pub value: i64,
}

impl HashStyle {
    /// `checkable_layout?`
    pub fn can_check(self, hash: Node<'_>) -> bool {
        if self == Self::Key {
            return true;
        }
        let Some(first) = hash.pairs().next() else {
            return false;
        };
        let pairs = || hash.pairs().zip(hash.pairs().skip(1));
        let has_later_value = |pair: Node<'_>| {
            let (key, value) = (pair.key(), pair.pair_value());
            key.map(Node::last_line) != value.map(Node::first_line)
        };
        let elements = || hash.children().zip(hash.children().skip(1));
        !first.is_value_omission()
            && pairs().all(|(a, b)| a.has_hash_rocket() == b.has_hash_rocket())
            && !pairs().any(|(a, b)| a.is_same_line(b))
            && !hash.pairs().any(has_later_value)
            && !elements().any(|(a, b)| {
                b.kind() == Kind::Pair && !b.is(first) && a.last_line() == b.first_line()
            })
    }
}

/// A style as it applies to one hash.
pub struct HashLayout<'a> {
    style: HashStyle,
    first: Node<'a>,
    /// Where the separators of a table go, and how wide the widest one is.
    table: (i64, i64),
}

impl<'a> HashLayout<'a> {
    pub fn new(style: HashStyle, hash: Node<'a>, first: Node<'a>, cx: &Cx<'a>) -> Self {
        let table = match style {
            HashStyle::Table => (operator_column(hash, first, cx), delimiter_width(hash)),
            _ => (0, 0),
        };
        Self {
            style,
            first,
            table,
        }
    }

    pub fn deltas_for_first_pair(&self, cx: &Cx<'a>) -> Deltas {
        let (separator, value) = match self.style {
            HashStyle::Key => (
                key_separator_delta(self.first, cx),
                key_value_delta(self.first, cx),
            ),
            HashStyle::Table => {
                let separator = self.separator_delta(self.first, 0, cx);
                (separator, self.value_delta(self.first, cx) - separator)
            }
            HashStyle::Separator => (0, 0),
        };
        Deltas {
            key: 0,
            separator,
            value,
        }
    }

    pub fn deltas(&self, pair: Node<'a>, cx: &Cx<'a>) -> Deltas {
        let begins_its_line = begins_its_line(cx, pair);
        if self.style == HashStyle::Key {
            if !begins_its_line {
                return Deltas::default();
            }
            return Deltas {
                key: key_delta(self.first, pair, cx),
                separator: key_separator_delta(pair, cx),
                value: key_value_delta(pair, cx),
            };
        }
        let key_is_multiline = pair.key().is_some_and(Node::is_multiline);
        let is_separator = self.style == HashStyle::Separator;
        if !begins_its_line && !pair.is(self.first)
            || is_separator
                && (key_is_multiline || self.first.key().is_some_and(Node::is_multiline))
        {
            return Deltas::default();
        }
        let key = if is_separator {
            right_key_delta(self.first, pair, cx)
        } else {
            key_delta(self.first, pair, cx)
        };
        let shift = if key_is_multiline { 0 } else { key };
        let separator = self.separator_delta(pair, shift, cx);
        Deltas {
            key,
            separator,
            value: self.value_delta(pair, cx) - shift - separator,
        }
    }

    fn separator_delta(&self, pair: Node<'a>, shift: i64, cx: &Cx<'a>) -> i64 {
        if !pair.has_hash_rocket() {
            return 0;
        }
        let expected = match self.style {
            HashStyle::Table => self.table.0,
            // `delimiter_delta`
            _ if self.first.is_same_line(pair) || !self.first.has_hash_rocket() => return -shift,
            _ => operator(self.first, cx).0,
        };
        expected - operator(pair, cx).0 - shift
    }

    fn value_delta(&self, pair: Node<'a>, cx: &Cx<'a>) -> i64 {
        if pair.is_value_omission() {
            return 0;
        }
        let expected = match self.style {
            HashStyle::Table => self.table.0 + self.table.1 - 1,
            _ if pair.is(self.first) => return 0,
            _ => operator(self.first, cx).1 + 1,
        };
        expected - value_column(pair, cx)
    }
}

/// How far a pair or double splat is from the first pair's column, unless it is on the
/// same line: `key_delta`.
pub fn key_delta(first: Node<'_>, other: Node<'_>, cx: &Cx<'_>) -> i64 {
    if first.is_same_line(other) {
        return 0;
    }
    column(cx, first.span().start) - column(cx, other.span().start)
}

/// The same for where the keys end.
fn right_key_delta(first: Node<'_>, other: Node<'_>, cx: &Cx<'_>) -> i64 {
    let (Some(a), Some(b)) = (first.key(), other.key()) else {
        return 0;
    };
    if first.is_same_line(other) {
        return 0;
    }
    column(cx, a.span().end) - column(cx, b.span().end)
}

fn key_separator_delta(pair: Node<'_>, cx: &Cx<'_>) -> i64 {
    match pair.key() {
        Some(key) if pair.has_hash_rocket() => {
            column(cx, key.span().end) + 1 - operator(pair, cx).0
        }
        _ => 0,
    }
}

fn key_value_delta(pair: Node<'_>, cx: &Cx<'_>) -> i64 {
    let line = |node: Option<Node<'_>>| node.map(Node::first_line);
    if line(pair.key()) != line(pair.pair_value()) || pair.is_value_omission() {
        return 0;
    }
    operator(pair, cx).1 + 1 - value_column(pair, cx)
}

/// `target_operator_column`
fn operator_column(hash: Node<'_>, first: Node<'_>, cx: &Cx<'_>) -> i64 {
    let keys = hash.pairs().filter_map(Node::key);
    let columns = keys.map(|key| {
        if key.is_multiline() {
            return column(cx, key.span().end) + 1;
        }
        let width = i64::from(cx.source().chars(key.span()));
        column(cx, first.span().start) + width + 1
    });
    columns.max().unwrap_or(0)
}

fn delimiter_width(hash: Node<'_>) -> i64 {
    let has_rocket = hash.pairs().any(Node::has_hash_rocket);
    if has_rocket { 4 } else { 2 }
}

/// The columns where a pair's separator starts and ends.
fn operator(pair: Node<'_>, cx: &Cx<'_>) -> (i64, i64) {
    let at = pair.loc(Part::Operator).unwrap_or(pair.span());
    (column(cx, at.start), column(cx, at.end))
}

fn value_column(pair: Node<'_>, cx: &Cx<'_>) -> i64 {
    let value = pair.pair_value().unwrap_or(pair);
    column(cx, value.span().start)
}

fn column(cx: &Cx<'_>, offset: u32) -> i64 {
    cx.column(offset).into()
}
