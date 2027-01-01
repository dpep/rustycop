//! Adapted from RuboCop's `style/safe_navigation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::cops::support::nil_methods::NilMethods;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{
    ConfigError, Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value,
};

const MESSAGE: &str = "Use safe navigation (`&.`) instead of checking if an object exists \
                       before calling the method.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SafeNavigation", |config| {
        let converts = config.get("ConvertCodeThatCanStartToReturnNil");
        let max = match config.get("MaxChainLength") {
            None => Some(2),
            Some(value) => value.as_int().and_then(|max| usize::try_from(max).ok()),
        };
        Ok(SafeNavigation {
            nil_methods: NilMethods::new(config),
            converts_nil_checks: converts.is_some_and(Value::is_truthy),
            max_chain: max.ok_or_else(|| ConfigError("MaxChainLength is not a number".into()))?,
            may_chain: config.is_enabled("Lint/SafeNavigationChain"),
        })
    })
    .min_ruby(2, 3)
}

struct SafeNavigation {
    nil_methods: NilMethods,
    /// `!a.nil? && a.b` counts, which is `nil` afterwards where it was `false`.
    converts_nil_checks: bool,
    max_chain: usize,
    /// Another cop makes sure that a call on the result has a `&.` too.
    may_chain: bool,
}

impl Cop for SafeNavigation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::And])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::If {
            self.check_if(node, cx);
        } else {
            self.check_and(node, cx);
        }
    }
}

impl SafeNavigation {
    fn check_if<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.has_else() || node.is_elsif() {
            return;
        }
        let Some((checked, chain)) = checked_and_chain(node) else {
            return;
        };
        let Some(receiver) = receiver_like(chain, checked) else {
            return;
        };
        let (Some(call), Some(body)) = (receiver.parent(), body_of(node)) else {
            return;
        };
        if !self.is_offense(node, checked, chain, receiver)
            || is_operator_call(call)
            || call.is_double_colon()
        {
            return;
        }
        cx.offense_with_fix(node, MESSAGE, |fixer, cx| {
            let (whole, kept) = (node.span(), body.span());
            fixer.remove(Span::new(whole.start, kept.start));
            fixer.remove(Span::new(kept.end, whole.end));
            if checked.kind() == Kind::Csend {
                fixer.replace(receiver, checked.source());
            }
            if let Some(dot) = call.loc(Part::Dot).filter(|_| !call.is_safe_navigation()) {
                fixer.insert_before(dot, "&");
            }
            move_comments(fixer, node, chain, cx);
            add_safe_navigation(fixer, call);
        });
    }

    /// Each operand and the next one, as in `a && a.b && c`.
    fn check_and<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let items = operands_and_operators(node);
        for at in (0..items.len()).step_by(2) {
            if let [
                Item::Operand(left),
                Item::Operator(operator),
                Item::Operand(right),
                ..,
            ] = items[at..]
            {
                self.check_operands(node, left, operator, right, cx);
            }
        }
    }

    fn check_operands<'a>(
        &self,
        node: Node<'a>,
        left: Node<'a>,
        operator: Span,
        right: Node<'a>,
        cx: &mut Cx<'a>,
    ) {
        let not_nil = not_nil_checked(left);
        if not_nil.is_some() && !self.converts_nil_checks {
            return;
        }
        let checked = not_nil.unwrap_or(left);
        let Some(receiver) = receiver_like(without_parentheses(right), checked) else {
            return;
        };
        if !self.is_offense(node, checked, right, receiver) {
            return;
        }
        let at = left.span().to(right.span());
        cx.offense_with_fix(at, MESSAGE, |fixer, cx| {
            if is_ignored_node(cx, node) || ends_in_or(node) {
                return;
            }
            let space = Space {
                side: Side::Right,
                ..Space::default()
            };
            fixer.remove(with_surrounding_space(cx, left, space));
            fixer.remove(with_surrounding_space(cx, operator, space));
            fixer.replace(receiver, checked.source());
            move_comments(fixer, node, right, cx);
            add_safe_navigation(fixer, receiver);
        });
        ignore_node(cx, node);
    }

    /// `offending_node?`, for the receiver in the chain that reads like what was checked.
    fn is_offense(
        &self,
        node: Node<'_>,
        checked: Node<'_>,
        chain: Node<'_>,
        receiver: Node<'_>,
    ) -> bool {
        let is_plain_unless = node.is_unless() && !is_called_on_or_argument(checked);
        !is_plain_unless
            && chain_length(chain, receiver) <= self.max_chain
            && !receiver
                .parent()
                .is_some_and(|call| self.uses_unsafe_method(node, chain, call))
            && !(chain.kind() == Kind::Send && chain.is_method("empty?"))
    }

    /// `unsafe_method_used?`. The calls around the chain count too when the chain is the
    /// first call itself.
    fn uses_unsafe_method(&self, node: Node<'_>, chain: Node<'_>, call: Node<'_>) -> bool {
        if is_unsafe_method(node, call) {
            return true;
        }
        for around in call.ancestors().filter(|a| a.kind() == Kind::Send) {
            let name = around.method_name().unwrap_or_default();
            if !self.may_chain || is_unsafe_method(node, around) || self.nil_methods.has(name) {
                return true;
            }
            if around.same_code(chain) {
                return false;
            }
        }
        false
    }
}

