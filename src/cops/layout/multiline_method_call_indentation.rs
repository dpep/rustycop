use crate::cops::support::alignment::Alignment;
use crate::cops::support::check_assignment::extract_rhs;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::multiline_expression_indentation::{
    argument_in_method_call, correct_indentation, indentation, indented_expression, is_grouped,
    is_in_parentheses, is_inside_argument_list, keyword_with_special_indentation, left_hand_side,
    operation_description, part_of_assignment_rhs, refuse_width_if_aligned,
};
use crate::cops::support::util::{begins_its_line, has_call_on_one_line, same_line};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

const NAME: &str = "Layout/MultilineMethodCallIndentation";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        refuse_width_if_aligned(NAME, config)?;
        let styles = [
            ("aligned", Style::Aligned),
            ("indented", Style::Indented),
            ("indented_relative_to_receiver", Style::RelativeToReceiver),
        ];
        Ok(MultilineMethodCallIndentation {
            alignment: Alignment::new(config),
            style: EnforcedStyle::new(config, &styles)?,
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Aligned,
    Indented,
    RelativeToReceiver,
}

struct MultilineMethodCallIndentation {
    alignment: Alignment,
    style: EnforcedStyle<Style>,
}

/// Where the last pair seen with a chain on a hash would have its value. RuboCop keeps
/// it, and counts from there in all later messages of the file.
#[derive(Default)]
struct PairColumn(Option<i64>);

/// RuboCop raises an error at this code, so it reports nothing.
struct Crash;

/// Where a dot or method name belongs.
struct Target {
    column: i64,
    /// What it lines up with, or is indented from.
    base: Option<Span>,
}

impl Cop for MultilineMethodCallIndentation {
    fn interests(&self) -> Interests {
        Interests::new().multiline().every_call()
    }

    fn on_node<'a>(&self, call: Node<'a>, cx: &mut Cx<'a>) {
        let Some((receiver, name)) = parts(call, cx) else {
            return;
        };
        if !begins_its_line(cx, name) {
            return self.style.correct_style_detected(cx);
        }
        let Ok(target) = self.target(call, receiver, name, cx) else {
            return;
        };
        let column = i64::from(cx.column(name.start));
        match target.filter(|target| target.column != column) {
            Some(target) => self.report(call, receiver, name, &target, cx),
            None => self.style.correct_style_detected(cx),
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        if has_call_on_one_line(cx, |call| parts(call, cx).is_some()) {
            self.style.correct_style_detected(cx);
        }
    }
}

/// The receiver, and the name with its dot.
fn parts<'a>(call: Node<'a>, cx: &Cx<'a>) -> Option<(Node<'a>, Span)> {
    let (dot, receiver) = (call.loc(Part::Dot)?, call.receiver()?);
    let is_index = call.is_method("[]");
    name_with_dot(call, dot, cx)
        .filter(|_| !is_index)
        .map(|name| (receiver, name))
}

