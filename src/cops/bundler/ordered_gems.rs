//! Adapted from RuboCop's `bundler/ordered_gems.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::gem_declaration::is_gem_declaration;
use crate::cops::support::ordered_gem_node::GemOrder;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Bundler/OrderedGems", |config| {
        let order = GemOrder::new(config);
        Ok(OrderedGems { order })
    })
}

struct OrderedGems {
    order: GemOrder,
}

impl Cop for OrderedGems {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        let rule = "Gems should be sorted in an alphabetical order within their section of \
            the Gemfile.";
        let gems: Vec<Node<'_>> = root
            .each_node()
            .filter(|it| is_gem_declaration(*it))
            .collect();
        for pair in gems.windows(2) {
            self.order.check([pair[0], pair[1]], rule, "Gem", cx);
        }
    }
}
