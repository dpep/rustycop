//! Adapted from RuboCop's `style/accessor_grouping.rb` and `mixin/visibility_help.rb` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::ast_with_comments::comments_of;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::source_lines::{code_line, looks_like_comment};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};
use std::collections::{HashMap, HashSet};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/AccessorGrouping", |config| {
        let styles = [("grouped", true), ("separated", false)];
        Ok(AccessorGrouping {
            groups: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct AccessorGrouping {
    groups: bool,
}

/// An `attr_reader` or the like that may be grouped with others.
struct Accessor<'a> {
    node: Node<'a>,
    name: &'a str,
    visibility: &'a str,
}

impl Cop for AccessorGrouping {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Sclass, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body() else {
            return;
        };
        let accessors = match body.kind() {
            Kind::Def => return,
            // `class << attr_reader(:a)` counts as one that is before the body.
            Kind::Send => accessors(node.children(), cx),
            _ => accessors(body.children(), cx),
        };
        if self.groups {
            group(&accessors, body, cx);
        } else {
            for accessor in accessors.iter().filter(|it| is_in(it, body)) {
                separate(accessor, cx);
            }
        }
    }
}

fn accessors<'a>(nodes: impl IntoIterator<Item = Node<'a>>, cx: &Cx<'a>) -> Vec<Accessor<'a>> {
    let mut visibility = "public";
    let mut accessors = Vec::new();
    for node in nodes.into_iter().filter(|node| node.kind() == Kind::Send) {
        let Some(name) = node.method_name().filter(|_| node.receiver().is_none()) else {
            continue;
        };
        if matches!(name, "private" | "protected" | "public") && !node.has_arguments() {
            visibility = name;
        } else if is_accessor(node) && is_groupable(node, cx) && !has_comment_above(node, cx) {
            accessors.push(Accessor {
                node,
                name,
                visibility,
            });
        }
    }
    accessors
}

/// `attribute_accessor?`
fn is_accessor(node: Node<'_>) -> bool {
    let accessors = ["attr_reader", "attr_writer", "attr_accessor", "attr"];
    node.receiver().is_none()
        && node
            .method_name()
            .is_some_and(|name| accessors.contains(&name))
        && node.has_arguments()
}

/// `previous_line_comment?`. Above the first line is the last one, as in a Ruby array.
fn has_comment_above(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let line = match node.first_line() {
        1 => cx.source().code_line_count(),
        line => line - 1,
    };
    code_line(cx, line).is_some_and(looks_like_comment)
}

/// `groupable_accessor?`: what is before it may be an annotation of it.
fn is_groupable(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(mut before) = node.node_before() else {
        return true;
    };
    // `sig { }`
    if before.kind() == Kind::Block
        && let Some(call) = before.children().find(|child| child.kind() == Kind::Send)
    {
        before = call;
    }
    if before.kind() != Kind::Send {
        return true;
    }
    let comment = cx.comment_on_line(before.first_line());
    if comment.is_some_and(|comment| cx.text(comment.span).starts_with("#:")) {
        return false;
    }
    is_accessor(before)
        || before.is_access_modifier()
        || node.first_line().saturating_sub(before.last_line()) > 1
}

fn is_in(accessor: &Accessor<'_>, body: Node<'_>) -> bool {
    accessor.node.span().start >= body.span().start
}

fn group<'a>(accessors: &[Accessor<'a>], body: Node<'a>, cx: &mut Cx<'a>) {
    let mut groups: HashMap<(&str, &str), Vec<Node<'a>>> = HashMap::new();
    for it in accessors {
        let same = groups.entry((it.name, it.visibility)).or_default();
        same.push(it.node);
    }
    let all = accessors.first().and_then(|first| first.node.parent());
    let constants = all.into_iter().flat_map(Node::children);
    let constants = constants.filter(|node| node.kind() == Kind::Casgn);
    let last_constant = constants.last().map(Node::id);
    for accessor in accessors.iter().filter(|it| is_in(it, body)) {
        let same = &groups[&(accessor.name, accessor.visibility)];
        if same.len() > 1 {
            report(accessor, same, last_constant, cx);
        }
    }
}

fn report<'a>(
    accessor: &Accessor<'a>,
    same: &[Node<'a>],
    last_constant: Option<NodeId>,
    cx: &mut Cx<'a>,
) {
    let Accessor { node, name, .. } = accessor;
    // They go below the constants that they may use.
    let is_above_constants = |it: Node<'a>| {
        let has_more_below = same.last().is_some_and(|last| it.id() < last.id());
        has_more_below && last_constant.is_some_and(|constant| it.id() < constant)
    };
    let message = format!("Group together all `{name}` attributes.");
    cx.offense_with_fix(*node, message, |fixer, cx| {
        if !is_above_constants(*node) && (node.is(same[0]) || is_above_constants(same[0])) {
            let mut known = HashSet::new();
            let arguments = same.iter().flat_map(|it| it.arguments()).map(Node::source);
            let names: Vec<&str> = arguments.filter(|name| known.insert(*name)).collect();
            fixer.replace(*node, format!("{name} {}", names.join(", ")));
        } else {
            let left = Space {
                side: Side::Left,
                ..Space::default()
            };
            fixer.remove(with_surrounding_space(cx, *node, left));
        }
    });
}

fn separate<'a>(accessor: &Accessor<'a>, cx: &mut Cx<'a>) {
    let Accessor { node, name, .. } = accessor;
    if node.arguments().count() < 2 {
        return;
    }
    let message = format!("Use one attribute per `{name}`.");
    cx.offense_with_fix(*node, message, |fixer, cx| {
        let indent = " ".repeat(cx.column(node.span().start) as usize);
        let first = node.first_argument();
        let mut lines = Vec::new();
        let mut replaced = node.span();
        for argument in node.arguments() {
            let comments = comments_of(cx, argument);
            // The comment after them belongs to one of them.
            if let Some(last) = comments
                .last()
                .filter(|last| last.span.start >= node.span().end)
                && replaced == node.span()
            {
                replaced = replaced.join(last.span);
            }
            let is_first = first.is_some_and(|first| first.same_code(argument));
            let indent = if is_first { "" } else { &indent };
            let comments = comments.iter().map(|comment| cx.text(comment.span));
            lines.extend(comments.map(|comment| format!("{indent}{comment}")));
            lines.push(format!("{indent}{name} {}", argument.source()));
        }
        fixer.replace(replaced, lines.join("\n"));
    });
}
