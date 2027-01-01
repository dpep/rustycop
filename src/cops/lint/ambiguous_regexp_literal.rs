//! Adapted from RuboCop's `lint/ambiguous_regexp_literal.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::util::add_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AmbiguousRegexpLiteral", |_| {
        Ok(AmbiguousRegexpLiteral)
    })
}

const MESSAGE: &str = "Ambiguous regexp literal. Parenthesize the method arguments if it's \
                       surely a regexp literal, or add a whitespace to the right of the `/` if \
                       it should be a division.";

struct AmbiguousRegexpLiteral;

impl Cop for AmbiguousRegexpLiteral {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for warning in cx.warnings() {
            if warning.kind != "ambiguous_slash" {
                continue;
            }
            let mut nodes = cx.root().into_iter().flat_map(Node::each_node);
            let regexp = nodes.find(|node| {
                node.kind() == Kind::Regexp && node.span().start == warning.span.start
            });
            let Some((regexp, parent)) = regexp.and_then(|regexp| Some((regexp, regexp.parent()?)))
            else {
                continue;
            };
            cx.offense_with_fix(warning.span, MESSAGE, |fixer, cx| {
                add_parentheses(fixer, outermost(parent, regexp), cx);
            });
        }
    }
}

/// The call to parenthesize, looking up from the regexp's parent.
fn outermost<'a>(mut node: Node<'a>, regexp: Node<'a>) -> Node<'a> {
    while let Some(parent) = node.parent() {
        let has_regexp = node.kind().is_call()
            && (node.first_argument()).is_some_and(|arg| arg.kind() == Kind::Regexp);
        let goes_on = (parent.kind().is_call() && node.receiver().is_some())
            || is_chained_on(parent, regexp)
            || node.kind() == Kind::Pair
            || parent.kind() == Kind::Pair
            || (node.kind() == Kind::Hash && !node.has_braces());
        if has_regexp || !goes_on {
            break;
        }
        node = parent;
    }
    node
}

/// Two calls are made on the regexp, one on the other.
fn is_chained_on(call: Node<'_>, regexp: Node<'_>) -> bool {
    let first = call.receiver().and_then(Node::receiver);
    call.parent().is_some() && first.is_some_and(|first| first.same_code(regexp))
}
