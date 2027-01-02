//! Adapted from RuboCop's `lint/to_json.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ToJSON", |_config| Ok(ToJSON))
}

struct ToJSON;

impl Cop for ToJSON {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(args) = node.args().filter(|_| node.is_method("to_json")) else {
            return;
        };
        if args.first_child().is_some() {
            return;
        }
        let message =
            "`#to_json` requires an optional argument to be parsable via JSON.generate(obj).";
        cx.offense_with_fix(node, message, |fixer, _| {
            if let Some(parenthesis) = args.loc(Part::Begin) {
                fixer.insert_after(parenthesis, "*_args");
            } else if let Some(name) = node.loc(Part::Name) {
                fixer.insert_after(name, "(*_args)");
            }
        });
    }
}
