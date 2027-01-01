use crate::cops::support::parentheses::{
    has_parentheses, only_begin, remove_parentheses, separate_words, strands_code_after_heredoc,
};
use crate::cops::support::reparsed_equivalence::{Oversized, Reparsed, verified_by_reparse};
use crate::plugin::{
    Cop, CopDef, Cx, Fixer, Interests, Kind, Literal, Node, NodeId, Part, Slot, Value,
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantParentheses", |config| {
        let ternary = config.for_cop("Style/TernaryParentheses");
        let style = ternary.get("EnforcedStyle").and_then(Value::as_str);
        let requires = ["require_parentheses", "require_parentheses_when_complex"];
        let is_on = ternary.get("Enabled").is_some_and(Value::is_truthy);
        let condition = "Style/ParenthesesAroundCondition";
        let multiline = config.for_cop(condition);
        let multiline = multiline.get("AllowInMultilineConditions");
        Ok(RedundantParentheses {
            ternaries_require_them: is_on && style.is_some_and(|style| requires.contains(&style)),
            allows_multiline_conditions: config.is_enabled(condition)
                && multiline.is_some_and(Value::is_truthy),
            modern_patterns: config.target_ruby() > (2, 7),
        })
    })
}

const BLOCK_BODY: &str = "block body";

struct RedundantParentheses {
    ternaries_require_them: bool,
    allows_multiline_conditions: bool,
    /// `a in b` is an expression, and `a => b` is not.
    modern_patterns: bool,
}

/// What looks redundant, and around what. The parser has the last word.
#[derive(Default)]
struct Pending(Vec<(NodeId, &'static str)>);

impl Cop for RedundantParentheses {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Begin])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !has_parentheses(node) {
            return;
        }
        let Some(inner) = node.first_child() else {
            return;
        };
        if self.are_allowed(node, inner, cx) {
            return;
        }
        if let Some((node, around)) = self.find(node, inner) {
            let pending: &mut Pending = cx.state();
            match pending.0.iter_mut().find(|(id, _)| *id == node.id()) {
                Some(known) => known.1 = around,
                None => pending.0.push((node.id(), around)),
            }
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let pending = std::mem::take(&mut cx.state::<Pending>().0);
        let nodes: Vec<Node<'a>> = pending.iter().map(|(id, _)| cx.node(*id)).collect();
        for node in verified_by_reparse(cx, &nodes, Oversized::Report, &WithoutParentheses) {
            let around = pending.iter().find(|(id, _)| *id == node.id());
            let around = around.map_or("", |(_, around)| around);
            let message = format!("Don't use parentheses around {around}.");
            cx.offense_with_fix(node, message, |fixer, cx| {
                remove_parentheses(fixer, node, cx)
            });
        }
    }
}

// --- what is allowed ---

impl RedundantParentheses {
    fn are_allowed(&self, node: Node<'_>, inner: Node<'_>, cx: &Cx<'_>) -> bool {
        use Kind::*;
        if strands_code_after_heredoc(node, cx) {
            return true;
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        let has_one = inner.right_sibling().is_none();
        let is_in_resbody = [Some(parent), parent.parent()]
            .into_iter()
            .flatten()
            .any(|ancestor| ancestor.kind() == Resbody);
        let pattern = if self.modern_patterns {
            MatchPatternP
        } else {
            MatchPattern
        };
        is_in_resbody
            || parent.kind().is_call() && inner.kind() == pattern
            || parent.kind() == Pin && has_one && !inner.is_any(Kind::VARIABLE)
            || parent.is_keyword() && separate_words(cx, node)
            || !has_one && !takes_statements(parent.kind())
            || parent.is_ternary() && self.ternaries_require_them
            || parent.is_any(&[Irange, Erange, WhilePost, UntilPost, MatchWithLvasgn])
            || is_only_argument(parent)
            || parent.is_any(&[Return, Next, Break]) && parent.is_multiline()
    }
}

fn takes_statements(kind: Kind) -> bool {
    kind == Kind::Begin || kind.is_any_def() || kind.is_any_block()
}

/// `a (b)`: `like_method_argument_parentheses?`
fn is_only_argument(call: Node<'_>) -> bool {
    call.is_any(&[Kind::Send, Kind::Super, Kind::Yield])
        && !call.is_parenthesized()
        && !call.is_operator_method()
        && call.arguments().count() == 1
        && call
            .first_argument()
            .is_some_and(|argument| argument.kind() == Kind::Begin)
}

// --- what is redundant ---

impl RedundantParentheses {
    /// The parentheses, and what they are around.
    fn find<'a>(&self, node: Node<'a>, inner: Node<'a>) -> Option<(Node<'a>, &'static str)> {
        if let Some(around) = self.describe(node, inner) {
            // The literal takes up the inner of two pairs. The outer one is redundant.
            let is_range = around != BLOCK_BODY
                && inner.is_any(Kind::RANGE)
                && !is_parenthesized_argument(node, inner);
            let node = if is_range { node.parent()? } else { node };
            return Some((node, around));
        }
        let is_call = inner.kind().is_call()
            || inner.has_braces() && inner.kind().is_any_block() && !is_lambda_or_proc(inner);
        if !is_call {
            return None;
        }
        let call = inner.send_node().unwrap_or(inner);
        if call.is_unary_operation() {
            return (!node.is_chained() && is_redundant_around(node, operand(call)?))
                .then_some((node, "a unary operation"));
        }
        (!is_setter_in_condition(node, call) && is_redundant_around(node, call))
            .then_some((node, "a method call"))
    }

