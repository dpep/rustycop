//! Adapted from RuboCop's `lint/redundant_require_statement.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{
    Side, Space, for_statement_removal, with_surrounding_space,
};
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantRequireStatement", |config| {
        let ruby = config.target_ruby();
        Ok(RedundantRequireStatement { ruby })
    })
}

struct RedundantRequireStatement {
    ruby: (u8, u8),
}

impl Cop for RedundantRequireStatement {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["require"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let (None, Some(feature), None) = (node.receiver(), arguments.next(), arguments.next())
        else {
            return;
        };
        let feature = feature.str_value().filter(|_| feature.kind() == Kind::Str);
        let since = match feature {
            Some("enumerator") => (0, 0),
            Some("thread") => (2, 1),
            Some("rational" | "complex") => (2, 2),
            Some("ruby2_keywords") => (2, 7),
            Some("fiber") => (3, 1),
            Some("set") => (3, 2),
            Some("pathname") => (4, 0),
            _ => return,
        };
        if self.ruby < since || !is_statement(node, cx) {
            return;
        }
        cx.offense_with_fix(
            node,
            "Remove unnecessary `require` statement.",
            |fixer, cx| match node.parent().filter(|parent| parent.is_modifier_form()) {
                Some(modifier) => {
                    fixer.insert_after(modifier, "\nend");
                    let space = Space {
                        side: Side::Right,
                        ..Space::default()
                    };
                    fixer.remove(with_surrounding_space(cx, node, space));
                }
                None => fixer.remove(for_statement_removal(cx, node)),
            },
        );
    }
}

/// Not where its value counts.
fn is_statement(node: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let is = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(node));
    match parent.kind() {
        Begin | Kwbegin | Ensure => true,
        Rescue => {
            let first = parent.resbody_branches().next();
            !first.is_some_and(|first| is_rescue_modifier(cx, first))
        }
        If => !parent.is_ternary() && !is(parent.condition()),
        While | Until => !is(parent.condition()),
        Case | CaseMatch => is(parent.else_branch()),
        Resbody => is(parent.body()) && !is_rescue_modifier(cx, parent),
        Def | Defs => is(parent.body()) && !parent.is_endless(),
        Class | Module | Sclass | Block | Numblock | Itblock | When | InPattern | For => {
            is(parent.body())
        }
        _ => false,
    }
}
