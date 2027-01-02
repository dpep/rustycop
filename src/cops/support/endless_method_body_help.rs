//! Whether `def a = b` can have a body: RuboCop's `EndlessMethodBodyHelp`.

use crate::plugin::{Kind, Node};

/// `endless_method_body?`, for the body of a method with an `end`.
#[derive(Clone, Copy, Debug)]
pub struct EndlessBody {
    /// Since Ruby 4.0, `a def b = c d` is allowed.
    pub allows_command_in_argument: bool,
    /// The cop puts parentheses around the arguments of the body's call.
    pub adds_parentheses: bool,
}

impl EndlessBody {
    pub fn fits(self, body: Node<'_>) -> bool {
        use Kind::*;
        let value = || assigned_value(body);
        let is_list = |it: Node<'_>| it.kind() == Array && !it.is_bracketed();
        !body.is_any(&[Begin, Kwbegin, Rescue, Ensure, Masgn])
            && !is_low_precedence(body)
            && !ends_in_omission(body)
            && !(body.is_assignment() && value().is_some_and(is_list))
            && !(body.is_assignment() && value().is_some_and(is_command))
            && !self.is_only_a_statement(body)
            && !(body.is_prefix_bang() && body.receiver().is_some_and(is_command))
            && !body.each_node().any(|it| {
                it.kind().is_any_block()
                    && it.has_keywords()
                    && it.send_node().is_some_and(is_command)
            })
    }

    /// `body_disallowed_outside_statement?`
    fn is_only_a_statement(self, body: Node<'_>) -> bool {
        let is_endless_command =
            body.kind().is_any_def() && body.is_endless() && body.body().is_some_and(is_command);
        is_endless_command
            || body.parent().is_some_and(|method| {
                !self.adds_parentheses && self.is_command_outside_statement(body, method)
                    || is_do_block_in_command(body, method)
            })
    }

    fn is_command_outside_statement(self, body: Node<'_>, method: Node<'_>) -> bool {
        if !is_command(body) || takes_command(method) {
            return false;
        }
        receiving_call(method)
            .is_none_or(|call| !self.allows_command_in_argument || call.arguments().count() != 1)
    }
}

fn is_low_precedence(body: Node<'_>) -> bool {
    use Kind::*;
    match body.kind() {
        MatchPattern | MatchPatternP | WhilePost | UntilPost => true,
        And | Or => body.is_semantic_operator(),
        If | While | Until => body.is_modifier_form(),
        _ => false,
    }
}

/// It ends in `a:`, `*`, `**` or `&`, and so would go on with the next line.
fn ends_in_omission(body: Node<'_>) -> bool {
    let mut last = body
        .descendants()
        .filter(|it| it.has_span() && it.span().end == body.span().end);
    last.any(|it| match it.kind() {
        Kind::Pair => it.is_value_omission(),
        Kind::ForwardedRestarg | Kind::ForwardedKwrestarg => true,
        Kind::BlockPass => it.first_child().is_none(),
        _ => false,
    })
}

/// `command_position?`
fn takes_command(method: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = method.parent() else {
        return true;
    };
    let is_method = |it: Option<Node<'_>>| it.is_some_and(|it| it.is(method));
    match parent.kind() {
        Begin | Kwbegin | Rescue | Ensure => true,
        Masgn => false,
        _ if parent.is_assignment() => true,
        kind if kind.is_call() && parent.is_assignment_method() => {
            is_method(parent.last_argument())
        }
        Resbody | When | InPattern | While | Until | For | Class | Module | Sclass | Block
        | Numblock | Itblock => is_method(parent.body()),
        If => !parent.is_ternary() && !is_method(parent.condition()),
        Case | CaseMatch => is_method(parent.else_branch()),
        _ => false,
    }
}

/// The call that it is an argument of.
fn receiving_call(method: Node<'_>) -> Option<Node<'_>> {
    let call = method.parent().filter(|parent| parent.kind().is_call())?;
    call.arguments().any(|it| it.is(method)).then_some(call)
}

/// `do_end_block_body_in_command_argument?`
fn is_do_block_in_command(body: Node<'_>, method: Node<'_>) -> bool {
    receiving_call(method).is_some_and(|call| !call.is_parenthesized())
        && body.each_node().any(|it| {
            it.kind().is_any_block()
                && it.has_keywords()
                && !it.send_node().is_some_and(Node::is_lambda_literal)
        })
}

fn assigned_value(node: Node<'_>) -> Option<Node<'_>> {
    let mut node = Some(node);
    while let Some(around) = node.filter(|it| it.is_assignment() || it.kind() == Kind::Rescue) {
        node = match around.kind() {
            Kind::Rescue => around.body(),
            _ => around.children().last(),
        };
    }
    node
}

/// `command_call?`, for a call with a block as well
pub fn is_command(node: Node<'_>) -> bool {
    use Kind::*;
    let node = match node.kind() {
        kind if kind.is_any_block() => node.send_node().unwrap_or(node),
        _ => node,
    };
    match node.kind() {
        Return => node.has_arguments(),
        Send | Csend | Super | Yield => node.is_command_call(),
        _ => false,
    }
}
