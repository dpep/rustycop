//! Adapted from RuboCop's `style/redundant_regexp_constructor.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::cops::support::util::{is_space, sent_to};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantRegexpConstructor", |_| {
        Ok(RedundantRegexpConstructor)
    })
}

struct RedundantRegexpConstructor;

impl Cop for RedundantRegexpConstructor {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Regexp"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("Regexp"));
        let Some(call) = call.and_then(sent_to) else {
            return;
        };
        let mut arguments = call.arguments();
        let regexp = arguments.next().filter(|_| arguments.is_empty());
        let (Some(regexp), Some(method @ ("new" | "compile"))) = (
            regexp.filter(|it| it.kind() == Kind::Regexp),
            call.method_name(),
        ) else {
            return;
        };
        let message = format!("Remove the redundant `Regexp.{method}`.");
        cx.offense_with_fix(call, message, |fixer, cx| {
            if !is_ambiguous(call, regexp) && !heredoc::is_or_comment_lost(cx, call, regexp.span())
            {
                fixer.replace(call, regexp.source());
            }
        });
    }
}

/// `ambiguous_slash_regexp?`: after a method's name, `/ a/` would be a division.
fn is_ambiguous(call: Node<'_>, regexp: Node<'_>) -> bool {
    let strings = regexp.children().filter_map(Node::str_value);
    let first = strings.flat_map(str::chars).next();
    let start = call.span().start;
    regexp.is_slash_literal()
        && first.is_some_and(|it| it != '\0' && is_space(it) || it == '=')
        && call.ancestors().any(|it| {
            let first = it.first_argument().filter(|_| it.kind().is_call());
            it.is_command_call() && first.is_some_and(|it| it.span().start == start)
        })
}
