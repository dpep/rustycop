//! Adapted from rubocop-performance's `performance/uri_default_parser.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/UriDefaultParser", |_| Ok(UriDefaultParser))
}

struct UriDefaultParser;

impl Cop for UriDefaultParser {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Parser"])
    }

    fn on_node<'a>(&self, class: Node<'a>, cx: &mut Cx<'a>) {
        let Some(uri) = class.namespace().filter(|it| it.is_global_const("URI")) else {
            return;
        };
        let is_new = |it: &Node<'_>| it.is_method("new") && !it.has_arguments();
        let Some(new) = sent_to(class).filter(is_new) else {
            return;
        };
        let colons = if uri.namespace().is_some() { "::" } else { "" };
        let message =
            format!("Use `{colons}URI::DEFAULT_PARSER` instead of `{colons}URI::Parser.new`.");
        cx.offense_with_fix(new, message, |fixer, _| {
            fixer.replace(new, format!("{colons}URI::DEFAULT_PARSER"));
        });
    }
}
