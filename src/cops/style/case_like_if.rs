//! Adapted from RuboCop's `style/case_like_if.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::min_branches_count::min_branches_count;
use crate::cops::support::regexp_tree::{self, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CaseLikeIf", |config| {
        Ok(CaseLikeIf {
            min_branches: min_branches_count(config)?,
        })
    })
}

struct CaseLikeIf {
    min_branches: usize,
}

/// A call lacks the receiver or argument that RuboCop takes for granted.
struct Fails;

type Found<'a> = Result<Option<Node<'a>>, Fails>;

impl Cop for CaseLikeIf {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_unless() || node.is_elsif() || !node.is_elsif_conditional() {
            return;
        }
        let conditions = conditions(node);
        if conditions.len() < self.min_branches {
            return;
        }
        let Ok(branches) = cases(&conditions, cx) else {
            cx.hand_over("RuboCop fails on a comparison without a receiver or argument");
            return;
        };
        let Some((target, whens)) = branches else {
            return;
        };
        cx.offense_with_fix(node, "Convert `if-elsif` to `case-when`.", |fixer, cx| {
            let indentation = " ".repeat(cx.column(node.span().start) as usize);
            fixer.insert_before(node, format!("case {}\n{indentation}", target.source()));
            for (condition, when) in conditions.iter().zip(whens) {
                let keyword = condition.parent().and_then(|it| it.loc(Part::Keyword));
                if let Some(keyword) = keyword {
                    let when: Vec<&str> = when.into_iter().map(Node::source).collect();
                    let at = Span::new(keyword.start, condition.span().end);
                    fixer.replace(at, format!("when {}", when.join(", ")));
                }
            }
        });
    }
}

