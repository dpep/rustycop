//! Adapted from RuboCop's `style/explicit_block_argument.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::range_help::{Side, with_surrounding_comma};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, NodeId, Part, Slot, Span};
use std::collections::HashSet;

const MESSAGE: &str = "Consider using explicit block argument in the surrounding method's \
                       signature over `yield`.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ExplicitBlockArgument", |config| {
        Ok(ExplicitBlockArgument {
            is_modern: config.target_ruby() >= (3, 2),
        })
    })
}

struct ExplicitBlockArgument {
    /// Ruby can pass on an anonymous `*` or `**`.
    is_modern: bool,
}

/// The methods that a correction has given a block parameter.
#[derive(Default)]
struct Given(HashSet<NodeId>);

impl Cop for ExplicitBlockArgument {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Yield])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(block) = node.parent().filter(|parent| parent.kind() == Kind::Block) else {
            return;
        };
        let (Some(call), Some(end)) = (block.send_node(), block.loc(Part::End)) else {
            return;
        };
        if !block.body().is_some_and(|body| body.is(node)) || !passes_all(block, node) {
            return;
        }
        let Some(method) = node.ancestors().find(|around| around.kind().is_any_def()) else {
            return;
        };
        if method
            .arguments()
            .any(|argument| argument.kind() == Kind::ForwardArg)
        {
            return;
        }
        let parameter = method
            .last_argument()
            .filter(|last| last.kind() == Kind::Blockarg);
        let name = match parameter {
            Some(parameter) => parameter.name().unwrap_or_default(),
            None => "block",
        };
        cx.offense_with_fix(block, MESSAGE, |fixer, cx| {
            if parameter.is_none() && is_taken(method, name)
                || call.kind() == Kind::Zsuper && !self.can_forward(method)
            {
                return;
            }
            fixer.remove(Span::new(call.span().end, end.end));
            add_to_call(call, method, name, fixer, cx);
            if cx.state::<Given>().0.insert(method.id()) {
                add_to_method(method, name, fixer, cx);
            }
        });
    }
}

impl ExplicitBlockArgument {
    /// `zsuper_arguments_forwardable?`
    fn can_forward(&self, method: Node<'_>) -> bool {
        !method.arguments().any(|argument| match argument.kind() {
            Kind::Mlhs => true,
            Kind::Restarg | Kind::Kwrestarg => !self.is_modern && argument.name().is_none(),
            _ => false,
        })
    }
}

/// `yielding_arguments?`: the block yields just what it gets, in the same order.
fn passes_all(block: Node<'_>, node: Node<'_>) -> bool {
    let mut parameters = block.arguments();
    let same = |given: Node<'_>, parameter: Node<'_>| match (
        given.slots().next(),
        parameter.slots().next(),
    ) {
        (Some(Slot::Name(a)), Some(Slot::Name(b))) => a == b,
        (None | Some(Slot::Nil), None | Some(Slot::Nil)) => true,
        (Some(Slot::Node(a)), Some(Slot::Node(b))) => a.same_code(b),
        _ => false,
    };
    let mut given = node.arguments();
    given.all(|given| {
        parameters
            .next()
            .is_some_and(|parameter| same(given, parameter))
    }) && parameters.next().is_none()
}

/// `block_name_taken?`
fn is_taken(method: Node<'_>, name: &str) -> bool {
    let names = [
        Kind::Arg,
        Kind::Optarg,
        Kind::Restarg,
        Kind::Kwarg,
        Kind::Kwoptarg,
        Kind::Kwrestarg,
        Kind::Blockarg,
        Kind::Shadowarg,
        Kind::Lvasgn,
    ];
    let mut inside = method.descendants();
    inside.any(|node| node.is_any(&names) && node.name() == Some(name))
}

fn add_to_method(method: Node<'_>, name: &str, fixer: &mut Fixer, cx: &Cx<'_>) {
    if let Some(last) = method.last_argument() {
        append(last, name, fixer, cx);
    } else if let Some(empty) = method.args().filter(|args| args.loc(Part::Begin).is_some()) {
        fixer.replace(empty, format!("(&{name})"));
    } else if let Some(method_name) = method.loc(Part::Name) {
        fixer.insert_after(method_name, format!("(&{name})"));
    }
}

fn add_to_call(call: Node<'_>, method: Node<'_>, name: &str, fixer: &mut Fixer, cx: &Cx<'_>) {
    if let Some(last) = call.last_argument() {
        return append(last, name, fixer, cx);
    }
    if call.kind() == Kind::Send && call.is_method("[]") && call.loc(Part::Dot).is_none() {
        if let Some(brackets) = call.loc(Part::Selector) {
            fixer.replace(brackets, format!("[&{name}]"));
        }
        return;
    }
    let mut arguments = Vec::new();
    if call.kind() == Kind::Zsuper {
        arguments.extend(method.arguments().filter_map(|argument| {
            let name = argument.name().unwrap_or_default();
            match argument.kind() {
                Kind::Arg | Kind::Optarg => Some(name.to_owned()),
                Kind::Kwarg | Kind::Kwoptarg => Some(format!("{name}: {name}")),
                Kind::Restarg | Kind::Kwrestarg => Some(argument.source().to_owned()),
                _ => None,
            }
        }));
    }
    arguments.push(format!("&{name}"));
    let arguments = format!("({})", arguments.join(", "));
    match (call.loc(Part::Begin), call.loc(Part::End)) {
        (Some(begin), Some(end)) if call.is_parenthesized() => {
            fixer.replace(begin.join(end), arguments);
        }
        _ => fixer.insert_after(call, arguments),
    }
}

/// `insert_argument`
fn append(last: Node<'_>, name: &str, fixer: &mut Fixer, cx: &Cx<'_>) {
    let is_command = last.kind().is_call()
        && !last.is_parenthesized()
        && !last.is_operator_method()
        && !last.is_setter_method();
    if let (true, Some(first), Some(end), Some(selector)) = (
        is_command,
        last.first_argument(),
        last.last_argument(),
        last.loc(Part::Selector),
    ) {
        fixer.replace(Span::new(selector.end, first.span().start), "(");
        fixer.insert_after(end, ")");
    }
    if last.kind() == Kind::Blockarg {
        return;
    }
    let with_comma = with_surrounding_comma(cx, last, Side::Right);
    let comma = if cx.text(with_comma).ends_with(',') {
        ""
    } else {
        ","
    };
    fixer.insert_after(with_comma, format!("{comma} &{name}"));
}
