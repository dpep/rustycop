//! Adapted from RuboCop's `style/select_by_range.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only_parameter;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SelectByRange", |_| Ok(SelectByRange))
}

struct SelectByRange;

impl Cop for SelectByRange {
    fn interests(&self) -> Interests {
        let names = ["select", "filter", "find_all", "reject", "find", "detect"];
        Interests::new().blocks_of(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((range, is_negated)) = range(node) else {
            return;
        };
        let (Some(method), Some(name)) = (
            node.method_name(),
            node.send_node().and_then(Node::selector),
        ) else {
            return;
        };
        if node.receiver().is_some_and(is_hash) {
            return;
        }
        let grep = match is_negated != (method == "reject") {
            true => "grep_v",
            false => "grep",
        };
        let first = match method {
            "find" | "detect" => ".first",
            _ => "",
        };
        let prefer = if first.is_empty() {
            grep.to_owned()
        } else {
            format!("{grep}(...){first}")
        };
        let message = format!("Prefer `{prefer}` to `{method}` with a range check.");
        cx.offense_with_fix(node, message, |fixer, _| {
            let at = Span::new(name.start, node.span().end);
            fixer.replace(at, format!("{grep}({range}){first}"));
        });
    }
}

/// `receiver_allowed?`
fn is_hash(node: Node<'_>) -> bool {
    let is_hash_class = |it: Node<'_>| it.kind() == Kind::Const && it.name() == Some("Hash");
    let call = match node.kind() {
        Kind::Hash => return true,
        Kind::Const => return node.is_global_const("ENV"),
        Kind::Block => node.send_node().filter(|it| it.is_method("new")),
        _ => Some(node),
    };
    call.filter(|it| it.kind().is_call())
        .is_some_and(|call| match call.method_name() {
            Some("new" | "[]") => call.receiver().is_some_and(is_hash_class),
            Some("to_h" | "to_hash") => true,
            _ => false,
        })
}

/// The range that the block compares its parameter with, and whether it takes those outside
fn range(block: Node<'_>) -> Option<(String, bool)> {
    let body = block.body().filter(|it| it.kind() == Kind::Send)?;
    let parameter = only_parameter(block)?;
    let is_negated = body.is_method("!") && !body.has_arguments();
    let check = match is_negated {
        true => inside_parentheses(body.receiver()?)?,
        false => body,
    };
    let on = check.receiver().filter(|_| check.kind() == Kind::Send)?;
    let is_parameter = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(parameter);
    let mut arguments = check.arguments();
    let first = arguments.next()?;
    let range = match check.method_name()? {
        "between?" => {
            let last = arguments.next().filter(|_| is_parameter(on))?;
            format!("{}..{}", first.source(), last.source())
        }
        "cover?" | "include?" if is_parameter(first) => {
            let range = inside_parentheses(on).filter(|it| it.is_any(Kind::RANGE))?;
            range.source().to_owned()
        }
        _ => return None,
    };
    arguments.is_empty().then_some((range, is_negated))
}

/// The only node in parentheses, or the node without any
fn inside_parentheses(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() != Kind::Begin {
        return Some(node);
    }
    let mut inside = node.children();
    inside.next().filter(|_| inside.is_empty())
}
