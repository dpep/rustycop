//! Adapted from RuboCop's `style/redundant_filter_chain.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantFilterChain", |config| {
        let active_support = config.all_cops("ActiveSupportExtensionsEnabled");
        Ok(RedundantFilterChain {
            has_active_support: active_support.is_some_and(Value::is_truthy),
        })
    })
}

struct RedundantFilterChain {
    has_active_support: bool,
}

impl Cop for RedundantFilterChain {
    fn interests(&self) -> Interests {
        let interests = Interests::new().calls(&["any?", "empty?", "none?", "one?"]);
        match self.has_active_support {
            true => interests.calls(&["many?", "present?"]),
            false => interests,
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        let Some(filter) = filter(receiver) else {
            return;
        };
        if node.has_arguments() || node.has_block() {
            return;
        }
        let (Some(first), Some(second)) = (filter.method_name(), node.method_name()) else {
            return;
        };
        let (Some(from), Some(to)) = (filter.selector(), node.selector()) else {
            return;
        };
        let prefer = match second {
            "empty?" => "none?",
            "present?" => "any?",
            _ => second,
        };
        let message = format!("Use `{prefer}` instead of `{first}.{second}`.");
        cx.offense_with_fix(from.to(to), message, |fixer, _| {
            fixer.remove(Span::new(receiver.span().end, to.end));
            fixer.replace(from, prefer);
        });
    }
}

/// `a.select { }` or `a.select(&b)`
fn filter(node: Node<'_>) -> Option<Node<'_>> {
    let call = node.send_node().unwrap_or(node);
    let is_filter = matches!(call.method_name()?, "select" | "filter" | "find_all");
    let mut arguments = call.arguments();
    let first = arguments.next();
    let has_condition = match node.kind().is_any_block() {
        true => first.is_none(),
        false => first.is_some_and(|it| it.kind() == Kind::BlockPass) && arguments.is_empty(),
    };
    (call.kind().is_call() && is_filter && has_condition).then_some(call)
}
