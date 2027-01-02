//! Adapted from rubocop-performance's `performance/detect.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Map, Node, Span, Value};

const SELECTIONS: [&str; 3] = ["select", "find_all", "filter"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Detect", |config| {
        let methods = config.for_cop("Style/CollectionMethods");
        let methods = methods.get("PreferredMethods").and_then(Value::as_map);
        let detect = |methods: &Map| {
            methods
                .get("detect")
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        Ok(Detect {
            preferred: methods.map(|it| detect(it).unwrap_or("detect".to_owned())),
        })
    })
}

struct Detect {
    /// `None` if `Style/CollectionMethods` has no `PreferredMethods`.
    preferred: Option<String>,
}

impl Cop for Detect {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["first", "last", "[]"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        let (call, body) = match receiver.kind() {
            Kind::Block => (receiver.send_node(), receiver.body()),
            _ => (Some(receiver), None),
        };
        let is_selection = |it: &Node<'_>| {
            it.kind().is_call()
                && it
                    .method_name()
                    .is_some_and(|name| SELECTIONS.contains(&name))
        };
        let Some(call) = call.filter(is_selection) else {
            return;
        };
        let is_block = receiver.kind() == Kind::Block;
        let passes_block = || {
            call.first_argument()
                .is_some_and(|it| it.kind() == Kind::BlockPass)
        };
        if is_block && call.has_arguments() || body.is_none() && !passes_block() {
            return;
        }
        let is_lazy = |it: Node<'_>| it.kind().is_call() && it.is_method("lazy");
        if call
            .receiver()
            .is_some_and(|it| is_lazy(it) && it.receiver().is_some())
        {
            return;
        }
        let Some((second, is_last)) = taken(node, call) else {
            return;
        };
        let (Some(start), Some(selector)) = (call.selector(), node.selector()) else {
            return;
        };
        let Some(preferred) = &self.preferred else {
            return cx.hand_over("RuboCop fails without `PreferredMethods`");
        };
        let first = call.method_name().unwrap_or_default();
        let prefer = match is_last {
            true => format!("reverse.{}", preferred),
            false => preferred.clone(),
        };
        let message = format!("Use `{prefer}` instead of `{first}{second}`.");
        let at = Span::new(start.start, selector.end);
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.remove(Span::new(receiver.span().end, selector.end));
            fixer.replace(start, prefer);
        });
    }
}

/// How the one element is taken, and whether that is the last one.
fn taken(node: Node<'_>, call: Node<'_>) -> Option<(&'static str, bool)> {
    let mut arguments = node.arguments();
    let index = arguments.next();
    if arguments.next().is_some() {
        return None;
    }
    match (node.method_name()?, index) {
        ("first", None) => Some((".first", false)),
        ("last", None) => Some((".last", true)),
        ("[]", Some(index)) if call.kind() == Kind::Send => match index.value()? {
            Literal::Int(0) => Some(("[0]", false)),
            Literal::Int(-1) => Some(("[-1]", true)),
            _ => None,
        },
        _ => None,
    }
}
