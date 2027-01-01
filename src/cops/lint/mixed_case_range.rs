//! Adapted from RuboCop's `lint/mixed_case_range.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::regexp_tree::{Expr, Part, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Ranges from upper to lower case ASCII letters may include unintended \
                       characters. Instead of `A-z` (which also includes several symbols) \
                       specify each range individually: `A-Za-z` and individually specify any \
                       symbols.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/MixedCaseRange", |_| Ok(MixedCaseRange))
}

struct MixedCaseRange;

impl Cop for MixedCaseRange {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Irange, Kind::Erange, Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Regexp {
            return check_regexp(node, cx);
        }
        let mut ends = node.children().map(Node::str_value);
        if let (Some(Some(first)), Some(Some(last))) = (ends.next(), ends.next())
            && is_unsafe(first, last)
        {
            cx.offense(node, MESSAGE);
        }
    }
}

fn check_regexp<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    if !node.source().contains('[') {
        return;
    }
    let Some(regexp) = Regexp::of(node, cx) else {
        return;
    };
    let is_set = |expr: &&Expr| matches!(expr.part, Part::Set | Part::Range);
    for set in regexp.exprs().filter(|expr| expr.part == Part::Set) {
        for range in set.children.iter().filter(is_set) {
            let [first, last, ..] = &range.children[..] else {
                continue;
            };
            if first.part != Part::Literal
                || last.part != Part::Literal
                || !is_unsafe(regexp.text(first), regexp.text(last))
            {
                continue;
            }
            let at = regexp.span(first.start, last.end);
            let mut sides = cx.text(at).split('-');
            let (Some(open), Some(close)) = (sides.next(), sides.next()) else {
                continue;
            };
            let (Some(upper), Some(lower)) = (letters(open), letters(close)) else {
                continue;
            };
            let side = |first: &str, last: &str| match first == last {
                true => first.to_owned(),
                false => format!("{first}-{last}"),
            };
            let replacement = side(open, upper.1) + &side(lower.0, close);
            cx.offense_with_fix(at, MESSAGE, |fixer, _| fixer.replace(at, replacement));
        }
    }
}

fn is_unsafe(first: &str, last: &str) -> bool {
    let is_single = |text: &str| text.chars().count() == 1;
    is_single(first) && is_single(last) && letters(first) != letters(last)
}

/// The range of letters that one is in.
fn letters(letter: &str) -> Option<(&'static str, &'static str)> {
    match letter.as_bytes() {
        [b'a'..=b'z'] => Some(("a", "z")),
        [b'A'..=b'Z'] => Some(("A", "Z")),
        _ => None,
    }
}
