//! Adapted from RuboCop's `gemspec/attribute_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::gemspec_help::{assigned_attribute, assigned_key, gem_specification};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/AttributeAssignment", |_| Ok(AttributeAssignment))
}

struct AttributeAssignment;

impl Cop for AttributeAssignment {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        let parameter = root.each_node().find_map(gem_specification);
        let attributes = root
            .each_node()
            .filter_map(|it| assigned_attribute(it, parameter));
        let whole: Vec<&str> = attributes.map(|it| &it[..it.len() - 1]).collect();
        let is_mixed = |it: &Node<'_>| {
            assigned_key(*it, parameter).is_some_and(|(name, _)| whole.contains(&name))
        };
        for assignment in root.each_node().filter(is_mixed) {
            let message = "Use consistent style for Gemspec attributes assignment.";
            cx.offense(assignment, message);
        }
    }
}