/// `branch_conditions`
fn conditions(node: Node<'_>) -> Vec<Node<'_>> {
    let mut conditions = Vec::new();
    let mut next = Some(node);
    while let Some(branch) = next {
        conditions.extend(branch.condition());
        next = branch.else_branch().filter(|it| it.is_elsif());
    }
    conditions
}

/// What all conditions compare, and for each what it is compared with.
#[allow(clippy::type_complexity)]
fn cases<'a>(
    conditions: &[Node<'a>],
    cx: &mut Cx<'a>,
) -> Result<Option<(Node<'a>, Vec<Vec<Node<'a>>>)>, Fails> {
    let Some(target) = target(conditions[0])? else {
        return Ok(None);
    };
    let mut cases = Vec::new();
    for condition in conditions {
        if sets_used_captures(*condition, cx)? {
            return Ok(None);
        }
        let mut case = Vec::new();
        if !collect(*condition, target, &mut case)? {
            return Ok(None);
        }
        cases.push(case);
    }
    Ok(Some((target, cases)))
}

/// `find_target`
fn target(node: Node<'_>) -> Found<'_> {
    match node.kind() {
        Kind::Begin => target(node.children().next().ok_or(Fails)?),
        Kind::Or => target(node.lhs().ok_or(Fails)?),
        Kind::MatchWithLvasgn => Ok(node.place(1)),
        Kind::Send => target_of_call(node),
        _ => Ok(None),
    }
}

fn target_of_call(node: Node<'_>) -> Found<'_> {
    let (receiver, argument) = (node.receiver(), node.first_argument());
    Ok(match node.method_name() {
        Some("is_a?") => receiver,
        Some("==" | "eql?" | "equal?") => match receiver.zip(argument) {
            Some((receiver, argument)) if is_value(argument) => Some(receiver),
            Some((receiver, argument)) if is_value(receiver) => Some(argument),
            _ => None,
        },
        Some("===") => argument,
        Some("include?" | "cover?") => match receiver {
            Some(receiver) if is_range(without_parentheses(receiver)?) => argument,
            _ => None,
        },
        Some("match" | "match?" | "=~") => match receiver {
            Some(receiver) if receiver.kind() == Kind::Regexp => argument,
            Some(_) if argument.ok_or(Fails)?.kind() == Kind::Regexp => receiver,
            _ => None,
        },
        _ => None,
    })
}

fn is_range(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Irange, Kind::Erange])
}

fn is_value(node: Node<'_>) -> bool {
    let is_upcase = |name: &str| name.chars().count() > 1 && name == name.to_uppercase();
    node.is_literal() || node.kind() == Kind::Const && node.name().is_some_and(is_upcase)
}

/// `deparenthesize`
fn without_parentheses(mut node: Node<'_>) -> Result<Node<'_>, Fails> {
    while node.kind() == Kind::Begin {
        node = node.children().last().ok_or(Fails)?;
    }
    Ok(node)
}

/// `collect_conditions`: whether the condition compares the target, and with what.
fn collect<'a>(node: Node<'a>, target: Node<'a>, found: &mut Vec<Node<'a>>) -> Result<bool, Fails> {
    let condition = match node.kind() {
        Kind::Begin => return collect(node.children().next().ok_or(Fails)?, target, found),
        Kind::Or => {
            let (left, right) = node.lhs().zip(node.rhs()).ok_or(Fails)?;
            return Ok(collect(left, target, found)? && collect(right, target, found)?);
        }
        Kind::MatchWithLvasgn => compared(node.place(0), node.place(1), target)?,
        Kind::Send => condition_of_call(node, target)?,
        _ => None,
    };
    found.extend(condition);
    Ok(condition.is_some())
}

/// `condition_from_send_node`
fn condition_of_call<'a>(node: Node<'a>, target: Node<'a>) -> Found<'a> {
    let (receiver, argument) = (node.receiver(), node.first_argument());
    let is_target = |it: Option<Node<'a>>| it.is_some_and(|it| it.same_code(target));
    Ok(match node.method_name() {
        Some("is_a?") => argument.filter(|_| is_target(receiver)),
        Some("==" | "eql?" | "equal?") => {
            let is_class = |it: &Node<'_>| {
                let has_lower = |name: &str| name.chars().any(char::is_lowercase);
                it.kind() == Kind::Const && it.name().is_some_and(has_lower)
            };
            compared(receiver, argument, target)?.filter(|it| !is_class(it))
        }
        Some("=~" | "match" | "match?") => compared(receiver, argument, target)?,
        Some("===") => receiver.filter(|_| is_target(argument)),
        Some("include?" | "cover?") => match receiver {
            Some(receiver) => {
                let range = without_parentheses(receiver)?;
                Some(range).filter(|range| is_range(*range) && is_target(argument))
            }
            None => None,
        },
        _ => None,
    })
}

/// `condition_from_binary_op`
fn compared<'a>(left: Option<Node<'a>>, right: Option<Node<'a>>, target: Node<'a>) -> Found<'a> {
    let left = without_parentheses(left.ok_or(Fails)?)?;
    let right = without_parentheses(right.ok_or(Fails)?)?;
    Ok(match (left.same_code(target), right.same_code(target)) {
        (true, _) => Some(right),
        (_, true) => Some(left),
        _ => None,
    })
}

/// `regexp_with_working_captures?`
fn sets_used_captures<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> Result<bool, Fails> {
    let sides = match node.kind() {
        Kind::MatchWithLvasgn => [node.place(0), None],
        Kind::Send if node.is_method("match") => {
            let receiver = node.receiver().ok_or(Fails)?;
            if has_named_captures(receiver, cx) {
                return Ok(true);
            }
            [Some(node.first_argument().ok_or(Fails)?), None]
        }
        _ => return Ok(false),
    };
    let mut sides = sides.into_iter().flatten();
    Ok(sides.any(|side| has_named_captures(side, cx)))
}

fn has_named_captures<'a>(node: Node<'a>, cx: &mut Cx<'a>) -> bool {
    node.kind() == Kind::Regexp
        && Regexp::of(node, cx).is_some_and(|regexp| {
            let mut exprs = regexp.exprs();
            exprs.any(|expr| expr.part == regexp_tree::Part::Named)
        })
}
