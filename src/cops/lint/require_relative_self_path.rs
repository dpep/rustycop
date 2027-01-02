//! Adapted from RuboCop's `lint/require_relative_self_path.rb` (MIT, Copyright (c) Bozhidar Batsov).

use std::borrow::Cow;
use std::path::Path;

use crate::cops::support::range_help::{by_whole_lines_with_newline, for_statement_removal};
use crate::cops::support::util::{begins_its_line, interpolated_text};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RequireRelativeSelfPath", |_| {
        Ok(RequireRelativeSelfPath)
    })
}

struct RequireRelativeSelfPath;

impl Cop for RequireRelativeSelfPath {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["require_relative"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let feature = node.first_argument().and_then(|it| match it.kind() {
            Kind::Str => it.str_value().map(Cow::Borrowed),
            _ => interpolated_text(it).map(Cow::Owned),
        });
        let path = Path::new(cx.path());
        let name = path
            .file_stem()
            .filter(|_| path.extension() == Some("rb".as_ref()));
        let (Some(feature), Some(name)) = (feature, name.and_then(|it| it.to_str())) else {
            return;
        };
        if feature != name && feature.strip_suffix(".rb") != Some(name) {
            return;
        }
        let message = "Remove the `require_relative` that requires itself.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            if let Some(at) = removable(node, cx) {
                fixer.remove(at);
            }
        });
    }
}

/// `removal_range`
fn removable(node: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let at = for_statement_removal(cx, node);
    let Some(parent) = node.parent() else {
        return Some(at);
    };
    let is_in_sequence = parent.is_any(&[Kind::Begin, Kind::Kwbegin]) && !node.is_value_used();
    let is_alone = at == by_whole_lines_with_newline(cx, node);
    (is_in_sequence || is_alone && is_statement(node, parent, cx)).then_some(at)
}

fn is_statement(node: Node<'_>, parent: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let is_node = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(node));
    match parent.kind() {
        Begin => parent.loc(Part::Begin).is_none(),
        Kwbegin | Rescue | Ensure => true,
        If => !parent.is_ternary() && !is_node(parent.condition()),
        Case | CaseMatch => is_node(parent.else_branch()),
        Block | Numblock | Itblock | Class | Module | Sclass | When | InPattern | While | Until
        | For => is_node(parent.body()),
        Def | Defs => is_node(parent.body()) && !parent.is_endless(),
        Resbody => is_node(parent.body()) && begins_its_line(cx, parent),
        _ => false,
    }
}
