use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, TokenKind};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/ParenthesesAsGroupedExpression", |_config| {
        Ok(ParenthesesAsGroupedExpression)
    })
}

struct ParenthesesAsGroupedExpression;

impl Cop for ParenthesesAsGroupedExpression {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Begin]).tokens()
    }

    fn on_node<'a>(&self, group: Node<'a>, cx: &mut Cx<'a>) {
        if !group.source().starts_with('(') {
            return;
        }
        // Any other argument that starts with a parenthesis is valid.
        let Some(node) = group.parent().filter(|parent| parent.kind().is_call()) else {
            return;
        };
        let is_only = node.first_argument().is_some_and(|first| first.is(group))
            && node.last_argument().is_some_and(|last| last.is(group));
        if !is_only
            || node.is_parenthesized()
            || node.is_operator_method()
            || node.is_setter_method()
            || is_not_an_argument(group, cx)
        {
            return;
        }
        let start = group.span().start;
        let space = match node.loc(Part::Selector) {
            Some(name) if name.end < start => Span::new(name.end, start),
            _ => return,
        };
        let message = format!("`{}` interpreted as grouped expression.", group.source());
        cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
    }
}

/// `invalid_bare_argument?`: it needs the parentheses that it has.
fn is_not_an_argument(group: Node<'_>, cx: &Cx<'_>) -> bool {
    let mut children = group.children();
    let (Some(expression), None) = (children.next(), children.next()) else {
        return true;
    };
    let is_outside = |at: Span| !expression.span().contains(at);
    let mut tokens = cx.tokens_in(group).iter();
    if tokens.any(|token| token.kind == TokenKind::Semicolon && is_outside(token.span)) {
        return true;
    }
    let mut node = expression;
    while node.kind() == Kind::Begin && node.children().count() == 1 {
        node = node.first_child().unwrap_or(node);
    }
    assigns_several_values(node)
        || is_keyword_operator(node)
        || matches!(node.kind(), Kind::If | Kind::While | Kind::Until) && node.is_modifier_form()
        || is_command_call_operand(node)
}

fn assigns_several_values(node: Node<'_>) -> bool {
    if node.kind() == Kind::Masgn {
        return true;
    }
    let value = node.children().last().filter(|_| assigns(node));
    value.is_some_and(|value| value.kind() == Kind::Array && !value.is_bracketed())
}

fn assigns(node: Node<'_>) -> bool {
    node.is_assignment() || node.kind().is_call() && node.is_assignment_method()
}

fn is_keyword_operator(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::And | Kind::Or => node.is_semantic_operator(),
        Kind::Rescue | Kind::MatchPatternP => true,
        Kind::Send => node.is_prefix_not(),
        _ => false,
    }
}

fn is_command_call_operand(node: Node<'_>) -> bool {
    let value = if assigns(node) {
        node.children().last()
    } else if node.kind() == Kind::Send && node.is_prefix_bang() {
        node.receiver()
    } else {
        return is_command_call_with_do_block(node);
    };
    value.is_some_and(|value| is_command_call(value) || is_command_call_operand(value))
}

fn is_command_call(node: Node<'_>) -> bool {
    let call = match node.kind().is_any_block() {
        true => node.send_node(),
        false => Some(node),
    };
    call.is_some_and(|call| {
        (call.kind().is_call() || matches!(call.kind(), Kind::Super | Kind::Yield))
            && call.has_arguments()
            && !call.is_parenthesized()
            && !call.is_operator_method()
    })
}

fn is_command_call_with_do_block(mut node: Node<'_>) -> bool {
    while let Some(receiver) = node.receiver().filter(|_| node.kind().is_call()) {
        node = receiver;
    }
    node.kind().is_any_block() && node.has_keywords() && is_command_call(node)
}
