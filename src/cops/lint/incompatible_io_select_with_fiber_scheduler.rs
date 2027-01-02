//! Adapted from RuboCop's `lint/incompatible_io_select_with_fiber_scheduler.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{only, sent_to};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/IncompatibleIoSelectWithFiberScheduler", |_| {
        Ok(IncompatibleIoSelectWithFiberScheduler)
    })
}

struct IncompatibleIoSelectWithFiberScheduler;

impl Cop for IncompatibleIoSelectWithFiberScheduler {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["IO"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("IO"));
        let call = call.and_then(sent_to).filter(|it| it.is_method("select"));
        let Some(call) = call else {
            return;
        };
        let mut arguments = call.arguments();
        let (read, write) = (arguments.next(), arguments.next());
        let (exceptional, timeout) = (arguments.next(), arguments.next());
        if exceptional.is_some_and(|it| it.slots().next().is_some()) {
            return;
        }
        let waits = match (read.and_then(only_io), write.and_then(only_io)) {
            (Some(io), None) if is_nothing(write) => Some((io, "wait_readable")),
            (None, Some(io)) if is_nothing(read) => Some((io, "wait_writable")),
            _ => None,
        };
        let Some((io, method)) = waits else {
            return;
        };
        let timeout = timeout.map_or(String::new(), |it| format!("({})", it.source()));
        let prefer = format!("{}.{method}{timeout}", io.source());
        let message = format!("Use `{prefer}` instead of `{}`.", call.source());
        cx.offense_with_fix(call, message, |fixer, _| {
            if !call.parent().is_some_and(Node::is_assignment) {
                fixer.replace(call, prefer);
            }
        });
    }
}

/// `a` in `[a]`
fn only_io(list: Node<'_>) -> Option<Node<'_>> {
    let list = Some(list).filter(|it| it.kind() == Kind::Array)?;
    only(list.children()).filter(|it| it.kind() != Kind::Splat)
}

fn is_nothing(list: Option<Node<'_>>) -> bool {
    list.is_none_or(|it| match it.kind() {
        Kind::Array => it.children().is_empty(),
        kind => kind == Kind::Nil,
    })
}
