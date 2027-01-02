//! Adapted from RuboCop's `lint/triple_quotes.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/TripleQuotes", |_| Ok(TripleQuotes))
}

struct TripleQuotes;

impl Cop for TripleQuotes {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let source = node.source();
        let quotes = source.len() - source.trim_start_matches(['\'', '"']).len();
        if quotes < 3 {
            return;
        }
        let empty = node.children().filter(|it| it.str_value() == Some(""));
        let mut empty: Vec<_> = empty.collect();
        if empty.is_empty() {
            return;
        }
        if empty.len() == node.children().count() {
            empty.remove(0);
        }
        let message =
            "Delimiting a string with multiple quotes has no effect, use a single quote instead.";
        cx.offense_with_fix(node, message, |fixer, _| {
            for string in empty {
                fixer.remove(string);
            }
        });
    }
}
