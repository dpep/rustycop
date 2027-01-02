//! Adapted from RuboCop's `style/redundant_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::comments_help::contains_comments;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantCondition", |config| {
        let allowed = AllowedMethods::new(config);
        Ok(RedundantCondition { allowed })
    })
}

struct RedundantCondition {
    allowed: AllowedMethods,
}

impl Cop for RedundantCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_if = |it: &Node<'_>| it.kind() == Kind::If;
        if !self.is_offense(node)
            || (node.ancestors().filter(is_if)).any(|around| self.is_offense(around))
        {
            return;
        }
        let message = match node.else_branch() {
            Some(_) => "Use double pipes `||` instead.",
            None => "This condition is not needed.",
        };
        let operator = ternary_operator(node);
        cx.offense_with_fix(operator.unwrap_or(node.span()), message, |fixer, cx| {
            let mut inside = node.descendants().filter(|it| it.has_span());
            if inside.any(|it| contains_comments(it, cx)) {
                return;
            }
            match operator {
                Some(operator) => correct_ternary(node, operator, fixer),
                None => correct(node, fixer, cx),
            }
        });
    }
}

impl RedundantCondition {
    fn is_offense(&self, node: Node<'_>) -> bool {
        if node.is_modifier_form() || node.is_elsif_conditional() || node.is_elsif() {
            return false;
        }
        let is_kept = |it: Node<'_>| {
            it.kind() == Kind::If || it.kind() == Kind::Send && it.method_name() == Some("[]=")
        };
        let otherwise = node.place(2);
        !otherwise.is_some_and(is_kept)
            && self.repeats_condition(node)
            && (node.is_ternary()
                || otherwise.is_none_or(|it| !is_plain(it.kind()) || it.is_single_line()))
    }

    /// `synonymous_condition_and_branch?`
    fn repeats_condition(&self, node: Node<'_>) -> bool {
        let (Some(condition), Some(then)) = (node.condition(), node.place(1)) else {
            return false;
        };
        let is_condition = |it: Option<Node<'_>>| it.is_some_and(|it| it.same_code(condition));
        is_condition(Some(then))
            || self.is_true_or_else(node, condition)
            || are_assignments(node) && is_condition(then.rhs())
            || are_calls(node)
                && is_condition(then.first_argument())
                && then.method_name() != Some("[]")
    }

    /// `if_branch_is_true_type_and_else_is_not?`
    fn is_true_or_else(&self, node: Node<'_>, condition: Node<'_>) -> bool {
        let is_true = |it: Node<'_>| it.kind() == Kind::True;
        let name = condition.method_name().unwrap_or_default();
        (node.is_ternary() || node.is_if())
            && condition.kind().is_call()
            && condition.is_predicate_method()
            && !self.allowed.allow(name)
            && node.if_branch().is_some_and(is_true)
            && node.else_branch().is_some_and(|it| !is_true(it))
    }
}

/// Whether rubocop-ast has no class of its own for this kind, among those that can be
/// the code of a branch.
fn is_plain(kind: Kind) -> bool {
    use Kind::*;
    matches!(
        kind,
        Begin
            | Redo
            | Retry
            | Preexe
            | Postexe
            | Undef
            | NthRef
            | BackRef
            | SelfRef
            | Nil
            | True
            | False
            | Dsym
            | Iflipflop
            | Eflipflop
            | MatchCurrentLine
            | MatchWithLvasgn
            | MatchPattern
            | MatchPatternP
    )
}

/// `branches_have_assignment?`
fn are_assignments(node: Node<'_>) -> bool {
    let name = assigned_name(node.place(1));
    name.is_some() && name == assigned_name(node.place(2))
}

fn assigned_name(node: Option<Node<'_>>) -> Option<&str> {
    use Kind::*;
    node.filter(|it| it.is_any(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn]))?
        .name()
}

/// `branches_have_method?`: the same call, each with one argument.
fn are_calls(node: Node<'_>) -> bool {
    let (Some(then), Some(otherwise)) = (node.if_branch(), node.else_branch()) else {
        return false;
    };
    let same_receiver = match (then.receiver(), otherwise.receiver()) {
        (Some(a), Some(b)) => a.same_code(b),
        (a, b) => a.is_none() && b.is_none(),
    };
    has_one_argument(then)
        && has_one_argument(otherwise)
        && then.method_name() == otherwise.method_name()
        && same_receiver
}

/// `single_argument_method?`. `*a`, `**a` and `&a` can't be part of `a || b`.
fn has_one_argument(node: Node<'_>) -> bool {
    use Kind::*;
    let has_operator = |argument: Node<'_>| match argument.kind() {
        Splat | BlockPass | ForwardedRestarg | ForwardedKwrestarg | ForwardedArgs => true,
        Hash => argument
            .first_child()
            .is_some_and(|first| first.is_any(&[Kwsplat, ForwardedKwrestarg])),
        _ => false,
    };
    let mut arguments = node.arguments();
    node.kind() == Send
        && node.method_name() != Some("[]")
        && arguments.next().is_some_and(|first| !has_operator(first))
        && arguments.next().is_none()
}

