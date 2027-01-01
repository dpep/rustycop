//! Adapted from RuboCop's `lint/missing_super.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const CALLBACKS: [&str; 7] = [
    "inherited",
    "method_added",
    "method_removed",
    "method_undefined",
    "singleton_method_added",
    "singleton_method_removed",
    "singleton_method_undefined",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/MissingSuper", |config| {
        let mut stateless = config.names("AllowedParentClasses");
        stateless.extend(["BasicObject", "Object"].map(str::to_owned));
        Ok(MissingSuper { stateless })
    })
}

struct MissingSuper {
    stateless: Vec<String>,
}

impl Cop for MissingSuper {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let name = node.method_name().unwrap_or_default();
        let message = if node.kind() == Kind::Def && name == "initialize" {
            if !self.has_stateful_parent(node) {
                return;
            }
            "Call `super` to initialize state of the parent class."
        } else if CALLBACKS.contains(&name) {
            let class = |it: Node<'_>| it.is_any(&[Kind::Class, Kind::Sclass, Kind::Module]);
            if !node.ancestors().any(class) {
                return;
            }
            "Call `super` to invoke callback defined in the parent class."
        } else {
            return;
        };
        let mut inside = node.descendants();
        if !inside.any(|it| it.is_any(&[Kind::Super, Kind::Zsuper])) {
            cx.offense(node, message);
        }
    }
}

impl MissingSuper {
    /// `inside_class_with_stateful_parent?`
    fn has_stateful_parent(&self, method: Node<'_>) -> bool {
        let block = method.ancestors().find(|it| it.kind().is_any_block());
        let parent = match block {
            Some(block) => block.send_node().and_then(parent_of_new_class),
            None => {
                let class = method.ancestors().find(|it| it.kind() == Kind::Class);
                class.and_then(Node::parent_class)
            }
        };
        parent.is_some_and(|parent| {
            let name = parent.const_name();
            !name.is_some_and(|name| self.stateless.contains(&name))
        })
    }
}

/// `A` in `Class.new(A)`
fn parent_of_new_class(call: Node<'_>) -> Option<Node<'_>> {
    let is_class = call
        .receiver()
        .is_some_and(|on| on.is_global_const("Class"));
    let only = call
        .first_argument()
        .filter(|it| it.right_sibling().is_none());
    only.filter(|_| is_class && call.kind() == Kind::Send && call.is_method("new"))
}
