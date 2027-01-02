use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::is_space;
use crate::plugin::{Comment, Cop, CopConfig, CopDef, Cx, Fixer, Interests, Kind, Node, Part};
use crate::plugin::{Slot, Span, Value, WrittenDirective};
use std::borrow::Cow;
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/BlockDelimiters", |config| {
        let styles = [
            ("line_count_based", Style::LineCount),
            ("semantic", Style::Semantic),
            ("braces_for_chaining", Style::BracesForChaining),
            ("always_braces", Style::AlwaysBraces),
        ];
        Ok(BlockDelimiters {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            allowed: AllowedMethods::new(config),
            allowed_patterns: AllowedPatterns::new(config)?,
            with_braces: names(config, "BracesRequiredMethods"),
            functional: names(config, "FunctionalMethods"),
            procedural: names(config, "ProceduralMethods"),
            allows_braces_on_one_line: config.is_on("AllowBracesOnProceduralOneLiners"),
        })
    })
}

fn names(config: &CopConfig, option: &str) -> HashSet<String> {
    let Some(Value::List(names)) = config.get(option) else {
        return HashSet::new();
    };
    let names = names.iter().filter_map(Value::as_str);
    names.map(str::to_owned).collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    LineCount,
    Semantic,
    BracesForChaining,
    AlwaysBraces,
}

struct BlockDelimiters {
    style: Style,
    allowed: AllowedMethods,
    allowed_patterns: AllowedPatterns,
    with_braces: HashSet<String>,
    functional: HashSet<String>,
    procedural: HashSet<String>,
    allows_braces_on_one_line: bool,
}

impl Cop for BlockDelimiters {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        if is_bound_by_delimiters(block) {
            return ignore_node(cx, block);
        }
        if self.is_right(block) || is_part_of_ignored_node(cx, block) {
            return;
        }
        let Some(begin) = block.loc(Part::Begin) else {
            return;
        };
        cx.offense_with_fix(begin, self.message(block), |fixer, cx| {
            correct(fixer, block, cx);
            ignore_node(cx, block);
        });
    }
}

impl BlockDelimiters {
    fn is_right(&self, block: Node<'_>) -> bool {
        let has_braces = block.has_braces();
        let is_multiline = block.is_multiline();
        if !has_braces && !is_multiline && needs_do_end(block) || is_looped_over(block) {
            return true;
        }
        let name = block.method_name().unwrap_or_default();
        if self.allowed.allow(name) || self.allowed_patterns.allow(name) {
            return true;
        }
        if self.with_braces.contains(name) {
            return has_braces;
        }
        match self.style {
            Style::LineCount => is_multiline != has_braces,
            Style::Semantic if has_braces => {
                self.functional.contains(name)
                    || is_value_used(block)
                    || is_value_of_scope(block)
                    || self.allows_braces_on_one_line && !is_multiline
            }
            Style::Semantic => self.procedural.contains(name) || !is_value_used(block),
            Style::BracesForChaining => has_braces == (!is_multiline || block.is_chained()),
            Style::AlwaysBraces => has_braces,
        }
    }

    fn message(&self, block: Node<'_>) -> Cow<'static, str> {
        let name = block.method_name().unwrap_or_default();
        if self.with_braces.contains(name) {
            return format!("Brace delimiters `{{...}}` required for '{name}' method.").into();
        }
        let is_multiline = block.is_multiline();
        let message = match self.style {
            Style::LineCount if is_multiline => "Avoid using `{...}` for multi-line blocks.",
            Style::BracesForChaining if is_multiline && block.is_chained() => {
                "Prefer `{...}` over `do...end` for multi-line chained blocks."
            }
            Style::BracesForChaining if is_multiline => {
                "Prefer `do...end` for multi-line blocks without chaining."
            }
            Style::LineCount | Style::BracesForChaining => {
                "Prefer `{...}` over `do...end` for single-line blocks."
            }
            Style::Semantic if block.has_braces() => {
                "Prefer `do...end` over `{...}` for procedural blocks."
            }
            Style::Semantic => "Prefer `{...}` over `do...end` for functional blocks.",
            Style::AlwaysBraces => "Prefer `{...}` over `do...end` for blocks.",
        };
        message.into()
    }
}

/// In `a b { }` the braces decide which call the block belongs to. `on_send` and
/// `get_blocks`, seen from the block.
fn is_bound_by_delimiters(block: Node<'_>) -> bool {
    let mut argument = block;
    while let Some(parent) = argument.parent() {
        let kind = parent.kind();
        let goes_on = match kind {
            Kind::Send | Kind::Csend | Kind::Super | Kind::Yield => {
                let is_receiver = parent.receiver().is_some_and(|r| r.is(argument));
                if !is_receiver && !parent.is_parenthesized() && leaves_delimiters_alone(parent) {
                    return true;
                }
                kind.is_call()
            }
            Kind::Hash => !parent.has_braces(),
            Kind::Pair => true,
            _ => false,
        };
        if !goes_on {
            return false;
        }
        argument = parent;
    }
    false
}

/// A call without parentheses that isn't `a = b { }` or `a + b { }`.
fn leaves_delimiters_alone(call: Node<'_>) -> bool {
    let has_one_block = || {
        let mut arguments = call.arguments();
        arguments.next().is_some_and(|a| a.kind() == Kind::Block) && arguments.is_empty()
    };
    !call.is_assignment_method() && !(call.is_operator_method() && has_one_block())
}

/// Braces can't have a `rescue` or `ensure` of their own.
fn needs_do_end(block: Node<'_>) -> bool {
    let Some(body) = block.body() else {
        return false;
    };
    match body.kind() {
        Kind::Ensure => true,
        Kind::Rescue => !is_modifier(body),
        _ => false,
    }
}

/// `a rescue b`, or what reads the same to RuboCop.
fn is_modifier(rescue: Node<'_>) -> bool {
    let mut clauses = rescue.resbody_branches();
    let clause = clauses.next().filter(|_| clauses.next().is_none());
    rescue.body().is_some()
        && rescue.else_branch().is_none()
        && clause.is_some_and(|clause| {
            clause.exceptions().is_empty() && clause.exception_variable().is_none()
        })
}

/// `collection_of_for_loop?`
fn is_looped_over(block: Node<'_>) -> bool {
    let parent = block.parent().filter(|parent| parent.kind() == Kind::For);
    let collection = parent.and_then(|parent| parent.place(1));
    collection.is_some_and(|collection| collection.same_code(block))
}

/// `return_value_used?`
fn is_value_used(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| match parent.kind() {
        Kind::Begin => is_value_used(parent),
        kind => kind.is_call() || parent.is_assignment(),
    })
}

