//! Adapted from RuboCop's `lint/suppressed_exception_in_number_conversion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SuppressedExceptionInNumberConversion", |_| {
        Ok(SuppressedExceptionInNumberConversion)
    })
    .min_ruby(2, 6)
}

struct SuppressedExceptionInNumberConversion;

impl Cop for SuppressedExceptionInNumberConversion {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Rescue])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((conversion, whole)) = suppressed(node) else {
            return;
        };
        let pairs = conversion.arguments().flat_map(Node::pairs);
        let is_exception = |key: Node<'_>| {
            key.kind() == Kind::Sym && key.value() == Some(Literal::Str("exception"))
        };
        if pairs.filter_map(Node::key).any(is_exception) {
            return;
        }
        let arguments = conversion.arguments().map(Node::source);
        let arguments: Vec<&str> = arguments.chain(["exception: false"]).collect();
        let name = conversion.method_name().unwrap_or_default();
        let mut prefer = format!("{name}({})", arguments.join(", "));
        if let Some(receiver) = conversion.receiver()
            && let Some(dot) = conversion.loc(Part::Dot)
        {
            prefer = format!("{}{}{prefer}", receiver.source(), cx.text(dot));
        }
        cx.offense_with_fix(whole, format!("Use `{prefer}` instead."), |fixer, _| {
            fixer.replace(whole, prefer);
        });
    }
}

/// The conversion, and what gives `nil` when it raises: its `rescue`, or the `begin` around it
fn suppressed(rescue: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let conversion = rescue.body().filter(|it| is_conversion(*it))?;
    let mut clauses = rescue.resbody_branches();
    let clause = clauses.next()?;
    if clauses.next().is_some()
        || rescue.else_branch().is_some()
        || clause.exception_variable().is_some()
    {
        return None;
    }
    let body = clause.body();
    let gives_nil = body.is_some_and(|it| it.kind() == Kind::Nil);
    let is_whole = |it: &Node<'_>| it.kind() == Kind::Kwbegin && only(it.children()).is_some();
    let whole = rescue.parent().filter(is_whole);
    let whole = whole.filter(|_| gives_nil || body.is_none());
    if let Some(whole) = whole {
        let mut exceptions = clause.exceptions();
        return exceptions
            .all(|it| EXPECTED.contains(&it.source()))
            .then_some((conversion, whole));
    }
    (gives_nil && clause.exceptions().is_empty()).then_some((conversion, rescue))
}

const EXPECTED: [&str; 4] = [
    "ArgumentError",
    "TypeError",
    "::ArgumentError",
    "::TypeError",
];

/// `numeric_method?`
fn is_conversion(node: Node<'_>) -> bool {
    let most = match node.method_name() {
        Some("Integer" | "BigDecimal" | "Complex" | "Rational") => 2,
        Some("Float") => 1,
        _ => return false,
    };
    let receiver = node.receiver();
    node.kind().is_call()
        && receiver.is_none_or(|it| it.is_global_const("Kernel"))
        && (1..=most).contains(&node.arguments().count())
}
