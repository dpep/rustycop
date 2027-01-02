//! Adapted from rubocop-performance's `performance/constant_regexp.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str =
    "Extract this regexp into a constant, memoize it, or append an `/o` option to its options.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ConstantRegexp", |_| Ok(ConstantRegexp))
}

struct ConstantRegexp;

impl Cop for ConstantRegexp {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut inserted = node
            .children()
            .filter(|it| it.kind() == Kind::Begin)
            .peekable();
        if inserted.peek().is_none()
            || !inserted.all(|it| it.first_child().is_some_and(is_constant))
            || node.has_regexp_option('o')
        {
            return;
        }
        let mut around = node.ancestors();
        if !around.any(|it| it.is_any(&[Kind::Casgn, Kind::OrAsgn])) {
            cx.offense_with_fix(node, MESSAGE, |fixer, _| fixer.insert_after(node, "o"));
        }
    }
}

/// A constant, or `Regexp.escape` of one
fn is_constant(node: Node<'_>) -> bool {
    let is_const = |it: Node<'_>| it.kind() == Kind::Const;
    let is_regexp = |it: Node<'_>| is_const(it) && it.source() == "Regexp";
    is_const(node)
        || node.kind() == Kind::Send
            && node.is_method("escape")
            && node.receiver().is_some_and(is_regexp)
            && only(node.arguments()).is_some_and(is_const)
}
