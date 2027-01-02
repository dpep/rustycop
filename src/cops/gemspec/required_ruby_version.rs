//! Adapted from RuboCop's `gemspec/required_ruby_version.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/RequiredRubyVersion", |config| {
        let (major, minor) = config.target_ruby();
        let target = format!("{major}.{minor}");
        Ok(RequiredRubyVersion { target })
    })
}

struct RequiredRubyVersion {
    target: String,
}

impl Cop for RequiredRubyVersion {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["required_ruby_version="])
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let is_specified = |it: Node<'_>| {
            it.kind() == Kind::Send
                && it.is_method("required_ruby_version=")
                && it.arguments().count() == 1
        };
        if !cx
            .root()
            .is_some_and(|root| root.each_node().any(is_specified))
        {
            cx.global_offense("`required_ruby_version` should be specified.");
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(version) = node.first_argument() else {
            cx.hand_over("RuboCop fails on this among several targets");
            return;
        };
        if is_dynamic(version) {
            return;
        }
        let required = required_version(version).unwrap_or_default();
        if required != self.target {
            let message = format!(
                "`required_ruby_version` and `TargetRubyVersion` ({}, which may be specified in \
                 .rubocop.yml) should be equal.",
                self.target
            );
            cx.offense(version, message);
        }
    }
}

fn is_dynamic(version: Node<'_>) -> bool {
    use Kind::*;
    let variables = [Lvar, Ivar, Cvar, Gvar];
    version.kind() == Send && version.receiver().is_none()
        || version.is_any(&variables)
        || version
            .descendants()
            .any(|it| it.kind() == Send || it.is_any(&variables))
}

/// `extract_ruby_version`: the first two digits of the version, or of the lower limit among
/// several.
fn required_version(version: Node<'_>) -> Option<String> {
    let is_requirement = |it: Node<'_>| {
        it.kind() == Kind::Const
            && it.name() == Some("Requirement")
            && it
                .namespace()
                .is_some_and(|gem| gem.is_global_const("Gem") && gem.namespace().is_none())
    };
    let limits: Vec<Node<'_>> = match version.kind() {
        Kind::Str => return Some(first_digits(version.str_value()?)),
        Kind::Array => version.children().collect(),
        Kind::Send
            if version.is_method("new") && version.receiver().is_some_and(is_requirement) =>
        {
            version.arguments().collect()
        }
        _ => return None,
    };
    let has_wrong_size = version.kind() == Kind::Array && limits.len() != 2;
    if has_wrong_size || limits.iter().any(|it| it.kind() != Kind::Str) {
        return None;
    }
    let mut limits = limits.into_iter().filter_map(Node::str_value);
    limits.find(|it| it.contains(['>', '='])).map(first_digits)
}

fn first_digits(text: &str) -> String {
    let digits = text.chars().filter(char::is_ascii_digit).take(2);
    let digits: Vec<String> = digits.map(String::from).collect();
    digits.join(".")
}
