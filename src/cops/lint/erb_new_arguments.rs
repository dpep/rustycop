//! Adapted from RuboCop's `lint/erb_new_arguments.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ErbNewArguments", |_config| Ok(ErbNewArguments)).min_ruby(2, 6)
}

struct ErbNewArguments;

impl Cop for ErbNewArguments {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_erb = |it: Node<'_>| it.is_global_const("ERB");
        if !node.receiver().is_some_and(is_erb) {
            return;
        }
        let arguments: Vec<Node<'a>> = node.arguments().collect();
        let (Some(first), Some(last)) = (arguments.first(), arguments.last()) else {
            return;
        };
        let positional = |at: usize| {
            arguments
                .get(at)
                .filter(|argument| argument.kind() != Kind::Hash)
        };
        let (trim_mode, eoutvar) = (positional(2), positional(3));
        let mut options = [None, None];
        for pair in last.pairs() {
            if let (Some(key), Some(value)) = (pair.key(), pair.pair_value()) {
                match key.source() {
                    "trim_mode" => options[0] = Some(value.source()),
                    "eoutvar" => options[1] = Some(value.source()),
                    _ => {}
                }
            }
        }
        options[0] = trim_mode.map(|it| it.source()).or(options[0]);
        options[1] = eoutvar.map(|it| it.source()).or(options[1]);
        let mut better = first.source().to_owned();
        for (name, value) in ["trim_mode", "eoutvar"].iter().zip(options) {
            if let Some(value) = value {
                better.push_str(&format!(", {name}: {value}"));
            }
        }
        for (argument, name) in [
            (positional(1), ""),
            (trim_mode, "trim_mode"),
            (eoutvar, "eoutvar"),
        ] {
            let Some(argument) = argument else {
                continue;
            };
            let message = match name {
                "" => "Passing safe_level with the 2nd argument of `ERB.new` is deprecated. \
                    Do not use it, and specify other arguments as keyword arguments."
                    .to_owned(),
                _ => format!(
                    "Passing {name} with the {} argument of `ERB.new` is deprecated. \
                     Use keyword argument like `ERB.new(str, {name}: {})` instead.",
                    if name == "trim_mode" { "3rd" } else { "4th" },
                    argument.source()
                ),
            };
            cx.offense_with_fix(*argument, message, |fixer, _| {
                fixer.replace(first.span().to(last.span()), better.as_str());
            });
        }
    }
}