/// `return_value_of_scope?`
fn is_value_of_scope(block: Node<'_>) -> bool {
    use Kind::*;
    block.parent().is_some_and(|parent| {
        parent.kind().is_conditional()
            || parent.is_any(&[And, Or, Array, Irange, Erange])
            || matches!(parent.slots().last(), Some(Slot::Node(last)) if last.same_code(block))
    })
}

fn correct<'a>(fixer: &mut Fixer, block: Node<'a>, cx: &Cx<'a>) {
    let (Some(begin), Some(end)) = (block.loc(Part::Begin), block.loc(Part::End)) else {
        return;
    };
    if block.has_braces() {
        if !is_loop_condition(block) {
            replace_braces(fixer, block, begin, end, cx);
        }
        return;
    }
    let call = block.send_node();
    if call.is_none_or(|call| !call.has_arguments() || call.is_parenthesized()) {
        replace_do_end(fixer, block, begin, end, cx);
    }
}

/// A `do` there would start the body of the loop.
fn is_loop_condition(block: Node<'_>) -> bool {
    let mut child = block;
    while let Some(parent) = child
        .parent()
        .filter(|parent| !parent.kind().is_any_block())
    {
        let is_loop = matches!(parent.kind(), Kind::While | Kind::Until);
        if is_loop && parent.condition().is_some_and(|c| c.is(child)) {
            return true;
        }
        child = parent;
    }
    false
}

fn replace_braces(fixer: &mut Fixer, block: Node<'_>, begin: Span, end: Span, cx: &Cx<'_>) {
    for brace in [begin, end] {
        if !cx.source().text()[..brace.start as usize].ends_with(is_space) {
            fixer.insert_before(brace, " ");
        }
    }
    if !has_space_at(begin.end, cx) {
        fixer.insert_after(begin, " ");
    }
    fixer.replace(begin, "do");
    if let Some(&comment) = cx.comment_on_line(cx.line(end.start)) {
        move_comment_before(fixer, comment, block, end, cx);
    }
    fixer.replace(end, "end");
}

fn replace_do_end<'a>(fixer: &mut Fixer, block: Node<'a>, begin: Span, end: Span, cx: &Cx<'a>) {
    if !has_space_at(begin.start + 2, cx) {
        fixer.insert_after(begin, " ");
    }
    fixer.replace(begin, "{");
    fixer.replace(end, "}");
    let has_clauses = |child: Node<'_>| matches!(child.kind(), Kind::Rescue | Kind::Ensure);
    if let Some(body) = block.body()
        && block.children().any(has_clauses)
        && block.is_multiline()
    {
        let heredocs = body
            .each_node()
            .filter_map(|node| node.loc(Part::HeredocEnd));
        let last = heredocs.fold(
            body.span(),
            |last, end| {
                if end.end > last.end { end } else { last }
            },
        );
        fixer.insert_before(body, "begin\n");
        fixer.insert_after(last, "\nend");
    }
}

fn has_space_at(offset: u32, cx: &Cx<'_>) -> bool {
    cx.source().text()[offset as usize..].starts_with(is_space)
}

/// The comment after the closing brace goes on a line of its own above the block.
fn move_comment_before(
    fixer: &mut Fixer,
    comment: Comment,
    block: Node<'_>,
    end: Span,
    cx: &Cx<'_>,
) {
    // `directive_comment?` takes one that is commented out as well.
    if WrittenDirective::each(cx.text(comment)).next().is_some() {
        return;
    }
    let chain = block.parent().filter(|_| block.is_chained());
    let code_end = chain.map_or(end.end, |call| end_of_chain(call).span().end);
    let at = comment.span;
    // There may be code between the block and the comment, or between the comment and
    // the rest of a chain.
    let between = Span::new(code_end.min(at.start), code_end.max(at.start));
    let trimmed = cx.text(between).trim_end_matches(is_space).len() as u32;
    let code = Span::new(between.start, between.start + trimmed);
    let space = Space {
        side: Side::Right,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, at, space));
    let gap = code.at_end().join(at.at_start());
    if !gap.is_empty() && cx.text(gap).chars().all(is_space) {
        fixer.remove(gap);
    }
    fixer.insert_after(code, "\n");
    fixer.insert_before(block, format!("{}\n", cx.text(at)));
}

fn end_of_chain(node: Node<'_>) -> Node<'_> {
    if let Some(block) = node.block_node() {
        return end_of_chain(block);
    }
    match node.parent().filter(|_| node.is_chained()) {
        Some(parent) => end_of_chain(parent),
        None => node,
    }
}