impl MultilineMethodCallIndentation {
    fn report<'a>(
        &self,
        call: Node<'a>,
        receiver: Node<'a>,
        name: Span,
        target: &Target,
        cx: &mut Cx<'a>,
    ) {
        let message = self.message(call, receiver, name, target.base, cx);
        let by = target.column - i64::from(cx.column(name.start));
        cx.offense_with_fix(name, message, |fixer, cx| {
            self.correct(fixer, call, name, by, cx);
            cx.no_acceptable_style();
        });
    }

    fn message(
        &self,
        call: Node<'_>,
        receiver: Node<'_>,
        name: Span,
        base: Option<Span>,
        cx: &mut Cx<'_>,
    ) -> String {
        if let Some(base) = base {
            let line = cx.line(base.start);
            let base = cx.text(base).split('\n').next().unwrap_or_default();
            let name = cx.text(name);
            if self.style.chosen() == Style::Aligned {
                return format!("Align `{name}` with `{base}` on line {line}.");
            }
            let width = self.alignment.width;
            return format!("Indent `{name}` {width} spaces more than `{base}` on line {line}.");
        }
        let column = i64::from(cx.column(name.start));
        let (used, expected) = match cx.state::<PairColumn>().0 {
            Some(pair) => (column - pair, self.alignment.width),
            None => (
                column - indentation(left_hand_side(receiver), cx),
                correct_indentation(call, self.alignment),
            ),
        };
        let what = operation_description(call, name);
        format!("Use {expected} (not {used}) spaces for indenting {what} spanning multiple lines.")
    }

    fn correct<'a>(&self, fixer: &mut Fixer, call: Node<'a>, name: Span, by: i64, cx: &mut Cx<'a>) {
        let Some(block) = call.block_node() else {
            return self.alignment.shift_span(fixer, name, by, cx);
        };
        let first = cx.line(name.start);
        let body = block
            .body()
            .map(|body| body.first_line()..=body.last_line());
        let end = block.loc(Part::End).map(|end| cx.line(end.start));
        let end = end.filter(|end| body.as_ref().is_none_or(|body| !body.contains(end)));
        let others = body.into_iter().flatten().chain(end);
        let lines = std::iter::once(first).chain(others.filter(|&line| line != first));
        self.alignment.shift_lines(fixer, lines, by, cx);
    }

    /// `None` if it may be anywhere.
    fn target<'a>(
        &self,
        call: Node<'a>,
        receiver: Node<'a>,
        name: Span,
        cx: &mut Cx<'a>,
    ) -> Result<Option<Target>, Crash> {
        let style = self.style.chosen();
        let pair = pair_around(call);
        if let Some(pair) = pair {
            if style == Style::Aligned {
                return Ok(target_in_pair(call, receiver, name, pair, cx));
            }
            if style == Style::Indented && base_receiver(call).kind() == Kind::Hash {
                let column = i64::from(cx.column(pair.span().start)) + self.alignment.width;
                cx.state::<PairColumn>().0 = Some(column);
                return Ok(Some(Target {
                    column: column + self.alignment.width,
                    base: None,
                }));
            }
        }
        let is_free = match pair {
            Some(pair) => is_inside_multiline_chain(pair, cx),
            None => is_in_parentheses(call),
        };
        if is_free {
            return Ok(None);
        }
        let base = match style {
            Style::Aligned => match semantic_base(call, receiver, name, cx)? {
                None => syntactic_base(call, receiver, name),
                base => base,
            },
            Style::Indented => None,
            Style::RelativeToReceiver => Some(receiver_base(call, receiver, cx)?),
        };
        let column = match base {
            Some(base) => i64::from(cx.column(base.start)) + self.extra_indentation(call),
            None => {
                let lhs = left_hand_side(receiver);
                indentation(lhs, cx) + correct_indentation(call, self.alignment)
            }
        };
        Ok(Some(Target { column, base }))
    }

    fn extra_indentation(&self, call: Node<'_>) -> i64 {
        if self.style.chosen() != Style::RelativeToReceiver {
            return 0;
        }
        let parent = call.parent();
        let parent = match parent {
            Some(block) if block.kind().is_any_block() => block.parent(),
            parent => parent,
        };
        let operator = match parent.map(Node::kind) {
            Some(Kind::Splat) => 1,
            Some(Kind::Kwsplat) => 2,
            _ => 0,
        };
        self.alignment.width - operator
    }
}

/// `right_hand_side`: the method's name, and the dot if it is on the same line.
fn name_with_dot(call: Node<'_>, dot: Span, cx: &Cx<'_>) -> Option<Span> {
    let is_same_line = |name: Span| !cx.text(Span::new(dot.end, name.start)).contains('\n');
    match call.loc(Part::Selector) {
        Some(name) if !call.is_double_colon() && is_same_line(name) => Some(dot.to(name)),
        Some(name) => Some(name),
        None if call.is_implicit_call() => Some(dot.to(call.loc(Part::Begin)?)),
        None => None,
    }
}

fn dot_with_name(call: Node<'_>) -> Option<Span> {
    let name = call.loc(Part::Selector).or(call.loc(Part::Begin))?;
    Some(call.loc(Part::Dot)?.join(name))
}

fn starts_with_dot(name: Span, cx: &Cx<'_>) -> bool {
    cx.text(name).starts_with(['.', '&'])
}

