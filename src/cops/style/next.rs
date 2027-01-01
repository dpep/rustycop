//! Adapted from RuboCop's `style/next.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::lines::line_start;
use crate::cops::support::min_body_length::MinBodyLength;
use crate::cops::support::range_help::offset_by;
use crate::cops::support::source_lines::is_blank;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Slot, Span};
use std::collections::HashMap;

/// `enumerator_method?`, with those that start with `each_`.
const ENUMERATORS: [&str; 20] = [
    "collect",
    "collect_concat",
    "detect",
    "downto",
    "each",
    "find",
    "find_all",
    "find_index",
    "inject",
    "loop",
    "map!",
    "map",
    "reduce",
    "reject",
    "reject!",
    "reverse_each",
    "select",
    "select!",
    "times",
    "upto",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Next", |config| {
        let styles = [("skip_modifier_ifs", true), ("always", false)];
        Ok(Next {
            skips_modifiers: EnforcedStyle::new(config, &styles)?.chosen(),
            min_body_length: MinBodyLength::new(config)?,
            allows_consecutive: config.is_on("AllowConsecutiveConditionals"),
        })
    })
}

struct Next {
    skips_modifiers: bool,
    min_body_length: MinBodyLength,
    allows_consecutive: bool,
}

/// By how much corrections have moved each line to the left.
#[derive(Default)]
struct Moved(HashMap<u32, i64>);

impl Cop for Next {
    fn interests(&self) -> Interests {
        let interests = Interests::new().kinds(Kind::ANY_BLOCK);
        interests.kinds(&[Kind::While, Kind::Until, Kind::For])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body() else {
            return;
        };
        let last = match body.kind() {
            Kind::Begin => body.children().last(),
            _ => Some(body),
        };
        let Some(last) = last else {
            return;
        };
        if last.kind() != Kind::If
            || node.kind().is_any_block() && !node.send_node().is_some_and(is_enumerator)
            || !self.is_simple(last, cx)
        {
            return;
        }
        // RuboCop takes an `if` that is all there is in an `unless` instead.
        let condition = match body.slots().last() {
            Some(Slot::Node(last)) if last.kind() == Kind::If => last,
            _ => body,
        };
        if self.allows_consecutive && follows_conditional(condition) {
            return;
        }
        let Some(test) = condition.condition() else {
            return;
        };
        if condition.is_ternary() {
            cx.hand_over("RuboCop's correction fails on a ternary");
            return;
        }
        let at = condition.span().at_start().join(test.span());
        cx.offense_with_fix(at, "Use `next` to skip iteration.", |fixer, cx| {
            let keyword = condition.inverse_keyword();
            let next = format!("next {keyword} {}", test.source());
            if condition.is_modifier_form() {
                correct_modifier(fixer, condition, &next, cx);
            } else {
                correct_block(fixer, condition, test, &next, cx);
            }
        });
    }
}

impl Next {
    /// `simple_if_without_break?`
    fn is_simple(&self, node: Node<'_>, cx: &Cx<'_>) -> bool {
        if node.is_ternary() || node.has_else() {
            return false;
        }
        let has_else = |child: Node<'_>| child.kind() == Kind::If && child.has_else();
        let is_allowed = match node.is_modifier_form() {
            true => self.skips_modifiers,
            false => !self.min_body_length.is_met(cx, node),
        };
        let leaves = |branch: Node<'_>| branch.is_any(&[Kind::Break, Kind::Return]);
        !is_allowed && !node.children().any(has_else) && !node.if_branch().is_some_and(leaves)
    }
}

fn is_enumerator(call: Node<'_>) -> bool {
    let name = call.method_name().filter(|_| call.kind().is_call());
    name.is_some_and(|name| name.starts_with("each_") || ENUMERATORS.contains(&name))
}

fn follows_conditional(node: Node<'_>) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() == Kind::Begin)
        && node
            .left_sibling()
            .is_some_and(|before| before.kind() == Kind::If)
}

fn correct_modifier(fixer: &mut Fixer, node: Node<'_>, next: &str, cx: &Cx<'_>) {
    let Some(body) = node.if_branch().or_else(|| node.else_branch()) else {
        return;
    };
    let indent = " ".repeat(cx.column(node.span().start) as usize);
    fixer.insert_before(node, format!("{next}\n{indent}"));
    fixer.remove(Span::new(body.span().end, node.span().end));
}

fn correct_block<'a>(
    fixer: &mut Fixer,
    node: Node<'a>,
    test: Node<'a>,
    next: &str,
    cx: &mut Cx<'a>,
) {
    let Some(end) = node.loc(Part::End) else {
        return;
    };
    fixer.insert_before(node, next);
    let head = node.loc(Part::Begin).unwrap_or(test.span()).end;
    fixer.remove(Span::new(node.span().start, head));
    fixer.remove(around_end(end, cx));

    let lines = cx.line(node.span().start) + 1..cx.line(end.start);
    let strings: Vec<Span> = node.each_node().filter_map(string_contents).collect();
    let is_in_string = |start: u32| strings.iter().any(|at| (at.start..at.end).contains(&start));
    let lines = lines.filter(|&line| {
        let at = cx.source().line_span(line);
        !is_in_string(at.start) && !is_blank(cx.text(at))
    });
    let lines: Vec<u32> = lines.collect();
    let indent = |line: u32| {
        let text = cx.line_text(line);
        text.chars().take_while(|&c| is_space(c)).count() as i64
    };
    let Some(actual) = lines.iter().map(|&line| indent(line)).min() else {
        return;
    };
    let delta = actual - indent(test.first_line());
    for line in lines {
        let moved = cx.state::<Moved>().0.entry(line).or_default();
        *moved += delta;
        if *moved > 0 {
            let moved = *moved;
            let start = cx.source().line_span(line).start;
            fixer.remove(Span::new(start, offset_by(cx, start, moved)));
        }
    }
}

/// `end_range`: the `end` and what is before it, with the newline if the line ends there.
fn around_end(end: Span, cx: &Cx<'_>) -> Span {
    let start = line_start(cx, end.start);
    let rest = &cx.source().text()[end.end as usize..];
    let rest = rest.split('\n').next().unwrap_or_default();
    let takes_newline = rest.chars().all(is_space);
    Span::new(start - u32::from(takes_newline), end.end)
}

/// `string_content_range`
fn string_contents(node: Node<'_>) -> Option<Span> {
    if !node.is_any(&[Kind::Str, Kind::Dstr, Kind::Xstr]) {
        return None;
    }
    node.loc(Part::HeredocBody).or_else(|| {
        let (begin, end) = (node.loc(Part::Begin)?, node.loc(Part::End)?);
        Some(Span::new(begin.end, end.start))
    })
}
