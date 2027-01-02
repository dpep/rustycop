//! Adapted from rubocop-performance's `performance/redundant_split_regexp_argument.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::regexp_metacharacter::is_literal;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Use string as argument instead of regexp.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantSplitRegexpArgument", |_| {
        Ok(RedundantSplitRegexpArgument)
    })
}

struct RedundantSplitRegexpArgument;

impl Cop for RedundantSplitRegexpArgument {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["split"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let regexp = only(node.arguments()).filter(|it| it.kind() == Kind::Regexp);
        let Some(regexp) = regexp.filter(|_| node.receiver().is_some()) else {
            return;
        };
        // With the slashes and the options.
        if !is_literal(regexp.source()) || regexp.has_regexp_option('i') {
            return;
        }
        let content: String = regexp.children().filter_map(Node::str_value).collect();
        if content != " " {
            cx.offense_with_fix(regexp, MESSAGE, |fixer, _| {
                fixer.replace(regexp, format!("\"{}\"", without_regexp_escapes(&content)));
            });
        }
    }
}

/// `replacement`: without the backslashes that mean nothing in a string.
fn without_regexp_escapes(content: &str) -> String {
    let mut text = String::new();
    let mut chars = content.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
        } else if let Some(escaped) = chars.next() {
            if "n\"'\\tbfr".contains(escaped) {
                text.push('\\');
            }
            text.push(escaped);
        }
    }
    text
}
