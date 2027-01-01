//! Adapted from RuboCop's `style/ternary_parentheses.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::reparsed_equivalence::{Oversized, Reparsed, verified_by_reparse};
use crate::cops::support::surrounding_space::has_space_after;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TernaryParentheses", |config| {
        let styles = [
            ("require_parentheses", Style::Always),
            ("require_no_parentheses", Style::Never),
            ("require_parentheses_when_complex", Style::IfComplex),
        ];
        Ok(TernaryParentheses {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            allows_safe_assignment: config.is_on("AllowSafeAssignment"),
            one_line_match: match config.target_ruby() {
                (3.., _) => Kind::MatchPatternP,
                _ => Kind::MatchPattern,
            },
        })
    })
}

struct TernaryParentheses {
    style: Style,
    allows_safe_assignment: bool,
    /// What `a in b` is.
    one_line_match: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Always,
    Never,
    IfComplex,
}

impl Cop for TernaryParentheses {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_ternary() {
            return;
        }
        let Some(condition) = node.condition() else {
            return;
        };
        if !self.is_offense(condition)
            || condition.source().ends_with("\n)")
            || self.is_match_in_parentheses(condition)
        {
            return;
        }
        let is_parenthesized = condition.kind() == Kind::Begin;
        let message = match self.style {
            Style::IfComplex => {
                let command = if is_parenthesized { "Only use" } else { "Use" };
                format!("{command} parentheses for ternary expressions with complex conditions.")
            }
            Style::Always => "Use parentheses for ternary conditions.".to_owned(),
            Style::Never => "Omit parentheses for ternary conditions.".to_owned(),
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            if !is_parenthesized {
                fixer.wrap(condition, "(", ")");
            } else if is_redundant(condition, cx) {
                WithoutParentheses.correct(fixer, condition, cx);
            }
        });
    }
}

impl TernaryParentheses {
    fn is_offense(&self, condition: Node<'_>) -> bool {
        let is_parenthesized = condition.kind() == Kind::Begin;
        if is_parenthesized {
            let first = condition.first_child();
            if first.is_some_and(|it| it.kind() == Kind::If && it.is_modifier_form()) {
                return false;
            }
            if is_safe_assignment(condition) {
                return !self.allows_safe_assignment;
            }
        }
        let wants_parentheses = match self.style {
            Style::Always => true,
            Style::Never => false,
            Style::IfComplex => is_complex(condition),
        };
        wants_parentheses != is_parenthesized
    }

    /// `(a in b) ? c : d`
    fn is_match_in_parentheses(&self, condition: Node<'_>) -> bool {
        let first = condition.slots().next();
        condition.loc_is(Part::Begin, "(")
            && matches!(first, Some(Slot::Node(first)) if first.kind() == self.one_line_match)
    }
}

/// `(a = b)`
fn is_safe_assignment(condition: Node<'_>) -> bool {
    use Kind::*;
    let Some(only) = condition
        .first_child()
        .filter(|_| condition.child(1).is_none())
    else {
        return false;
    };
    only.is_any(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn, Masgn]) || only.is_setter_method()
}

fn is_complex(condition: Node<'_>) -> bool {
    use Kind::*;
    match condition.kind() {
        Begin => condition.children().any(is_complex),
        Lvar | Ivar | Cvar | Gvar | Const | Defined | Yield => false,
        Send | Csend => condition.is_operator_method() && !condition.is_method("[]"),
        _ => true,
    }
}

/// Whether the ternary means the same without them.
fn is_redundant<'a>(condition: Node<'a>, cx: &Cx<'a>) -> bool {
    !is_safe_assignment(condition)
        && !condition.children().any(binds_less_tightly)
        && !verified_by_reparse(cx, &[condition], Oversized::Report, &WithoutParentheses).is_empty()
}

/// `below_ternary_precedence?`: `and`, `or` and `not`.
fn binds_less_tightly(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::And | Kind::Or => node.is_semantic_operator(),
        _ => node.is_prefix_not(),
    }
}

struct WithoutParentheses;

impl Reparsed for WithoutParentheses {
    fn correct<'a>(&self, fixer: &mut Fixer, condition: Node<'a>, cx: &Cx<'a>) {
        let (Some(begin), Some(end)) = (condition.loc(Part::Begin), condition.loc(Part::End))
        else {
            return;
        };
        fixer.remove(begin);
        fixer.remove(end);
        if !has_space_after(cx, end) {
            fixer.insert_after(end, " ");
        }
        if let Some(call) = condition.children().last() {
            parenthesize_arguments(fixer, call);
        }
    }

    fn is_same(&self, before: Option<Node<'_>>, after: Option<Node<'_>>) -> bool {
        match (before, after) {
            (Some(before), Some(after)) => is_same_within_parentheses(before, after),
            (before, after) => before.is_none() && after.is_none(),
        }
    }
}

/// `a b` has to be `a(b)` before a `?`.
fn parenthesize_arguments(fixer: &mut Fixer, call: Node<'_>) {
    if !(call.kind().is_call() || call.kind() == Kind::Defined) || call.is_parenthesized() {
        return;
    }
    let (Some(first), Some(last)) = (call.first_argument(), call.last_argument()) else {
        return;
    };
    let has_dot = call.is_dot() || call.is_safe_navigation();
    let is_word = |name: &str| name.starts_with(|c: char| c.is_ascii_alphabetic());
    if !has_dot && !call.method_name().is_some_and(is_word) {
        return;
    }
    if let Some(name) = call.selector() {
        fixer.replace(Span::new(name.end, first.span().start), "(");
        fixer.insert_after(last, ")");
    }
}

/// `==` on what `normalize_reparsed_ast` returns.
fn is_same_within_parentheses(a: Node<'_>, b: Node<'_>) -> bool {
    let (a, b) = (without_parentheses(a), without_parentheses(b));
    if a.first_child().is_none() || b.first_child().is_none() {
        return a.same_code(b);
    }
    let is_same = |(a, b)| match (a, b) {
        (Slot::Node(a), Slot::Node(b)) => is_same_within_parentheses(a, b),
        (Slot::Nil, Slot::Nil) => true,
        (Slot::Name(a), Slot::Name(b)) => a == b,
        (Slot::Value(a), Slot::Value(b)) => a == b,
        _ => false,
    };
    a.kind() == b.kind()
        && a.slots().count() == b.slots().count()
        && a.slots().zip(b.slots()).all(is_same)
}

fn without_parentheses(mut node: Node<'_>) -> Node<'_> {
    while node.kind() == Kind::Begin
        && let Some(only) = node.first_child()
        && only.right_sibling().is_none()
    {
        node = only;
    }
    node
}
