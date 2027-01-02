//! Adapted from RuboCop's `bundler/duplicated_gem.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::duplication::groups_of_same_code;
use crate::cops::support::gem_declaration::is_gem_declaration;
use crate::cops::support::range_help::columns_on_first_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Bundler/DuplicatedGem", |_config| Ok(DuplicatedGem))
}

struct DuplicatedGem;

impl Cop for DuplicatedGem {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        let gems = root.each_node().filter(|it| is_gem_declaration(*it));
        for names in groups_of_same_code(gems.filter_map(Node::first_argument)) {
            let gems: Vec<Node<'_>> = names.iter().filter_map(|name| name.parent()).collect();
            if is_conditional(&gems) {
                continue;
            }
            let line = gems[0].first_line();
            for gem in &gems[1..] {
                let Some(name) = names[0].str_value() else {
                    return;
                };
                let message = format!(
                    "Gem `{name}` requirements already given on line {line} of the Gemfile."
                );
                cx.offense(columns_on_first_line(cx, *gem), message);
            }
        }
    }
}

/// `conditional_declaration?`: each is the whole of a branch or directly in one.
fn is_conditional(gems: &[Node<'_>]) -> bool {
    let around = gems[0].ancestors().find(|it| it.kind() != Kind::Begin);
    let condition = match around {
        Some(around) if around.kind() == Kind::If => Some(around),
        Some(around) if around.kind() == Kind::When => around.parent(),
        _ => None,
    };
    let Some(condition) = condition else {
        return false;
    };
    let branches: Vec<Node<'_>> = condition.branches().into_iter().flatten().collect();
    gems.iter().all(|gem| {
        let mut places = branches.iter().flat_map(|it| it.children().chain([*it]));
        places.any(|it| it.same_code(*gem))
    })
}
