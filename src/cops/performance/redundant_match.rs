//! Adapted from rubocop-performance's `performance/redundant_match.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str =
    "Use `=~` in places where the `MatchData` returned by `#match` will not be used.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantMatch", |_| Ok(RedundantMatch))
}

struct RedundantMatch;

impl Cop for RedundantMatch {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["match"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(argument)) = (node.receiver(), only(node.arguments())) else {
            return;
        };
        let is_literal = |it: Node<'_>| it.is_any(&[Kind::Str, Kind::Regexp]);
        let parent = node.parent();
        if !is_literal(receiver) && !is_literal(argument)
            || node.is_value_used() && !parent.is_some_and(|it| wants_truthiness(it, node))
            || parent.is_some_and(|it| it.kind() == Kind::Block)
        {
            return;
        }
        cx.offense_with_fix(node, MESSAGE, |fixer, _| {
            if receiver.kind() == Kind::Regexp || argument.kind() == Kind::Regexp {
                let (left, right) = (receiver.source(), argument.source());
                let code = match needs_parentheses(argument) {
                    true => format!("{left} =~ ({right})"),
                    false => format!("{left} =~ {right}"),
                };
                fixer.replace(node, code);
            }
        });
    }
}

/// `only_truthiness_matters?`
fn wants_truthiness(around: Node<'_>, node: Node<'_>) -> bool {
    use Kind::{Case, If, Until, UntilPost, While, WhilePost};
    around.is_any(&[If, While, Until, Case, WhilePost, UntilPost])
        && around.place(0).is_some_and(|it| it.is(node))
}

fn needs_parentheses(argument: Node<'_>) -> bool {
    match argument.kind() {
        Kind::If => argument.is_ternary(),
        Kind::And | Kind::Or | Kind::Irange | Kind::Erange => true,
        Kind::Send | Kind::Csend | Kind::Yield | Kind::Super => {
            let binds_tighter = matches!(
                argument.method_name(),
                Some(
                    "|" | "^"
                        | "&"
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "**"
                        | ">"
                        | ">="
                        | "<"
                        | "<="
                        | "<<"
                        | ">>"
                )
            );
            argument.has_arguments() && !argument.is_parenthesized() && !binds_tighter
        }
        _ => false,
    }
}
