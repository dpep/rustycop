//! Adapted from RuboCop's `lint/useless_rescue.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessRescue", |_| Ok(UselessRescue))
}

struct UselessRescue;

impl Cop for UselessRescue {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Rescue])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(clause) = node.resbody_branches().last()
            && only_reraises(clause)
        {
            cx.offense(clause, "Useless `rescue` detected.");
        }
    }
}

fn only_reraises(clause: Node<'_>) -> bool {
    let variable = clause.exception_variable().map(Node::source);
    let Some(raise) = clause.body().filter(|it| it.kind() == Kind::Send) else {
        return false;
    };
    let mut arguments = raise.arguments();
    let raises_same = match arguments.next().map(Node::source) {
        None | Some("$!" | "$ERROR_INFO") => true,
        raised => raised == variable,
    };
    raise.is_command("raise")
        && raises_same
        && arguments.is_empty()
        && !variable.is_some_and(|it| is_used_in_ensure(clause, it))
}

/// `use_exception_variable_in_ensure?`
fn is_used_in_ensure(clause: Node<'_>, variable: &str) -> bool {
    let ensure = clause.ancestors().find(|it| it.kind() == Kind::Ensure);
    ensure.and_then(Node::ensure_branch).is_some_and(|branch| {
        let mut inside = branch.descendants();
        inside.any(|it| it.kind() == Kind::Lvar && it.source() == variable)
    })
}
