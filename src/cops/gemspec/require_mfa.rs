//! Adapted from RuboCop's `gemspec/require_mfa.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::gemspec_help::gem_specification;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Literal, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/RequireMFA", |_| Ok(RequireMFA))
}

struct RequireMFA;

impl Cop for RequireMFA {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    /// RuboCop looks for the specification in every block, so a block around it is reported too.
    /// Of two that start at the same place, the outer one comes first and is the one that counts.
    fn on_start(&self, cx: &mut Cx<'_>) {
        let Some(root) = cx.root() else {
            return;
        };
        for block in root.each_node().filter(|it| it.kind() == Kind::Block) {
            for parameter in block.each_node().filter_map(gem_specification) {
                check(block, parameter, cx);
            }
        }
    }
}

fn check<'a>(block: Node<'a>, parameter: &str, cx: &mut Cx<'a>) {
    let message = "`metadata['rubygems_mfa_required']` must be set to `'true'`.";
    let metadata = block.each_node().find_map(metadata);
    let setting = metadata.and_then(|it| match it.kind() {
        Kind::Str => Some(it),
        _ => it
            .each_node()
            .find(|it| it.key().is_some_and(is_mfa_key))?
            .pair_value(),
    });
    match setting {
        Some(value) if value.str_value() == Some("true") => {}
        Some(value) => cx.offense_with_fix(value, message, |fixer, _| {
            fixer.replace(value, "'true'");
        }),
        None => cx.offense_with_fix(block, message, |fixer, _| match metadata {
            Some(hash) => add_to(fixer, hash),
            None => add_line(fixer, block, parameter),
        }),
    }
}

fn is_mfa_key(key: Node<'_>) -> bool {
    matches!(key.kind(), Kind::Str | Kind::Sym)
        && key.value() == Some(Literal::Str("rubygems_mfa_required"))
}

/// The key in `spec.metadata[key] = value`
fn metadata_key(node: Node<'_>) -> Option<Node<'_>> {
    let hash = node.receiver().filter(|_| node.kind() == Kind::Send)?;
    let is_metadata =
        hash.kind() == Kind::Send && hash.is_method("metadata") && !hash.has_arguments();
    let is_assignment = node.is_method("[]=") && node.arguments().count() == 2;
    node.first_argument()
        .filter(|_| is_metadata && is_assignment)
}

fn is_metadata_assignment(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.is_method("metadata=") && node.arguments().count() == 1
}

/// What the metadata, or the setting itself, is assigned
fn metadata(node: Node<'_>) -> Option<Node<'_>> {
    let is_setting = || metadata_key(node).is_some_and(is_mfa_key);
    let assigns = is_metadata_assignment(node) || is_setting();
    node.last_argument().filter(|_| assigns)
}

fn add_to(fixer: &mut Fixer, metadata: Node<'_>) {
    let setting = "'rubygems_mfa_required' => 'true'";
    if metadata.kind() != Kind::Hash {
        return;
    }
    if let Some(last) = metadata.pairs().last() {
        fixer.insert_after(last, format!(",\n{setting}"));
    } else if let Some(end) = metadata.loc(Part::End) {
        fixer.insert_before(end, setting);
    }
}

fn add_line(fixer: &mut Fixer, block: Node<'_>, parameter: &str) {
    let assigns_key =
        |it: Node<'_>| metadata_key(it).is_some_and(|it| it.is_any(&[Kind::Str, Kind::Sym]));
    let mut nodes = block
        .each_node()
        .filter(|it| is_metadata_assignment(*it) || assigns_key(*it));
    let line = format!("{parameter}.metadata['rubygems_mfa_required'] = 'true'");
    if let Some(last) = nodes.by_ref().last() {
        fixer.insert_after(last, format!("\n{line}"));
    } else if let Some(end) = block.loc(Part::End) {
        fixer.insert_before(end, format!("{line}\n"));
    }
}
