//! Adapted from RuboCop's `lint/literal_as_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::parentheses::inside_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/LiteralAsCondition", |_config| Ok(LiteralAsCondition))
}

struct LiteralAsCondition;

impl Cop for LiteralAsCondition {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[
                Kind::And,
                Kind::Or,
                Kind::If,
                Kind::While,
                Kind::WhilePost,
                Kind::Until,
                Kind::UntilPost,
                Kind::Case,
                Kind::CaseMatch,
            ])
            .sends(&["!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        match node.kind() {
            And | Or => check_operator(node, cx),
            If => check_if(node, cx),
            While | WhilePost | Until | UntilPost => check_loop(node, cx),
            Case if node.condition().is_none() => {
                for when in node.when_branches() {
                    let mut conditions = when.conditions();
                    if conditions.all(Node::is_literal)
                        && let Some((first, last)) =
                            when.conditions().next().zip(when.conditions().last())
                    {
                        report(first.span().to(last.span()), cx);
                    }
                }
            }
            Case if !node.condition().is_some_and(Node::is_literal) => {}
            Case => check_case(node, cx),
            CaseMatch => {
                if !node.descendants().any(|it| it.kind() == MatchVar) {
                    check_case(node, cx);
                }
            }
            _ => match node.receiver() {
                Some(receiver) if receiver.is_literal() => report(receiver, cx),
                Some(receiver) => check_inside(receiver, cx),
                None => {}
            },
        }
    }
}

fn message(at: Span, cx: &Cx<'_>) -> String {
    format!("Literal `{}` appeared as a condition.", cx.text(at))
}

fn report(at: impl Into<Span>, cx: &mut Cx<'_>) {
    let at = at.into();
    cx.offense(at, message(at, cx));
}

/// Reports a literal and replaces a node, unless the latter is in one that is replaced.
fn report_with_fix<'a>(
    literal: Node<'a>,
    replaced: Node<'a>,
    cx: &mut Cx<'a>,
    better: impl FnOnce(&Cx<'a>) -> Option<String>,
) {
    let message = message(literal.span(), cx);
    cx.offense_with_fix(literal, message, |fixer, cx| {
        let Some(better) = better(cx) else {
            return;
        };
        if !replaced.ancestors().any(|it| is_ignored_node(cx, it)) {
            fixer.replace(replaced, better);
            ignore_node(cx, replaced);
        }
    });
}

fn check_operator<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(left), Some(right)) = (node.lhs(), node.rhs()) else {
        return;
    };
    let decides = match node.kind() {
        Kind::And => left.kind().is_truthy_literal(),
        _ => left.kind().is_falsey_literal(),
    };
    if decides {
        report_with_fix(left, node, cx, |_| {
            (!is_void(right)).then(|| right.source().to_owned())
        });
    }
}

/// `void_value_expression?`
fn is_void(mut node: Node<'_>) -> bool {
    while node.kind() == Kind::Begin {
        let Some(last) = node.children().last() else {
            return false;
        };
        node = last;
    }
    node.is_any(&[Kind::Return, Kind::Break, Kind::Next])
}

fn check_if<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let Some(condition) = node.condition().filter(|it| it.is_literal()) else {
        return;
    };
    let is_met = condition.kind().is_truthy_literal() != node.is_unless();
    let (then, other) = (node.if_branch(), node.else_branch());
    let survivor = if is_met { then } else { other };
    let other_keyword = node.loc(Part::Else);
    if survivor.is_none() && (node.is_elsif() || other_keyword.is_some()) {
        return;
    }
    let better = match survivor {
        Some(branch) if node.is_elsif() => {
            let at = match is_met {
                true => with_comments(branch, condition, cx),
                false => branch.span(),
            };
            format!("else\n  {}", cx.text(at))
        }
        Some(branch) if !is_met && branch.is_elsif() => {
            format!("{}\nend", branch.source().replacen("elsif", "if", 1))
        }
        Some(branch) => branch.source().to_owned(),
        None => removed(node),
    };
    report_with_fix(condition, node, cx, |_| Some(better));
}

