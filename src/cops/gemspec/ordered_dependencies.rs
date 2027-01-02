//! Adapted from RuboCop's `gemspec/ordered_dependencies.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ordered_gem_node::GemOrder;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/OrderedDependencies", |config| {
        let order = GemOrder::new(config);
        Ok(OrderedDependencies { order })
    })
}

struct OrderedDependencies {
    order: GemOrder,
}

impl Cop for OrderedDependencies {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        let rule = "Dependencies should be sorted in an alphabetical order within their section \
            of the gemspec.";
        let all: Vec<Node<'_>> = root.each_node().filter(|it| is_dependency(*it)).collect();
        for pair in all.windows(2) {
            if pair[0].method_name() == pair[1].method_name() {
                self.order.check([pair[0], pair[1]], rule, "Dependency", cx);
            }
        }
    }
}

fn is_dependency(node: Node<'_>) -> bool {
    let methods = [
        "add_dependency",
        "add_runtime_dependency",
        "add_development_dependency",
    ];
    node.kind() == Kind::Send
        && node
            .method_name()
            .is_some_and(|name| methods.contains(&name))
        && node.receiver().is_some_and(|it| it.kind() == Kind::Lvar)
        && node
            .first_argument()
            .is_some_and(|it| it.kind() == Kind::Str)
}
