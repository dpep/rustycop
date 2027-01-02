//! Adapted from RuboCop's `lint/hash_new_with_keyword_arguments_as_default.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/HashNewWithKeywordArgumentsAsDefault", |_| {
        Ok(HashNewWithKeywordArgumentsAsDefault)
    })
}

struct HashNewWithKeywordArgumentsAsDefault;

impl Cop for HashNewWithKeywordArgumentsAsDefault {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Hash"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = Some(node).filter(|it| it.is_global_const("Hash"));
        let Some(call) = call.and_then(sent_to).filter(|it| it.is_method("new")) else {
            return;
        };
        let mut arguments = call.arguments();
        let keywords = arguments.next().filter(|_| arguments.is_empty());
        let is_keywords = |it: &Node<'_>| it.kind() == Kind::Hash && !it.has_braces();
        let Some(keywords) = keywords.filter(is_keywords) else {
            return;
        };
        let mut pairs = keywords.pairs();
        let key = pairs.next().filter(|_| pairs.next().is_none());
        if let Some(key) = key.and_then(Node::key)
            && key.kind() == Kind::Sym
            && key.name() == Some("capacity")
        {
            return;
        }
        let message = "Use a hash literal instead of keyword arguments.";
        cx.offense_with_fix(keywords, message, |fixer, _| {
            if call.is_parenthesized() {
                fixer.wrap(keywords, "{", "}");
            } else if let Some(name) = call.selector() {
                fixer.replace(Span::new(name.end, keywords.span().start), "({");
                fixer.insert_after(keywords, "})");
            }
        });
    }
}
