//! Adapted from RuboCop's `lint/non_local_exit_from_iterator.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::argument_list;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NonLocalExitFromIterator", |_config| {
        Ok(NonLocalExitFromIterator)
    })
}

struct NonLocalExitFromIterator;

impl Cop for NonLocalExitFromIterator {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Return])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.first_child().is_some() {
            return;
        }
        for around in node.ancestors() {
            if around.kind().is_any_def() {
                return;
            }
            let Some(call) = around.send_node().filter(|_| around.kind().is_any_block()) else {
                continue;
            };
            let defines = matches!(
                call.method_name(),
                Some("define_method" | "define_singleton_method")
            );
            if around.is_lambda()
                || defines && call.kind() == Kind::Send && call.arguments().count() == 1
            {
                return;
            }
            let has_parameters = around.kind() != Kind::Block
                || around
                    .args()
                    .is_some_and(|args| argument_list(args).next().is_some());
            if has_parameters && call.kind().is_call() && call.receiver().is_some() {
                if let Some(keyword) = node.loc(Part::Keyword) {
                    let message = "Non-local exit from iterator, without return value. \
                        `next`, `break`, `Array#find`, `Array#any?`, etc. is preferred.";
                    cx.offense(keyword, message);
                }
                return;
            }
        }
    }
}
