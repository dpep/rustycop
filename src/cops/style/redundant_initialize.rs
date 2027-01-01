//! Adapted from RuboCop's `style/redundant_initialize.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::comments_help::{comments_contain_disables, contains_comments};
use crate::cops::support::range_help::{
    Side, Space, by_whole_lines, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::util::is_space;
use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, Kind, Node, Part, Slot, Span};

const NAME: &str = "Style/RedundantInitialize";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        Ok(RedundantInitialize {
            allows_comments: config.is_on("AllowComments"),
        })
    })
}

struct RedundantInitialize {
    allows_comments: bool,
}

impl Cop for RedundantInitialize {
    fn interests(&self) -> Interests {
        let interests = Interests::new().kinds(&[Kind::Def]);
        if self.allows_comments {
            interests.directives()
        } else {
            interests
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_method("initialize") {
            return;
        }
        let message = match node.body() {
            None if !node.has_arguments() => "Remove unnecessary empty `initialize` method.",
            Some(body) if only_forwards(node, body) => "Remove unnecessary `initialize` method.",
            _ => return,
        };
        let has_comments = self.allows_comments
            && contains_comments(node, cx)
            && !comments_contain_disables(node, NAME, cx);
        if has_comments {
            return;
        }
        let statement = with_private(node);
        if let Some(removed) = removable(statement, cx).filter(|_| is_statement(statement)) {
            cx.offense_with_fix(node, message, |fixer, _| fixer.remove(removed));
        }
    }
}

/// Whether the body is `super` with the same arguments, and there are no others.
fn only_forwards(node: Node<'_>, body: Node<'_>) -> bool {
    let mut parameters = node.arguments();
    if !parameters
        .clone()
        .all(|parameter| parameter.kind() == Kind::Arg)
    {
        return false;
    }
    let name = |argument: Node<'_>| match argument.slots().next() {
        Some(Slot::Name(name)) => Some(name.to_owned()),
        _ => None,
    };
    match body.kind() {
        Kind::Zsuper => true,
        Kind::Super => {
            let mut arguments = body.arguments();
            arguments.by_ref().all(|argument| {
                let parameter = parameters.next().and_then(Node::name);
                parameter.is_some() && name(argument).as_deref() == parameter
            }) && parameters.next().is_none()
        }
        _ => false,
    }
}

/// `private def a; end`
fn with_private(node: Node<'_>) -> Node<'_> {
    let is_private = |parent: &Node<'_>| {
        parent.kind() == Kind::Send
            && parent.is_command("private")
            && parent.arguments().count() == 1
    };
    node.parent().filter(is_private).unwrap_or(node)
}

/// What goes with the statement, if that leaves the rest as it is.
fn removable(statement: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let comment = cx.comment_on_line(statement.last_line());
    if !has_own_lines(statement, comment, cx) {
        return on_shared_line(statement, cx);
    }
    Some(if comment.is_some() {
        let right = Space {
            side: Side::Right,
            ..Space::default()
        };
        with_surrounding_space(cx, statement, right)
    } else {
        by_whole_lines_with_newline(cx, statement)
    })
}

fn has_own_lines(node: Node<'_>, comment: Option<&Comment>, cx: &Cx<'_>) -> bool {
    let lines = by_whole_lines(cx, node);
    let is_blank = |c: char| is_space(c) || c == '\0';
    let code = match comment {
        Some(comment) => {
            let before = Span::new(lines.start, comment.span.start.max(lines.start));
            cx.text(before).trim_matches(is_blank)
        }
        None => {
            let code = cx.text(lines).trim_matches(is_blank);
            code.strip_suffix(';')
                .unwrap_or(code)
                .trim_end_matches(is_blank)
        }
    };
    code == node.source()
}

/// `shared_line_range`: with the separator between the node and its neighbour.
fn on_shared_line(node: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let is_open = |heredoc: Node<'_>| {
        let end = heredoc.loc(Part::HeredocEnd);
        end.is_some_and(|end| end.end > node.span().end)
    };
    let parent = node.parent()?;
    if !parent.is_any(&[Kind::Begin, Kind::Kwbegin]) || node.heredocs().any(is_open) {
        return None;
    }
    let at = node.span();
    let following = node.right_sibling();
    let preceding = node.left_sibling();
    let range = if let Some(next) = following.filter(|n| n.first_line() == node.last_line()) {
        Span::new(at.start, next.span().start)
    } else {
        let before = preceding.filter(|n| n.last_line() == node.first_line())?;
        Span::new(before.span().end, at.end)
    };
    let is_cut = |heredoc: Node<'_>| {
        let body = heredoc.loc(Part::HeredocBody);
        !at.contains(heredoc.span()) && body.is_some_and(|body| range.overlaps(body))
    };
    let is_cut = cx.root()?.heredocs().any(is_cut);
    (!is_cut).then_some(range)
}

/// Whether nothing uses the value.
fn is_statement(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let is_node = |other: Option<Node<'_>>| other.is_some_and(|other| other.is(node));
    let (discards, passes_on) = match parent.kind() {
        Begin | Kwbegin => (node.right_sibling().is_some(), true),
        Ensure => (is_node(parent.ensure_branch()), true),
        Class | Module | Sclass | Block | Numblock | Itblock | Def | Defs | While | Until | For => {
            (is_node(parent.body()), false)
        }
        Rescue => (false, true),
        If | Case | CaseMatch => (false, !is_node(parent.condition())),
        When | InPattern | Resbody => (false, is_node(parent.body())),
        _ => (false, false),
    };
    discards || passes_on && is_statement(parent)
}
