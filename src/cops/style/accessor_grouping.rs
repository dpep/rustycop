//! Adapted from RuboCop's `style/accessor_grouping.rb` and `mixin/visibility_help.rb` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::ast_with_comments::comments_of;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::source_lines::{code_line, looks_like_comment};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Slot};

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
        let accessors = match node.body() {
            Some(body) if body.kind() == Kind::Send => accessors([body], cx),
            Some(body) if body.kind() != Kind::Def => accessors(body.children(), cx),
            _ => return,
        };
        for accessor in &accessors {
            if self.groups {
                group(accessor, &accessors, cx);
            } else {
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
    let index = node.sibling_index().and_then(|index| index.checked_sub(1));
    let before = index.and_then(|index| node.parent()?.slots().nth(index));
    let Some(Slot::Node(mut before)) = before else {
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

fn group<'a>(accessor: &Accessor<'a>, all: &[Accessor<'a>], cx: &mut Cx<'a>) {
    let Accessor {
        node,
        name,
        visibility,
    } = accessor;
    let same = all
        .iter()
        .filter(|other| other.name == *name && other.visibility == *visibility);
    let same: Vec<Node<'a>> = same.map(|other| other.node).collect();
    if same.len() < 2 {
        return;
    }
    // They go below the constants that they may use.
    let is_above_constants = |it: Node<'a>| {
        let has_more_below = same
            .last()
            .is_some_and(|last| it.span().start < last.span().start);
        has_more_below && it.right_siblings().any(|next| next.kind() == Kind::Casgn)
    };
    let message = format!("Group together all `{name}` attributes.");
    cx.offense_with_fix(*node, message, |fixer, cx| {
        if !is_above_constants(*node) && (node.is(same[0]) || is_above_constants(same[0])) {
            let mut names: Vec<&str> = Vec::new();
            for argument in same.iter().flat_map(|it| it.arguments()).map(Node::source) {
                if !names.contains(&argument) {
                    names.push(argument);
                }
            }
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