/// From `?` to `:`, when `||` can go there.
fn ternary_operator(node: Node<'_>) -> Option<Span> {
    if !node.is_ternary() || are_calls(node) {
        return None;
    }
    Some(node.loc(Part::Question)?.to(node.loc(Part::Colon)?))
}

fn correct_ternary(node: Node<'_>, operator: Span, fixer: &mut Fixer) {
    fixer.replace(operator, "||");
    if let Some(range) = node.else_branch().filter(|it| is_range(*it)) {
        fixer.wrap(range, "(", ")");
    }
}

fn correct(node: Node<'_>, fixer: &mut Fixer, cx: &mut Cx<'_>) {
    if node.else_branch().is_none() {
        if let Some(branch) = node.if_branch() {
            fixer.replace(node, branch.source());
        }
        return;
    }
    let (Some(then), Some(otherwise)) = (node.place(1), node.place(2)) else {
        return cx.hand_over("RuboCop's cop raises on an `unless` with only an `else`");
    };
    let Some(mut code) = alternatives(node, then, otherwise, cx) else {
        return cx.hand_over("RuboCop's cop raises on `if true` with `true` in it");
    };
    if node.parent().is_some_and(|it| it.kind() == Kind::Send) {
        code = format!("({code})");
    }
    fixer.replace(node, code);
}

/// `make_ternary_form`
fn alternatives(
    node: Node<'_>,
    then: Node<'_>,
    otherwise: Node<'_>,
    cx: &Cx<'_>,
) -> Option<String> {
    if !are_calls(node) {
        let then = match then.kind() {
            Kind::True => condition_source(node.condition()?, cx)?,
            _ => then.source().to_string(),
        };
        return Some(format!("{then} || {}", else_source(node, otherwise)));
    }
    let (first, second) = (then.first_argument()?, otherwise.first_argument()?);
    if then.is_parenthesized() {
        let call = then.source();
        let call = call.strip_suffix(')').unwrap_or(call);
        return Some(format!("{call} || {})", operand(second)));
    }
    // Any binary operator binds tighter than `||`.
    if then.is_binary_operation() && !then.is_dot() {
        let (receiver, operator) = (then.receiver()?.source(), then.method_name()?);
        let (first, second) = (first.source(), second.source());
        return Some(format!("{receiver} {operator} ({first} || {second})"));
    }
    Some(format!("{} || {}", then.source(), operand(second)))
}

fn condition_source(condition: Node<'_>, cx: &Cx<'_>) -> Option<String> {
    if !condition.kind().is_call() {
        return None;
    }
    let at = condition.span();
    let argument = condition.first_argument();
    let Some(argument) = argument.filter(|_| !condition.is_parenthesized()) else {
        return Some(condition.source().to_string());
    };
    let method = cx.text(Span::new(at.start, condition.selector()?.end));
    let arguments = cx.text(Span::new(argument.span().start, at.end));
    Some(format!("{method}({arguments})"))
}

fn else_source(node: Node<'_>, otherwise: Node<'_>) -> String {
    let code = otherwise.source();
    if needs_parentheses(otherwise) {
        return format!("({code})");
    }
    let is_command = otherwise.kind() == Kind::Send
        && otherwise.has_arguments()
        && !otherwise.is_parenthesized()
        && !otherwise.is_operator_method()
        && !otherwise.is_assignment_method();
    if is_command {
        // Without the receiver, as in RuboCop.
        let arguments: Vec<&str> = otherwise.arguments().map(Node::source).collect();
        let name = otherwise.method_name().unwrap_or_default();
        return format!("{name}({})", arguments.join(", "));
    }
    match otherwise.rhs().filter(|_| are_assignments(node)) {
        Some(value) => operand(value),
        None => code.to_string(),
    }
}

/// An argument or a value, as the right side of `||`.
fn operand(node: Node<'_>) -> String {
    let code = node.source();
    if needs_parentheses(node) {
        format!("({code})")
    } else if node.kind() == Kind::Hash && !node.has_braces() {
        format!("{{ {code} }}")
    } else {
        code.to_string()
    }
}

fn is_range(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Irange, Kind::Erange])
}

/// `require_parentheses?`
fn needs_parentheses(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        If | While | Until => node.is_modifier_form(),
        Irange | Erange | Rescue => true,
        And | Or => node.is_semantic_operator(),
        Send => node.is_prefix_not(),
        Return | Next | Break | Yield | Super => node.has_arguments() && !node.is_parenthesized(),
        _ => false,
    }
}
