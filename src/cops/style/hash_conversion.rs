//! Adapted from RuboCop's `style/hash_conversion.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::util::{add_parentheses, sent_to};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashConversion", |config| {
        let allows_splat = config.get("AllowSplatArgument");
        Ok(HashConversion {
            allows_splat: allows_splat.is_none_or(Value::is_truthy),
        })
    })
}

struct HashConversion {
    allows_splat: bool,
}

impl Cop for HashConversion {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Hash"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("Hash"));
        let call = call.and_then(sent_to).filter(|it| it.is_method("[]"));
        let Some(call) = call.filter(|it| !is_part_of_ignored_node(cx, *it)) else {
            return;
        };
        let arguments: Vec<_> = call.arguments().collect();
        match arguments[..] {
            [only] => self.check_single(call, only, cx),
            _ => check_several(call, &arguments, cx),
        }
        ignore_node(cx, call);
    }
}

impl HashConversion {
    fn check_single<'a>(&self, call: Node<'a>, argument: Node<'a>, cx: &mut Cx<'a>) {
        let to_h = "Prefer `ary.to_h` to `Hash[ary]`.";
        match argument.kind() {
            Kind::Hash => {
                let message = "Prefer literal hash to `Hash[key: value, ...]`.";
                cx.offense_with_fix(call, message, |fixer, cx| {
                    let source = argument.source();
                    let literal = match argument.has_braces() {
                        true => source.to_owned(),
                        false => format!("{{{source}}}"),
                    };
                    replace_with_literal(fixer, call, literal, cx);
                });
            }
            Kind::Splat | Kind::ForwardedRestarg => {
                if !self.allows_splat {
                    cx.offense(call, "Prefer `array_of_pairs.to_h` to `Hash[*array]`.");
                }
            }
            Kind::Send if argument.is_method("zip") && !argument.has_arguments() => {
                cx.offense_with_fix(call, to_h, |fixer, _| {
                    let end = argument.loc(Part::End);
                    match end.filter(|_| argument.is_parenthesized()) {
                        Some(end) => fixer.insert_before(end, "[]"),
                        None => fixer.insert_after(argument, "([])"),
                    }
                });
            }
            _ => cx.offense_with_fix(call, to_h, |fixer, _| {
                let source = argument.source();
                let array = match needs_parentheses(argument) {
                    true => format!("({source}).to_h"),
                    false => format!("{source}.to_h"),
                };
                fixer.replace(call, array);
            }),
        }
    }
}

/// `multi_argument`, which is for none as well
fn check_several<'a>(call: Node<'a>, arguments: &[Node<'a>], cx: &mut Cx<'a>) {
    if arguments.iter().any(|it| it.kind() == Kind::Splat) {
        return;
    }
    let message = "Prefer literal hash to `Hash[arg1, arg2, ...]`.";
    let (pairs, rest) = arguments.as_chunks::<2>();
    if !rest.is_empty() {
        cx.offense(call, message);
        return;
    }
    cx.offense_with_fix(call, message, |fixer, cx| {
        let pairs = pairs
            .iter()
            .map(|[key, value]| format!("{} => {}", key.source(), value.source()));
        let pairs: Vec<String> = pairs.collect();
        replace_with_literal(fixer, call, format!("{{{}}}", pairs.join(", ")), cx);
    });
}

fn replace_with_literal(fixer: &mut Fixer, call: Node<'_>, literal: String, cx: &Cx<'_>) {
    fixer.replace(call, literal);
    // `add_parentheses_to_parent_call`: its `{` would start a block.
    let start = call.span().start;
    let mut around = call.ancestors();
    let Some(parent) = around.find(|it| it.span().start != start) else {
        return;
    };
    let takes_arguments = parent.is_any(&[Kind::Send, Kind::Csend, Kind::Super, Kind::Yield]);
    let is_operator =
        parent.is_setter_method() || parent.is_operator_method() && parent.loc(Part::Dot).is_none();
    if takes_arguments && !parent.is_parenthesized() && !is_operator {
        add_parentheses(fixer, parent, cx);
    }
}

fn needs_parentheses(node: Node<'_>) -> bool {
    let is_command = node.kind().is_call()
        && !node.is_method("[]")
        && node.has_arguments()
        && !node.is_parenthesized();
    is_command || node.is_any(&[Kind::And, Kind::Or])
}
