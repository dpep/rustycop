//! Adapted from RuboCop's `gemspec/development_dependencies.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/DevelopmentDependencies", |config| {
        let styles = ["Gemfile", "gems.rb", "gemspec"].map(|name| (name, name));
        Ok(DevelopmentDependencies {
            style: EnforcedStyle::new(config, &styles)?,
            allowed_gems: config.names("AllowedGems"),
        })
    })
}

struct DevelopmentDependencies {
    style: EnforcedStyle<&'static str>,
    allowed_gems: Vec<String>,
}

impl Cop for DevelopmentDependencies {
    fn interests(&self) -> Interests {
        let method = match self.style.chosen() {
            "gemspec" => "gem",
            _ => "add_development_dependency",
        };
        Interests::new().sends(&[method])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let style = self.style.chosen();
        let max = if style == "gemspec" { 1 } else { 3 };
        let Some(gem) = node.first_argument().filter(|it| it.kind() == Kind::Str) else {
            return;
        };
        let is_allowed = |name: &str| self.allowed_gems.iter().any(|it| it == name);
        if node.arguments().count() <= max && !gem.str_value().is_some_and(is_allowed) {
            let message = format!("Specify development dependencies in {style}.");
            cx.offense(node, message);
        }
    }
}
