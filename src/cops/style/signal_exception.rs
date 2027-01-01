use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    OnlyRaise,
    OnlyFail,
    /// `fail` to signal an exception, and `raise` to signal it again.
    Semantic,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SignalException", |config| {
        let styles = [
            ("only_raise", Style::OnlyRaise),
            ("only_fail", Style::OnlyFail),
            ("semantic", Style::Semantic),
        ];
        let style = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(SignalException { style })
    })
}

struct SignalException {
    style: Style,
}

/// What a `rescue` has decided about.
#[derive(Default)]
struct Settled(HashSet<NodeId>);

#[derive(Default)]
struct DefinesFail(Option<bool>);

impl Cop for SignalException {
    fn interests(&self) -> Interests {
        match self.style {
            Style::OnlyRaise => Interests::new().sends(&["fail"]),
            Style::OnlyFail => Interests::new().sends(&["raise"]),
            Style::Semantic => Interests::new().sends(&["raise"]).kinds(&[Kind::Rescue]),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Rescue {
            check_rescue(node, cx);
            return;
        }
        let (name, other, message) = match self.style {
            Style::OnlyRaise => ("fail", "raise", "Always use `raise` to signal exceptions."),
            Style::OnlyFail => ("raise", "fail", "Always use `fail` to signal exceptions."),
            Style::Semantic => ("raise", "fail", SIGNAL_MESSAGE),
        };
        if !is_call_of(node, name)
            || self.style == Style::OnlyRaise && defines_fail(cx)
            || self.style == Style::Semantic && cx.state::<Settled>().0.contains(&node.id())
        {
            return;
        }
        report(node, other, message, cx);
    }
}

const SIGNAL_MESSAGE: &str = "Use `fail` instead of `raise` to signal exceptions.";
const RETHROW_MESSAGE: &str = "Use `raise` instead of `fail` to rethrow exceptions.";

fn check_rescue<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    for clause in node.resbody_branches() {
        for call in calls_of("fail", clause) {
            report(call, "raise", RETHROW_MESSAGE, cx);
        }
        let raises = calls_of("raise", clause).into_iter().map(Node::id);
        cx.state::<Settled>().0.extend(raises);
    }
}

fn report<'a>(call: Node<'a>, other: &'static str, message: &'static str, cx: &mut Cx<'a>) {
    if let Some(selector) = call.selector() {
        cx.offense_with_fix(selector, message, |fixer, _| fixer.replace(selector, other));
    }
}

/// Those in the node, but not in a `rescue` inside it, which has its own say.
fn calls_of<'a>(name: &str, within: Node<'a>) -> Vec<Node<'a>> {
    let mut calls = Vec::new();
    let mut nodes = within.each_node();
    while let Some(node) = nodes.next() {
        if node.kind() == Kind::Rescue {
            nodes.skip_children();
        } else if node.kind() == Kind::Send && is_call_of(node, name) {
            calls.push(node);
        }
    }
    calls
}

fn is_call_of(call: Node<'_>, name: &str) -> bool {
    call.is_method(name)
        && call
            .receiver()
            .is_none_or(|on| on.is_global_const("Kernel"))
}

fn defines_fail(cx: &mut Cx<'_>) -> bool {
    if let DefinesFail(Some(known)) = cx.state() {
        return *known;
    }
    let mut nodes = cx.root().into_iter().flat_map(Node::each_node);
    let defines = nodes.any(|node| node.kind().is_any_def() && node.is_method("fail"));
    cx.state::<DefinesFail>().0 = Some(defines);
    defines
}