/// `find_base_receiver`: what the chain starts with.
fn base_receiver(node: Node<'_>) -> Node<'_> {
    let mut base = node;
    while let Some(receiver) = base.receiver() {
        base = receiver;
    }
    base
}

/// `first_call_has_a_dot`
fn first_call_with_dot(call: Node<'_>) -> Option<Node<'_>> {
    let mut above = base_receiver(call).ancestors();
    above.find(|node| node.loc(Part::Dot).is_some())
}

fn call_of_block(node: Node<'_>) -> Node<'_> {
    node.send_node().unwrap_or(node)
}

/// A hash's pair whose value has the call in it, as far as the code is not laid out on
/// its own there.
fn pair_around(call: Node<'_>) -> Option<Node<'_>> {
    use Kind::*;
    let mut child = call;
    for ancestor in call.ancestors() {
        let is_body = match ancestor.kind() {
            Pair => return Some(ancestor),
            Kwbegin | While | Until | For => true,
            If => !ancestor.is_ternary(),
            kind if kind.is_any_block() => !ancestor.send_node().is_some_and(|s| s.is(child)),
            _ => false,
        };
        if is_body || is_grouped(ancestor) || is_inside_argument_list(call, ancestor) {
            return None;
        }
        child = ancestor;
    }
    None
}

/// The hash is an argument of a call that isn't on the line its receiver starts on.
fn is_inside_multiline_chain(pair: Node<'_>, cx: &Cx<'_>) -> bool {
    let Some(hash) = pair.parent() else {
        return false;
    };
    let outer = hash.parent().filter(|outer| {
        outer.kind().is_call()
            && outer.loc(Part::Dot).is_some()
            && !outer.receiver().is_some_and(|r| r.same_code(hash))
    });
    outer.is_some_and(|outer| {
        let on_line = |name: Span| outer.receiver().is_some_and(|r| same_line(cx, name, r));
        !outer.loc(Part::Selector).is_some_and(on_line)
    })
}

/// `check_hash_pair_indentation`
fn target_in_pair<'a>(
    call: Node<'a>,
    receiver: Node<'a>,
    name: Span,
    pair: Node<'a>,
    cx: &Cx<'a>,
) -> Option<Target> {
    let first = first_call_with_dot(call)?;
    let on_hash = base_receiver(receiver).kind() == Kind::Hash;
    let base = dot_with_name(first).filter(|_| on_hash);
    if base.is_none() && is_inside_multiline_chain(pair, cx) {
        return None;
    }
    let base = base.or_else(|| first_dot_base(call, first, name, cx));
    let base = base.unwrap_or(left_hand_side(receiver).span());

    // `aligned_with_first_line_dot?`
    let dot = first.loc(Part::Dot)?;
    if starts_with_dot(name, cx)
        && !first.same_code(receiver)
        && cx.line(dot.start) == call.first_line()
        && cx.column(dot.start) == cx.column(name.start)
    {
        return None;
    }
    Some(Target {
        column: cx.column(base.start).into(),
        base: Some(base),
    })
}

/// `first_dot_alignment_base`
fn first_dot_base(call: Node<'_>, first: Node<'_>, name: Span, cx: &Cx<'_>) -> Option<Span> {
    if !starts_with_dot(name, cx) || first.is(call) {
        return None;
    }
    let block = first
        .block_node()
        .filter(|block| !block.is_single_line_block());
    let after_block = block.and_then(Node::parent).filter(|after| {
        after.kind().is_call() && after.loc(Part::Dot).is_some() && !after.is(call)
    });
    if let Some(after) = after_block {
        return dot_with_name(after);
    }
    let dot = first.loc(Part::Dot)?;
    dot_with_name(first).filter(|_| first.receiver().is_some_and(|r| same_line(cx, dot, r)))
}

/// The value or operand that the chain is, or is part of.
fn syntactic_base(call: Node<'_>, receiver: Node<'_>, name: Span) -> Option<Span> {
    // a if b
    //      .c
    if let Some(keyword) = keyword_with_special_indentation(call) {
        return indented_expression(keyword).map(Node::span);
    }
    // a = b
    //     .c
    if let Some(assignment) = part_of_assignment_rhs(call, name) {
        return extract_rhs(assignment).map(Node::span);
    }
    // a + b
    //     .c
    let mut operands = receiver.ancestors().filter_map(|operation| {
        let is_operation = operation.kind() == Kind::Send && operation.is_operator_method();
        operation.first_argument().filter(|_| is_operation)
    });
    let operand = operands.find(|operand| operand.span().contains(receiver.span()));
    operand.map(Node::span)
}

/// Another dot of the chain.
///
/// ```ruby
/// a.b
///  .c
/// ```
fn semantic_base(
    call: Node<'_>,
    receiver: Node<'_>,
    name: Span,
    cx: &Cx<'_>,
) -> Result<Option<Span>, Crash> {
    if !starts_with_dot(name, cx) || argument_in_method_call(call, true).is_some() {
        return Ok(None);
    }
    let above = match dot_right_above(call, cx) {
        None => block_chain_call(call, receiver, cx)?,
        above => above,
    };
    let base = above.or_else(|| first_call_to_align_with(call, cx));
    Ok(base
        .and_then(|base| base.loc(Part::Dot).zip(base.loc(Part::Selector)))
        .map(|(dot, name)| dot.join(name)))
}

fn dot_right_above<'a>(call: Node<'a>, cx: &Cx<'a>) -> Option<Node<'a>> {
    let own = call.loc(Part::Dot)?;
    let (line, column) = (cx.line(own.start), cx.column(own.start));
    call.ancestors().find(|ancestor| {
        let is_above = |dot: Span| cx.line(dot.start) + 1 == line && cx.column(dot.start) == column;
        ancestor.loc(Part::Dot).is_some_and(is_above)
    })
}

/// `find_multiline_block_chain_node`
fn block_chain_call<'a>(
    call: Node<'a>,
    receiver: Node<'a>,
    cx: &Cx<'a>,
) -> Result<Option<Node<'a>>, Crash> {
    if receiver.is_single_line_block() {
        return leftmost_call_on_line(receiver, cx).map(Some);
    }
    let Some(block) = call.block_node() else {
        let inner = call.descendants().find(|node| node.kind().is_any_block());
        let inner = inner.filter(|block| !block.is_single_line_block());
        return Ok(inner.and_then(|block| {
            let is_call = receiver.kind().is_call();
            if is_call {
                Some(receiver)
            } else {
                block.parent()
            }
        }));
    };
    let parts = receiver.loc(Part::Dot).zip(receiver.receiver());
    let Some((dot, before)) = parts.filter(|_| receiver.kind().is_call()) else {
        return Ok(None);
    };
    let continues = before.kind() == Kind::Begin && block.is_single_line_block()
        || cx.line(dot.start) > before.last_line();
    Ok(continues.then_some(receiver))
}

fn leftmost_call_on_line<'a>(block: Node<'a>, cx: &Cx<'a>) -> Result<Node<'a>, Crash> {
    let mut current = call_of_block(block);
    while let Some(before) = current.receiver().map(call_of_block)
        && before.kind().is_call()
        && let Some(dot) = before.loc(Part::Dot)
    {
        let own = current.loc(Part::Dot).ok_or(Crash)?;
        if !same_line(cx, own, dot) {
            break;
        }
        current = before;
    }
    Ok(current)
}

/// `first_call_alignment_node`
fn first_call_to_align_with<'a>(call: Node<'a>, cx: &Cx<'a>) -> Option<Node<'a>> {
    let first = first_call_with_dot(call)?;
    let dot = first.loc(Part::Dot)?;
    let base = base_receiver(first);
    if is_on_last_line(dot, base, Kind::Array, cx) {
        return Some(first);
    }
    let fits =
        cx.line(dot.start) == first.first_line() && !is_on_last_line(dot, base, Kind::Begin, cx);
    fits.then_some(first)
}

/// `method_on_receiver_last_line?`
fn is_on_last_line(dot: Span, base: Node<'_>, kind: Kind, cx: &Cx<'_>) -> bool {
    base.kind() == kind && cx.line(dot.start) == base.last_line()
}

/// What `indented_relative_to_receiver` indents from.
///
/// ```ruby
/// a
///   .b
///   .c
/// ```
fn receiver_base<'a>(call: Node<'a>, receiver: Node<'a>, cx: &Cx<'a>) -> Result<Span, Crash> {
    let mut link = call_of_block(receiver);
    while link.kind().is_call() {
        let Some(before) = link.receiver().map(call_of_block) else {
            break;
        };
        let is_first = match before.kind() {
            Kind::Hash => true,
            Kind::Begin => {
                let dot = link.loc(Part::Dot);
                dot.is_some_and(|dot| is_on_last_line(dot, before, Kind::Begin, cx))
            }
            _ => false,
        };
        if is_first {
            return dot_with_name(link).ok_or(Crash);
        }
        link = before;
    }
    let first = first_call_with_dot(call).and_then(Node::receiver);
    first.map(Node::span).ok_or(Crash)
}
