//! Adapted from RuboCop's `gemspec/ruby_version_globals_usage.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::gemspec_help::gem_specification;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/RubyVersionGlobalsUsage", |_config| {
        Ok(RubyVersionGlobalsUsage)
    })
}

struct RubyVersionGlobalsUsage;

impl Cop for RubyVersionGlobalsUsage {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["RUBY_VERSION", "VERSION"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_version = node.is_global_const("RUBY_VERSION")
            || node.name() == Some("VERSION")
                && node
                    .namespace()
                    .is_some_and(|scope| scope.is_global_const("Ruby"));
        let is_gemspec =
            |root: Node<'_>| root.each_node().any(|it| gem_specification(it).is_some());
        if is_version && cx.root().is_some_and(is_gemspec) {
            cx.offense(
                node,
                format!("Do not use `{}` in gemspec file.", node.source()),
            );
        }
    }
}
