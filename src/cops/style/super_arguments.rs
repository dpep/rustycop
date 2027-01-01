//! Adapted from RuboCop's `style/super_arguments.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Slot};

const MESSAGE: &str =
    "Call `super` without arguments and parentheses when the signature is identical.";
const WITH_BLOCK: &str = "Call `super` without arguments and parentheses when all positional \
                          and keyword arguments are forwarded.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SuperArguments", |_config| Ok(SuperArguments))
}

struct SuperArguments;

impl Cop for SuperArguments {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Super])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(method) = method_around(node) else {
            return;
        };
        // A bare `super` passes `(a, b)` on as it came.
        if method.arguments().any(|it| it.kind() == Kind::Mlhs) {
            return;
        }
        let parameters = method.args().into_iter().flat_map(Node::descendants);
        let parameters = parameters.filter(|it| it.is_any(Kind::ARGUMENT));
        let parameters: Vec<Node<'a>> = parameters.collect();
        let mut arguments = Vec::new();
        for argument in node.arguments() {
            match argument.kind() == Kind::Hash && !argument.has_braces() {
                true => arguments.extend(argument.children()),
                false => arguments.push(argument),
            }
        }
        let has_block = node.parent().is_some_and(|parent| is_sent_to(parent, node));
        let has_block_parameter = parameters.iter().any(|it| it.kind() == Kind::Blockarg);
        if parameters.len() - usize::from(has_block && has_block_parameter) != arguments.len() {
            return;
        }
        let mut pairs = parameters
            .iter()
            .zip(arguments.iter().map(Some).chain([None]));
        let is_same = pairs.all(|(parameter, argument)| {
            has_block && parameter.kind() == Kind::Blockarg
                || argument.is_some_and(|argument| passes_on(*argument, *parameter, method))
        });
        if is_same {
            let message = match parameters.len() == arguments.len() {
                true => MESSAGE,
                false => WITH_BLOCK,
            };
            cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, "super"));
        }
    }
}

/// The method that a bare `super` here would take arguments from. In a block it may be
/// another one, as with `define_method`.
fn method_around<'a>(node: Node<'a>) -> Option<Node<'a>> {
    for around in node.ancestors() {
        if around.kind().is_any_block() && !is_sent_to(around, node) {
            return None;
        }
        if around.kind().is_any_def() {
            return Some(around);
        }
    }
    None
}

/// `block_sends_to_super?`: the block is for this `super`, or for a call on it.
fn is_sent_to(block: Node<'_>, node: Node<'_>) -> bool {
    let call = block
        .kind()
        .is_any_block()
        .then(|| block.send_node())
        .flatten();
    call.is_some_and(|call| {
        let mut inside = call.each_node().filter(|it| it.kind() == Kind::Super);
        inside.any(|other| other.same_code(node))
    })
}

fn passes_on(argument: Node<'_>, parameter: Node<'_>, method: Node<'_>) -> bool {
    use Kind::*;
    let is_variable = |node: Option<Node<'_>>| {
        node.is_some_and(|node| node.kind() == Lvar && node.name() == parameter.name())
    };
    let is_anonymous = parameter.name().is_none();
    match parameter.kind() {
        Arg | Optarg => is_variable(Some(argument)),
        Restarg => match argument.kind() {
            ForwardedRestarg => is_anonymous,
            Splat => is_variable(argument.first_child()),
            _ => false,
        },
        Kwarg | Kwoptarg => {
            let (Some(key), Some(value)) = (argument.key(), argument.pair_value()) else {
                return false;
            };
            key.kind() == Sym
                && value.kind() == Lvar
                && key.source() == value.source()
                && key.name() == parameter.name()
        }
        Kwrestarg => match argument.kind() {
            ForwardedKwrestarg => is_anonymous,
            Kwsplat => is_variable(argument.first_child()),
            _ => false,
        },
        Blockarg if argument.kind() == BlockPass => {
            let Some(block) = argument.first_child() else {
                return is_anonymous;
            };
            // RuboCop doesn't look at what it is: `&:a` counts for `a`.
            match block.slots().next() {
                Some(Slot::Name(name)) => {
                    parameter.name() == Some(name) && !is_assigned(method, name)
                }
                Some(Slot::Nil) | None => is_anonymous,
                _ => false,
            }
        }
        ForwardArg => argument.kind() == ForwardedArgs,
        _ => false,
    }
}

/// `block_reassigned?`. `super` passes on the original block all the same.
fn is_assigned(method: Node<'_>, name: &str) -> bool {
    method.each_node().any(|node| {
        let target = match node.kind() {
            Kind::Lvasgn => Some(node),
            Kind::OrAsgn => node.lhs().filter(|target| !target.kind().is_call()),
            _ => None,
        };
        target.is_some_and(|target| target.name() == Some(name))
    })
}
