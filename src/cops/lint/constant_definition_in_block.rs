//! Adapted from RuboCop's `lint/constant_definition_in_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ConstantDefinitionInBlock", |config| {
        let allowed = AllowedMethods::new(config);
        Ok(ConstantDefinitionInBlock { allowed })
    })
}

struct ConstantDefinitionInBlock {
    allowed: AllowedMethods,
}

impl Cop for ConstantDefinitionInBlock {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Casgn, Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Casgn && node.namespace().is_some() {
            return;
        }
        let parent = node.parent();
        let block = match parent.map(Node::kind) {
            Some(Kind::Begin) => parent.and_then(Node::parent),
            _ => parent,
        };
        let Some(block) = block.filter(|block| block.kind().is_any_block()) else {
            return;
        };
        if !block
            .method_name()
            .is_some_and(|name| self.allowed.allow(name))
        {
            cx.offense(node, "Do not define constants this way within a block.");
        }
    }
}
