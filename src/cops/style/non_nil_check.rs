//! Adapted from RuboCop's `style/non_nil_check.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc::all;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NonNilCheck", |config| {
        let other = config.for_cop("Style/NilComparison");
        let style = other.get("EnforcedStyle");
        let compares =
            matches!(style, Some(Value::Str(it) | Value::Symbol(it)) if &**it == "comparison");
        Ok(NonNilCheck {
            changes_semantics: config.is_on("IncludeSemanticChanges"),
            compares: compares && config.is_enabled("Style/NilComparison"),
        })
    })
}

struct NonNilCheck {
    changes_semantics: bool,
    /// `Style/NilComparison` wants `x == nil`.
    compares: bool,
}

const REDUNDANT: &str = "Explicit non-nil checks are usually redundant.";

impl Cop for NonNilCheck {
    fn interests(&self) -> Interests {
        match self.changes_semantics {
            true => Interests::new().sends(&["!=", "nil?", "!"]),
            false if self.compares => Interests::new(),
            false => Interests::new().sends(&["!="]),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if is_result_of_predicate(node) {
            return;
        }
        match node.method_name() {
            Some("!=") => self.check_comparison(node, cx),
            Some("!") => {
                let check = node.receiver().filter(|it| is_nil_check(*it));
                if let Some(check) = check.filter(|_| !node.has_arguments()) {
                    let tested = check.receiver();
                    cx.offense_with_fix(node, REDUNDANT, |fixer, cx| {
                        if !loses_heredoc(node, tested, cx) {
                            fixer.replace(node, tested.map_or("self", Node::source));
                        }
                    });
                }
            }
            _ => {
                let parent = node
                    .parent()
                    .filter(|it| is_nil_check(node) && it.is_unless());
                let of_nil = |it: &Node<'_>| it.condition().is_some_and(is_nil_check);
                let keyword = parent.filter(of_nil).and_then(|it| it.loc(Part::Keyword));
                if let Some(keyword) = keyword {
                    let tested = node.receiver();
                    cx.offense_with_fix(node, REDUNDANT, |fixer, cx| {
                        if !loses_heredoc(node, tested, cx) {
                            fixer.replace(keyword, "if");
                            fixer.replace(node, tested.map_or("self", Node::source));
                        }
                    });
                }
            }
        }
    }
}

impl NonNilCheck {
    fn check_comparison<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let is_nil = arguments.next().is_some_and(|it| it.kind() == Kind::Nil);
        let Some(tested) = node
            .receiver()
            .filter(|_| is_nil && arguments.next().is_none())
        else {
            return;
        };
        let (message, better) = match self.changes_semantics {
            true => (REDUNDANT.to_owned(), tested.source().to_owned()),
            false => {
                let better = match is_operation(tested) {
                    true => format!("!({}).nil?", tested.source()),
                    false => format!("!{}.nil?", tested.source()),
                };
                (
                    format!("Prefer `{better}` over `{}`.", node.source()),
                    better,
                )
            }
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            if !loses_heredoc(node, Some(tested), cx) {
                fixer.replace(node, better);
            }
        });
    }
}

fn is_nil_check(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.is_method("nil?") && !node.has_arguments()
}

/// The last expression of a method whose name ends with `?`.
fn is_result_of_predicate(node: Node<'_>) -> bool {
    let is_body = |it: Node<'_>| {
        it.parent().is_some_and(|parent| {
            parent.kind().is_any_def()
                && parent.is_predicate_method()
                && parent.body().is_some_and(|body| body.is(it))
        })
    };
    let is_last = || node.right_sibling().is_none();
    let around = node.parent().filter(|it| it.kind() == Kind::Begin);
    is_body(node) || around.is_some_and(|around| is_last() && is_body(around))
}

/// `correction_removes_heredoc?`: the last line of a heredoc is in the code, but not in what
/// stays of it.
fn loses_heredoc(node: Node<'_>, stays: Option<Node<'_>>, cx: &Cx<'_>) -> bool {
    let Some(stays) = stays.filter(|_| node.is_multiline()) else {
        return false;
    };
    let mut ends = all(cx).filter_map(|heredoc| heredoc.loc(Part::HeredocEnd));
    ends.any(|end| node.span().contains(end) && !stays.span().contains(end))
}

/// `operator_expression?`
fn is_operation(node: Node<'_>) -> bool {
    use Kind::*;
    node.is_any(&[And, Or, Irange, Erange, Iflipflop, Eflipflop])
        || node.kind() == Send && node.is_operator_method()
        || node.is_ternary()
        || node.is_assignment()
}
