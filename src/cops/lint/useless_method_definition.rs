//! Adapted from RuboCop's `lint/useless_method_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessMethodDefinition", |_config| {
        Ok(UselessMethodDefinition)
    })
}

struct UselessMethodDefinition;

impl Cop for UselessMethodDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let delegates = match node.body() {
            Some(body) if body.kind() == Kind::Zsuper => true,
            Some(body) if body.kind() == Kind::Super => {
                let given = body.arguments().map(Node::source);
                given.eq(node.arguments().map(Node::source))
            }
            _ => false,
        };
        let changes_arguments = |it: Node<'_>| {
            it.is_any(&[Kind::Restarg, Kind::Optarg, Kind::Kwoptarg, Kind::Kwrestarg])
        };
        if !delegates || node.arguments().any(changes_arguments) {
            return;
        }
        let call = node.parent().filter(|it| it.kind() == Kind::Send);
        if call.is_some_and(|it| !it.is_non_bare_access_modifier()) {
            return;
        }
        let message = "Useless method definition detected.";
        cx.offense_with_fix(node, message, |fixer, _| fixer.remove(call.unwrap_or(node)));
    }
}
