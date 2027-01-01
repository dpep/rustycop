//! How far the later lines of an operation or a chain of calls are indented: RuboCop's
//! `MultilineExpressionIndentation`.

use super::alignment::Alignment;
use super::check_assignment::extract_rhs;
use super::lines::line_indentation;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Node, Part, Span, Value};

/// `validate_config`
///
/// # Errors
/// On a width for code that isn't indented but aligned.
pub fn refuse_width_if_aligned(cop: &str, config: &CopConfig) -> Result<(), ConfigError> {
    let style = config.get("EnforcedStyle").and_then(Value::as_str);
    let width = config.get("IndentationWidth");
    if style != Some("aligned") || !width.is_some_and(Value::is_truthy) {
        return Ok(());
    }
    Err(ConfigError(format!(
        "The `{cop}` cop only accepts an `IndentationWidth` configuration parameter when \
         `EnforcedStyle` is `indented`."
    )))
}

/// The top of a chain of calls, whose line the others are indented from.
pub fn left_hand_side(receiver: Node<'_>) -> Node<'_> {
    let mut lhs = receiver;
    while let Some(parent) = lhs.parent()
        && parent.kind().is_call()
        && parent.loc(Part::Dot).is_some()
        && !parent.is_assignment_method()
    {
        lhs = parent;
    }
    lhs
}

/// Of the line that a node starts on.
pub fn indentation(node: Node<'_>, cx: &Cx<'_>) -> i64 {
    line_indentation(cx, node.first_line())
}

/// More after a keyword, so that the condition is set apart from the body.
pub fn correct_indentation(node: Node<'_>, alignment: Alignment) -> i64 {
    match keyword_with_special_indentation(node) {
        Some(keyword) if keyword.kind() != Kind::If || !keyword.is_modifier_form() => {
            alignment.width + alignment.tab_width
        }
        _ => alignment.width,
    }
}

/// The `if`, loop or `return` that has the node in its condition or value.
pub fn keyword_with_special_indentation(node: Node<'_>) -> Option<Node<'_>> {
    node.ancestors().find(|ancestor| {
        !ancestor.is_ternary()
            && indented_expression(*ancestor).is_some_and(|e| e.span().contains(node.span()))
    })
}

/// `indented_keyword_expression`, for the keywords that have one.
pub fn indented_expression(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        Kind::For => node.place(1),
        Kind::If | Kind::While | Kind::Until | Kind::Return => node.first_child(),
        _ => None,
    }
}

/// The call that has the node in an argument, unless a block is in between.
pub fn argument_in_method_call(node: Node<'_>, needs_parentheses: bool) -> Option<Node<'_>> {
    let mut outer = node.ancestors().take_while(|a| a.kind() != Kind::Block);
    outer.find(|call| {
        call.kind() == Kind::Send
            && !call.is_setter_method()
            && (!needs_parentheses || call.is_parenthesized())
            && call
                .arguments()
                .any(|argument| argument.span().contains(node.span()))
    })
}

/// The assignment that has the code in its value.
pub fn part_of_assignment_rhs<'a>(node: Node<'a>, code: Span) -> Option<Node<'a>> {
    use Kind::*;
    let has_code = |part: Option<Node<'_>>| part.is_some_and(|part| part.span().contains(code));
    let mut outer = node.ancestors().take_while(|ancestor| {
        let is_apart = ancestor.is_any(&[If, While, Until, For, Return, Array, Kwbegin]);
        !is_apart && !(ancestor.kind() == Block && has_code(ancestor.body()))
    });
    outer.find(|ancestor| ancestor.is_assignment() && has_code(extract_rhs(*ancestor)))
}

/// Code in parentheses can be laid out in any way.
pub fn is_in_parentheses(node: Node<'_>) -> bool {
    let mut ancestors = node.ancestors();
    ancestors.any(|ancestor| is_grouped(ancestor) || is_inside_argument_list(node, ancestor))
}

/// `grouped_expression?`
pub fn is_grouped(node: Node<'_>) -> bool {
    node.kind() == Kind::Begin && node.loc(Part::Begin).is_some()
}

/// `inside_arg_list_parentheses?`
pub fn is_inside_argument_list(node: Node<'_>, call: Node<'_>) -> bool {
    if call.kind() != Kind::Send || !call.is_parenthesized() {
        return false;
    }
    let (begin, end) = (call.loc(Part::Begin), call.loc(Part::End));
    begin.is_some_and(|begin| node.span().start > begin.start)
        && end.is_some_and(|end| node.span().end < end.end)
}

/// What the code is, for a message.
pub fn operation_description(node: Node<'_>, rhs: Span) -> String {
    if let Some(ancestor) = keyword_with_special_indentation(node) {
        let keyword = ancestor.keyword().unwrap_or_default();
        let kind = match keyword {
            "for" => "collection",
            _ => "condition",
        };
        let article = match keyword.starts_with(['i', 'u']) {
            true => "an",
            false => "a",
        };
        return format!("a {kind} in {article} `{keyword}` statement");
    }
    let is_assigned = part_of_assignment_rhs(node, rhs).is_some();
    let tail = if is_assigned { " in an assignment" } else { "" };
    format!("an expression{tail}")
}
