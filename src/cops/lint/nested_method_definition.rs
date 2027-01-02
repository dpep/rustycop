//! Adapted from RuboCop's `lint/nested_method_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NestedMethodDefinition", |config| {
        Ok(NestedMethodDefinition {
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct NestedMethodDefinition {
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for NestedMethodDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::{Const, Cvar, Gvar, Ivar, Lvar};
        let object = node.first_child().filter(|_| node.kind() == Kind::Defs);
        let is_other =
            |it: Node<'_>| it.is_any(&[Lvar, Ivar, Cvar, Gvar, Const]) || it.kind().is_call();
        if !object.is_some_and(is_other)
            && node.ancestors().any(|it| it.kind().is_any_def())
            && !node.ancestors().any(|it| self.is_scope(it))
        {
            let message = "Method definitions must not be nested. Use `lambda` instead.";
            cx.offense(node, message);
        }
    }
}

impl NestedMethodDefinition {
    /// `scoping_method_call?`
    fn is_scope(&self, node: Node<'_>) -> bool {
        let scoping = [
            "instance_eval",
            "class_eval",
            "module_eval",
            "instance_exec",
            "class_exec",
            "module_exec",
        ];
        if !node.kind().is_any_block() {
            return node.kind() == Kind::Sclass;
        }
        let call = node.send_node();
        let name = call.and_then(Node::method_name).unwrap_or_default();
        call.is_some_and(|it| it.kind() == Kind::Send) && scoping.contains(&name)
            || node.is_class_constructor()
            || self.methods.allow(name)
            || self.patterns.allow(name)
    }
}
