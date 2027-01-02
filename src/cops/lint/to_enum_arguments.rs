//! Adapted from RuboCop's `lint/to_enum_arguments.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ToEnumArguments", |_| Ok(ToEnumArguments))
}

struct ToEnumArguments;

impl Cop for ToEnumArguments {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["to_enum", "enum_for"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.receiver().is_some_and(|it| it.kind() != Kind::SelfRef) {
            return;
        }
        let method = node.ancestors().find(|it| it.kind().is_any_def());
        let (Some(method), Some(name)) = (method, node.first_argument()) else {
            return;
        };
        let arguments: Vec<Node<'_>> = node.arguments().skip(1).collect();
        if names_method(name, method) && !are_passed_on(&arguments, method) {
            cx.offense(node, "Ensure you correctly provided all the arguments.");
        }
    }
}

/// `method_name?`
fn names_method(name: Node<'_>, method: Node<'_>) -> bool {
    match name.kind() {
        Kind::Sym => name.name().is_some() && name.name() == method.method_name(),
        Kind::Send => {
            name.receiver().is_none()
                && !name.has_arguments()
                && matches!(name.method_name(), Some("__method__" | "__callee__"))
        }
        _ => false,
    }
}

/// `arguments_match?`: whether the enumerator gets what the method was given
fn are_passed_on(arguments: &[Node<'_>], method: Node<'_>) -> bool {
    use Kind::*;
    let mut index = 0;
    let mut parameters = method.arguments().filter(|it| it.kind() != Blockarg);
    parameters.all(|parameter| {
        let argument = arguments.get(index);
        if parameter.is_any(&[Arg, Restarg, Optarg]) {
            index += 1;
        }
        argument.is_some_and(|it| is_passed(*it, parameter))
    }) && !has_extra_positional(arguments, method)
        && !has_extra_keyword(arguments, method)
}

/// `argument_match?`
fn is_passed(argument: Node<'_>, parameter: Node<'_>) -> bool {
    let is_keywords = argument.kind() == Kind::Hash && !argument.has_braces();
    match parameter.kind() {
        Kind::Arg | Kind::Restarg => argument.source() == parameter.source(),
        Kind::Optarg => Some(argument.source()) == parameter.name(),
        Kind::Kwarg | Kind::Kwoptarg => {
            let is_same = |it: Option<Node<'_>>, kind| {
                it.is_some_and(|it| it.kind() == kind && it.name() == parameter.name())
            };
            let mut pairs = argument.pairs();
            is_keywords
                && pairs.any(|pair| {
                    is_same(pair.key(), Kind::Sym) && is_same(pair.pair_value(), Kind::Lvar)
                })
        }
        Kind::Kwrestarg => {
            is_keywords && double_splats(argument).any(|it| it.source() == parameter.source())
        }
        Kind::ForwardArg => argument.kind() == Kind::ForwardedArgs,
        _ => false,
    }
}

fn double_splats(hash: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let kinds = [Kind::Kwsplat, Kind::ForwardedKwrestarg];
    hash.children().filter(move |it| it.is_any(&kinds))
}

fn has_extra_positional(arguments: &[Node<'_>], method: Node<'_>) -> bool {
    use Kind::*;
    let count = |kinds: &[Kind]| method.arguments().filter(|it| it.is_any(kinds)).count();
    let expands = |it: &Node<'_>| it.is_any(&[Splat, ForwardedArgs, ForwardedRestarg]);
    if count(&[Restarg, ForwardArg]) > 0 || arguments.iter().any(expands) {
        return false;
    }
    let others = [Hash, Kwsplat, BlockPass, ForwardedKwrestarg];
    let positional = arguments.iter().filter(|it| !it.is_any(&others));
    positional.count() > count(&[Arg, Optarg])
}

fn has_extra_keyword(arguments: &[Node<'_>], method: Node<'_>) -> bool {
    use Kind::*;
    let takes_any = |it: Node<'_>| it.is_any(&[Kwrestarg, ForwardArg]);
    let expands = |it: &Node<'_>| it.kind() == ForwardedArgs || double_splats(*it).next().is_some();
    if method.arguments().any(takes_any) || arguments.iter().any(expands) {
        return false;
    }
    let takes = |key: Node<'_>| {
        let mut keywords = method
            .arguments()
            .filter(|it| it.is_any(&[Kwarg, Kwoptarg]));
        keywords.any(|it| it.name() == key.name())
    };
    let keys = arguments
        .iter()
        .flat_map(|it| it.pairs())
        .filter_map(Node::key);
    keys.filter(|key| key.kind() == Sym).any(|key| !takes(key))
}