    fn describe(&self, node: Node<'_>, inner: Node<'_>) -> Option<&'static str> {
        use Kind::*;
        let parent = node.parent();
        if is_redundant_keyword(inner) {
            return Some("a keyword");
        }
        if is_redundant_literal(node, inner) {
            return Some("a literal");
        }
        if inner.is_any(Kind::VARIABLE) {
            return Some("a variable");
        }
        if inner.kind() == Const {
            return Some("a constant");
        }
        if parent.is_some_and(|parent| parent.kind().is_any_block())
            || is_open_range_at_an_end(node, inner)
        {
            return Some(BLOCK_BODY);
        }
        if inner.kind().is_assignment() && parent.is_none_or(|parent| parent.kind() == Begin) {
            return Some("an assignment");
        }
        let is_arrow = inner.send_node().is_some_and(Node::is_lambda_literal);
        if is_lambda_or_proc(inner) && (inner.has_braces() || is_arrow) {
            return Some("an expression");
        }
        if is_one_line_pattern(node, inner) {
            return Some("a one-line pattern matching");
        }
        let grandparent = parent.and_then(Node::parent);
        if parent.is_some_and(|parent| parent.kind() == Begin)
            && grandparent.is_some_and(|grandparent| grandparent.kind() == Dstr)
        {
            return Some("an interpolated expression");
        }
        if is_parenthesized_argument(node, inner) && !inner.is_semantic_operator() {
            return Some("a method argument");
        }
        if is_one_line_rescue(node, inner) {
            return Some("a one-line rescue");
        }
        if node.is_chained() {
            return None;
        }
        if inner.is_any(&[And, Or]) {
            return self
                .is_redundant_operation(parent, inner)
                .then_some("a logical expression");
        }
        (inner.is_comparison_method() && parent.is_none()).then_some("a comparison expression")
    }

    fn is_redundant_operation(&self, parent: Option<Node<'_>>, inner: Node<'_>) -> bool {
        use Kind::*;
        if self.allows_multiline_conditions && inner.is_multiline() {
            return false;
        }
        parent.is_none_or(|parent| {
            !inner.is_semantic_operator()
                && !parent.is_any(&[Or, Send, Splat, Kwsplat])
                && !(inner.kind() == Or && parent.kind() == And)
                && !parent.is_ternary()
        })
    }
}

fn is_redundant_keyword(inner: Node<'_>) -> bool {
    if !inner.is_keyword() {
        return false;
    }
    if matches!(inner.source(), "__FILE__" | "__LINE__" | "__ENCODING__") {
        return true;
    }
    match only_begin(inner) {
        Some(argument) => has_parentheses(argument),
        None => inner.slots().next().is_none() || has_parentheses(inner),
    }
}

/// A range needs its parentheses, unless they are in parentheses themselves.
fn is_redundant_literal(node: Node<'_>, inner: Node<'_>) -> bool {
    let is_double = || {
        let parent = node.parent().filter(|parent| parent.kind() == Kind::Begin);
        parent.is_some_and(|parent| parent.children().count() == 1)
    };
    inner.is_literal() && (!inner.is_any(Kind::RANGE) || is_double())
}

/// `(..1)` as the first statement of several, or `(1..)` as the last.
fn is_open_range_at_an_end(node: Node<'_>, inner: Node<'_>) -> bool {
    let Some(parent) = node.parent().filter(|parent| parent.kind() == Kind::Begin) else {
        return false;
    };
    let is_node = |other: Option<Node<'_>>| other.is_some_and(|other| other.same_code(node));
    inner.is_any(Kind::RANGE)
        && (inner.range_begin().is_none() && is_node(parent.first_child())
            || inner.range_end().is_none() && is_node(parent.children().last()))
}

fn is_lambda_or_proc(node: Node<'_>) -> bool {
    node.is_lambda() || node.is_proc()
}

fn is_one_line_pattern(node: Node<'_>, inner: Node<'_>) -> bool {
    let is_value = |parent: Node<'_>| parent.is_endless() || parent.kind().is_assignment();
    inner.is_any(Kind::ANY_MATCH_PATTERN)
        && !node.parent().is_some_and(is_value)
        && inner
            .ancestors()
            .all(|ancestor| !ancestor.is_any(&[Kind::And, Kind::Or]))
}