// --- `if` ---

/// What the condition makes sure of, and the code that runs then.
fn checked_and_chain(node: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let condition = node.condition()?;
    let (when_true, when_false) = (node.place(1), node.place(2));
    if node.is_ternary() {
        let is_nil = |branch: Option<Node<'_>>| branch.is_some_and(|b| b.kind() == Kind::Nil);
        if is_nil(when_true)
            && let Some(checked) = nil_checked(condition)
        {
            return Some((checked, when_false?));
        }
        if !is_nil(when_false) {
            return None;
        }
        return Some((not_nil_checked(condition).unwrap_or(condition), when_true?));
    }
    match (when_true, when_false) {
        (None, Some(chain)) => Some((nil_checked(condition).unwrap_or(condition), chain)),
        (Some(chain), None) => Some((not_nil_checked(condition).unwrap_or(condition), chain)),
        _ => None,
    }
}

/// `a` for `a.nil?` and `!a`.
fn nil_checked(condition: Node<'_>) -> Option<Node<'_>> {
    let checks = condition.kind() == Kind::Send
        && (condition.is_method("nil?") || condition.is_method("!"))
        && !condition.has_arguments();
    checks.then(|| condition.receiver()).flatten()
}

/// `a` for `!a.nil?`.
fn not_nil_checked(condition: Node<'_>) -> Option<Node<'_>> {
    let negates =
        condition.kind() == Kind::Send && condition.is_method("!") && !condition.has_arguments();
    let checks = condition.receiver().filter(|_| negates)?;
    nil_checked(checks).filter(|_| checks.is_method("nil?"))
}

/// The branch to keep.
fn body_of(node: Node<'_>) -> Option<Node<'_>> {
    if !node.is_ternary() {
        return node.if_branch();
    }
    let mut branches = node.branches().into_iter().flatten();
    branches.find(|branch| branch.kind() != Kind::Nil)
}

/// `dotless_operator_call?`: `a[0]` or `a + 1`, here or in what is done with the result.
fn is_operator_call(mut call: Node<'_>) -> bool {
    let is_operator = |call: Node<'_>| call.loc(Part::Dot).is_none() && call.is_operator_method();
    if is_operator(call) {
        return true;
    }
    while let Some(around) = call.parent().filter(|around| around.kind() == Kind::Send) {
        call = around;
    }
    is_operator(call)
}

// --- `and` ---

#[derive(Clone, Copy)]
enum Item<'a> {
    Operand(Node<'a>),
    Operator(Span),
}

/// The operands and operators of a node, and of those inside it unless a block is around
/// them, in source order: `collect_and_clauses`.
///
/// In `a and b && c`, both `b && c` and `b` come right after the `and`. RuboCop's order
/// then is that of the system's sort. That is stable up to 16 items, and here always.
fn operands_and_operators<'a>(node: Node<'a>) -> Vec<Item<'a>> {
    let in_block = |and: &Node<'a>| and.ancestors().any(|a| a.kind() == Kind::Block);
    let inner = node.descendants().filter(|n| n.kind() == Kind::And);
    let mut items = Vec::new();
    for and in std::iter::once(node).chain(inner.filter(|and| !in_block(and))) {
        let operator = and.loc(Part::Operator).unwrap_or(and.span());
        items.push((operator.start, Item::Operator(operator)));
        let lhs = and.lhs().filter(|lhs| lhs.kind() != Kind::And);
        for operand in lhs.into_iter().chain(and.rhs()) {
            if !has_and_in_parentheses(operand) {
                items.push((operand.span().start, Item::Operand(operand)));
            }
        }
    }
    items.sort_by_key(|(start, _)| *start);
    items.into_iter().map(|(_, item)| item).collect()
}

/// `(a && b)`, or `c((a && b))`.
fn has_and_in_parentheses(operand: Node<'_>) -> bool {
    operand.each_node().any(|node| {
        node.kind() == Kind::Begin && node.first_child().is_some_and(|n| n.kind() == Kind::And)
    })
}

/// The `a.b` in `(a.b)`.
fn without_parentheses(node: Node<'_>) -> Node<'_> {
    let inner = node
        .first_child()
        .filter(|inner| node.kind() == Kind::Begin && inner.right_sibling().is_none());
    inner.unwrap_or(node)
}

/// The last operand is an `or`, for which the check would no longer hold.
fn ends_in_or(and: Node<'_>) -> bool {
    and.rhs()
        .is_some_and(|rhs| rhs.kind() == Kind::Or || holds_or(rhs))
}

fn holds_or(node: Node<'_>) -> bool {
    let inner = node.first_child().filter(|_| node.kind() == Kind::Begin);
    inner.is_some_and(|inner| inner.kind() == Kind::Or && inner.right_sibling().is_none())
}

// --- calls ---

/// `find_matching_receiver_invocation`: the receiver in `a.b.c` that reads like `a`.
fn receiver_like<'a>(chain: Node<'a>, checked: Node<'_>) -> Option<Node<'a>> {
    let mut receivers = std::iter::successors(chain.receiver(), |node| node.receiver());
    receivers.find(|receiver| is_same_call(*receiver, checked))
}

/// `matching_nodes?`: the same code, where `a.b` and `a&.b` are no different.
fn is_same_call(a: Node<'_>, b: Node<'_>) -> bool {
    if a.same_code(b) {
        return true;
    }
    let is_same_receiver = || match (a.receiver(), b.receiver()) {
        (Some(a), Some(b)) => is_same_call(a, b),
        (a, b) => a.is_none() && b.is_none(),
    };
    let has_same_arguments = || {
        let mut others = b.arguments();
        a.arguments()
            .all(|argument| others.next().is_some_and(|other| argument.same_code(other)))
            && others.next().is_none()
    };
    a.kind().is_call()
        && b.kind().is_call()
        && a.method_name() == b.method_name()
        && is_same_receiver()
        && has_same_arguments()
}

/// How many calls there are from the receiver to the whole chain. Those around a chain that
/// isn't a call, such as one with a block, count as well.
fn chain_length(chain: Node<'_>, receiver: Node<'_>) -> usize {
    let mut length = 0;
    for call in receiver.ancestors().filter(|a| a.kind().is_call()) {
        length += 1;
        if call.same_code(chain) {
            break;
        }
    }
    length
}

/// `unsafe_method?`. For a ternary it only matters that the result isn't negated.
fn is_unsafe_method(node: Node<'_>, call: Node<'_>) -> bool {
    is_negated(call)
        || !node.is_ternary()
            && (call.is_assignment() || !call.is_dot() && !call.is_safe_navigation())
}

fn is_negated(mut call: Node<'_>) -> bool {
    while let Some(around) = call.parent().filter(|around| around.kind() == Kind::Send) {
        call = around;
    }
    call.kind() == Kind::Send && call.is_method("!")
}

/// `method_called?`
fn is_called_on_or_argument(node: Node<'_>) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() == Kind::Send)
}

// --- fixes ---

/// Comments between the parts of the node go before what stays.
fn move_comments<'a>(fixer: &mut Fixer, node: Node<'a>, kept: Node<'a>, cx: &Cx<'a>) {
    if cx.comments().is_empty() {
        return;
    }
    let mut comments = String::new();
    let mut add = |from: u32, to: u32| {
        for comment in (from..to).filter_map(|line| cx.comment_on_line(line)) {
            comments.push_str(cx.text(*comment));
            comments.push('\n');
        }
    };
    let mut line = node.first_line();
    for part in node.children() {
        add(line, part.first_line());
        line = part.last_line();
    }
    add(line, node.last_line());
    if !comments.is_empty() {
        fixer.insert_before(kept, comments);
    }
}

/// Makes the calls around `start` `&.`.
fn add_safe_navigation(fixer: &mut Fixer, start: Node<'_>) {
    for around in start.ancestors() {
        if !around.kind().is_call() && !around.kind().is_any_block() {
            break;
        }
        if around.kind() != Kind::Send || around.is_operator_method() {
            continue;
        }
        if let Some(dot) = around.loc(Part::Dot) {
            fixer.insert_before(dot, "&");
        }
    }
}