/// `range_with_comments`, for the branch after a literal condition.
fn with_comments(branch: Node<'_>, condition: Node<'_>, cx: &Cx<'_>) -> Span {
    let mut at = branch.span();
    if branch.kind() == Kind::Begin {
        return at;
    }
    let before = cx.comments_in(Span::new(condition.span().end, at.start));
    let first = before
        .iter()
        .find(|comment| comment.line > condition.last_line());
    at.start = first.map_or(at.start, |comment| comment.span.start);
    // The comment after the last part belongs to the innermost node that ends there.
    let line = branch.last_line();
    let is_innermost = !branch
        .descendants()
        .any(|it| it.has_span() && it.last_line() == line);
    let after = cx.comment_on_line(line);
    match after.filter(|after| is_innermost && after.span.start >= at.end) {
        Some(after) => at.to(after.span),
        None => at,
    }
}

/// What stands for a node that does nothing.
fn removed(node: Node<'_>) -> String {
    let is_removable = !node.is_value_used()
        && node.parent().is_none_or(|parent| match parent.kind() {
            Kind::Begin | Kind::Kwbegin | Kind::When => true,
            Kind::If | Kind::While | Kind::Until => parent.loc(Part::End).is_some(),
            _ => false,
        });
    if is_removable { "" } else { "nil" }.to_owned()
}

fn check_loop<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let Some(condition) = node.condition().filter(|it| it.is_literal()) else {
        return;
    };
    let is_while = node.is_any(&[Kind::While, Kind::WhilePost]);
    let forever = if is_while { "true" } else { "false" };
    if condition.source() == forever {
        return;
    }
    let is_endless = condition.kind().is_truthy_literal() == is_while;
    let is_post = node.is_any(&[Kind::WhilePost, Kind::UntilPost]);
    match (is_endless, is_post) {
        (true, false) => {
            report_with_fix(condition, condition, cx, |_| Some(forever.to_owned()));
        }
        (false, false) => report_with_fix(condition, node, cx, |_| Some(removed(node))),
        (true, true) => report_with_fix(condition, node, cx, |_| {
            Some(node.source().replacen(condition.source(), forever, 1))
        }),
        (false, true) => report_with_fix(condition, node, cx, |_| {
            let body = node.body().filter(|body| !has_loop_control(*body, node))?;
            let statements: Vec<&str> = body.children().map(Node::source).collect();
            Some(statements.join("\n"))
        }),
    }
}

/// `orphans_loop_control_keyword?`
fn has_loop_control(body: Node<'_>, around: Node<'_>) -> bool {
    use Kind::*;
    let is_loop = |it: Node<'_>| {
        it.kind().is_any_block() || it.is_any(&[While, Until, WhilePost, UntilPost, For])
    };
    let mut keywords = body
        .each_node()
        .filter(|it| it.is_any(&[Next, Break, Redo]));
    keywords.any(|keyword| {
        let mut inside = keyword.ancestors().take_while(|it| !it.is(around));
        !inside.any(is_loop)
    })
}

fn check_case<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let Some(condition) = node.condition() else {
        return;
    };
    let is_open = condition.kind() == Kind::Dstr
        || condition.kind() == Kind::Array && !is_primitive(condition);
    if !is_open {
        check_operand(condition, cx);
    }
}

/// `basic_literal?`, for an array too.
fn is_primitive(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Array => node.children().all(is_primitive),
        kind => kind.is_basic_literal(),
    }
}

/// `check_node`
fn check_inside<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    match node.kind() {
        Kind::Send if node.is_prefix_bang() => {
            if let Some(receiver) = node.receiver() {
                check_operand(receiver, cx);
            }
        }
        Kind::And | Kind::Or => {
            for operand in node.children() {
                check_operand(operand, cx);
            }
        }
        Kind::Begin => {
            if let Some(inside) = inside_parentheses(node) {
                check_operand(inside, cx);
            }
        }
        _ => {}
    }
}

/// `handle_node`
fn check_operand<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    if !node.is_literal() {
        check_inside(node, cx);
    } else if !node
        .parent()
        .is_some_and(|parent| parent.kind() == Kind::And)
    {
        report(node, cx);
    }
}