/// `a((b))`, unless `b` is an `if` or takes arguments without parentheses.
fn is_parenthesized_argument(node: Node<'_>, inner: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent().filter(|parent| parent.kind().is_call()) else {
        return false;
    };
    let takes_arguments = inner.kind().is_call()
        && (inner.receiver().is_none() || inner.loc(Part::Dot).is_some())
        && inner.has_arguments();
    parent.is_parenthesized()
        && !inner.is_any(&[If, While, Until, Rescue])
        && !takes_arguments
        && !parent
            .receiver()
            .is_some_and(|receiver| receiver.same_code(node))
}

fn is_one_line_rescue(node: Node<'_>, inner: Node<'_>) -> bool {
    let Some(parent) = node.parent().filter(|_| inner.kind() == Kind::Rescue) else {
        return false;
    };
    let is_condition = parent.kind().is_conditional()
        && parent
            .condition()
            .is_some_and(|condition| condition.same_code(node));
    !is_condition
        && !parent.is_ternary()
        && !parent.is_any(&[Kind::Send, Kind::Csend, Kind::Array, Kind::Pair])
}

/// `if (a.b = c)`, which `Lint/AssignmentInCondition` asks for.
fn is_setter_in_condition(node: Node<'_>, call: Node<'_>) -> bool {
    let is_condition = |parent: Node<'_>| {
        parent.is_any(&[Kind::If, Kind::While, Kind::Until])
            && parent
                .condition()
                .is_some_and(|condition| condition.is(node))
    };
    call.is_setter_method() && node.parent().is_some_and(is_condition)
}

/// `a` of `-!a`.
fn operand(mut call: Node<'_>) -> Option<Node<'_>> {
    while call.kind() == Kind::Send && call.is_unary_operation() && !call.is_prefix_not() {
        call = call.receiver()?;
    }
    Some(call)
}

/// `method_call_with_redundant_parentheses?`
fn is_redundant_around(node: Node<'_>, call: Node<'_>) -> bool {
    use Kind::*;
    if !call.is_any(&[Send, Csend, Super, Yield, Defined]) || call.is_prefix_not() {
        return false;
    }
    let is_alone = node
        .parent()
        .is_none_or(|parent| !parent.is_any(&[Splat, Kwsplat]) && parent.slots().count() == 1);
    is_alone || !call.has_arguments() || has_parentheses(call) || is_index(call)
}

/// `a.b[c]`, where something in `a.b` is more than a call with arguments.
fn is_index(call: Node<'_>) -> bool {
    use Kind::*;
    let is_plain = |node: Node<'_>| {
        node.is_any(&[Str, Array, Hash, Const, Ivar, Gvar, Cvar, Lvar])
            || node.kind() == Send && !node.has_arguments()
    };
    call.kind() == Send
        && call.is_method("[]")
        && call
            .receiver()
            .is_some_and(|receiver| receiver.each_node().any(is_plain))
}

// --- the check by parsing ---

/// Trees are the same when they differ only in grouping, and `a && (b && c)` is the
/// same as `a && b && c`: neither operator can be redefined.
struct WithoutParentheses;

impl Reparsed for WithoutParentheses {
    fn correct<'a>(&self, fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) {
        remove_parentheses(fixer, node, cx);
    }

    fn is_same(&self, before: Option<Node<'_>>, after: Option<Node<'_>>) -> bool {
        outline(before) == outline(after)
    }
}

/// A tree written out in order.
#[derive(Debug, PartialEq)]
enum Item<'a> {
    Open(Kind, usize),
    Nil,
    Name(&'a str),
    Value(Literal<'a>),
}

fn outline(root: Option<Node<'_>>) -> Vec<Item<'_>> {
    let mut items = Vec::new();
    if let Some(root) = root {
        write(root, &mut items);
    }
    items
}

fn write<'a>(node: Node<'a>, items: &mut Vec<Item<'a>>) {
    let kind = node.kind();
    let mut parts = Vec::new();
    match kind {
        Kind::Begin | Kind::Kwbegin => {
            statements(node, &mut parts);
            if kind == Kind::Begin && parts.len() == 1 {
                return write(parts[0], items);
            }
        }
        Kind::And | Kind::Or => operands(kind, node, &mut parts),
        _ => {
            items.push(Item::Open(kind, node.slots().count()));
            for slot in node.slots() {
                match slot {
                    Slot::Node(child) => write(child, items),
                    Slot::Nil => items.push(Item::Nil),
                    Slot::Name(name) => items.push(Item::Name(name)),
                    Slot::Value(value) => items.push(Item::Value(value)),
                }
            }
            return;
        }
    }
    items.push(Item::Open(kind, parts.len()));
    for part in parts {
        write(part, items);
    }
}

fn statements<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    for child in node.children() {
        if child.kind() == Kind::Begin {
            statements(child, out);
        } else {
            out.push(child);
        }
    }
}

fn operands<'a>(kind: Kind, node: Node<'a>, out: &mut Vec<Node<'a>>) {
    for side in node.children() {
        let mut inside = Vec::new();
        statements(side, &mut inside);
        let side = match inside[..] {
            [only] if side.kind() == Kind::Begin => only,
            _ => side,
        };
        if side.kind() == kind {
            operands(kind, side, out);
        } else {
            out.push(side);
        }
    }
}
