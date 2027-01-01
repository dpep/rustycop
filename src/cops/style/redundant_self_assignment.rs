use crate::cops::support::parser_tokens::token_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, TokenKind};

#[rustfmt::skip]
const METHODS_RETURNING_SELF: [&str; 25] = [
    "append", "clear", "collect!", "compare_by_identity", "concat", "delete_if", "fill",
    "initialize_copy", "insert", "keep_if", "map!", "merge!", "prepend", "push", "rehash",
    "replace", "reverse!", "rotate!", "shuffle!", "sort!", "sort_by!", "transform_keys!",
    "transform_values!", "unshift", "update",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantSelfAssignment", |_config| {
        Ok(RedundantSelfAssignment)
    })
}

struct RedundantSelfAssignment;

impl Cop for RedundantSelfAssignment {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new()
            .kinds(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Csend])
            .setters()
            .tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let value = if node.kind().is_call() {
            changed_attribute(node)
        } else {
            changed_variable(node)
        };
        let (Some(value), Some(operator)) = (value, node.loc(Part::Operator)) else {
            return;
        };
        let message = format!(
            "Redundant self assignment detected. Method `{}` modifies its receiver in place.",
            value.method_name().unwrap_or_default()
        );
        cx.offense_with_fix(operator, message, |fixer, cx| {
            let prefix = Span::new(node.span().start, value.span().start);
            if !is_unsafe_to_remove(prefix, cx) {
                fixer.remove(prefix);
            }
        });
    }
}

/// `a.push(1)` in `a = a.push(1)`.
fn changed_variable(node: Node<'_>) -> Option<Node<'_>> {
    let value = node.rhs()?;
    if !value.kind().is_call() && !value.kind().is_any_block() {
        return None;
    }
    let receiver = value.receiver().filter(|_| returns_self(value))?;
    let kind = match node.kind() {
        Kind::Lvasgn => Kind::Lvar,
        Kind::Ivasgn => Kind::Ivar,
        Kind::Cvasgn => Kind::Cvar,
        _ => Kind::Gvar,
    };
    (receiver.kind() == kind && receiver.name() == node.name()).then_some(value)
}

/// `a.b.push(1)` in `a.b = a.b.push(1)`, where a block would not do.
fn changed_attribute(node: Node<'_>) -> Option<Node<'_>> {
    let name = node.method_name()?.strip_suffix('=')?;
    let value = node
        .arguments()
        .next()
        .filter(|value| value.kind().is_call())?;
    let read = value.receiver().filter(|_| returns_self(value))?;
    let is_same_receiver = match (read.receiver(), node.receiver()) {
        (Some(read), Some(written)) => read.same_code(written),
        (read, written) => read.is_none() && written.is_none(),
    };
    let is_same = read.kind().is_call()
        && !read.has_arguments()
        && read.method_name() == Some(name)
        && is_same_receiver;
    is_same.then_some(value)
}

fn returns_self(call: Node<'_>) -> bool {
    call.method_name()
        .is_some_and(|name| METHODS_RETURNING_SELF.contains(&name))
}

/// It has a comment, a heredoc, or the end of a string that RuboCop has as more than one
/// token.
fn is_unsafe_to_remove(prefix: Span, cx: &Cx<'_>) -> bool {
    let code = cx.text(prefix);
    if !code.contains('\n') && !code.contains("<<") {
        return false;
    }
    let tokens = cx.tokens_in(prefix);
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        index = token_at(cx, tokens, index).1;
        if matches!(
            token.kind,
            TokenKind::Comment
                | TokenKind::HeredocBegin
                | TokenKind::HeredocEnd
                | TokenKind::RegexpEnd
                | TokenKind::StringEnd
        ) {
            return true;
        }
    }
    false
}
