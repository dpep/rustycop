//! Adapted from RuboCop's `style/redundant_begin.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{
    Side, Space, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::source_lines::is_blank;
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantBegin", |config| {
        let parens = config.for_cop("Layout/SpaceInsideParens");
        let has_space = parens
            .get("EnforcedStyle")
            .and_then(Value::as_str)
            .is_some_and(|style| matches!(style, "space" | "compact"));
        let line_length = config.for_cop("Layout/LineLength");
        let has_max = line_length.is_on("Max") && config.is_enabled("Layout/LineLength");
        Ok(RedundantBegin {
            max_length: has_max.then(|| line_length.limit("Max")).transpose()?,
            parentheses_width: if has_space && config.is_enabled("Layout/SpaceInsideParens") {
                4
            } else {
                2
            },
            wraps_memoization: config.is_enabled("Style/MultilineMemoization"),
            blocks_can_rescue: config.target_ruby() >= (2, 5),
        })
    })
}

struct RedundantBegin {
    max_length: Option<i64>,
    parentheses_width: i64,
    /// `Style/MultilineMemoization` wants a `begin`.
    wraps_memoization: bool,
    blocks_can_rescue: bool,
}

impl Cop for RedundantBegin {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Kwbegin])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !self.is_body(node) && !self.is_last_redundant(node, cx) {
            return;
        }
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        let ends_after_space = before_end(end, cx).start == end_of_statements(node, begin);
        if !ends_after_space && has_code_after_end(node, end, cx) {
            return;
        }
        cx.offense_with_fix(begin, "Redundant `begin` block detected.", |fixer, cx| {
            let first = node.first_child();
            let value_of = node.parent().filter(|parent| {
                use Kind::*;
                parent.is_assignment() || parent.is_any(&[Return, Next, Break, Optarg, Kwoptarg])
            });
            if let (Some(parent), Some(first)) = (value_of, first) {
                replace_with_statement(fixer, begin, first, parent, cx);
            } else if node.parent().is_some_and(Node::is_endless) {
                fixer.remove(with_surrounding_space(cx, begin, Space::default()));
            } else {
                fixer.remove(begin);
            }
            remove_end(fixer, node, end, cx);
        });
    }
}

impl RedundantBegin {
    /// The code around it can have a `rescue` of its own, or this has none.
    fn is_body(&self, node: Node<'_>) -> bool {
        use Kind::*;
        let Some(parent) = node.parent() else {
            return false;
        };
        let has_rescue = || node.rescue_node().is_some() || node.ensure_node().is_some();
        let is_condition = || parent.condition().is_some_and(|c| c.is(node));
        let is_body = || parent.body().is_some_and(|body| body.is(node));
        match parent.kind() {
            Def | Defs => is_body() && !parent.is_endless(),
            If => {
                !parent.is_modifier_form()
                    && !is_condition()
                    && !has_rescue()
                    && !is_needed_in_ternary(node, parent)
            }
            Case | CaseMatch => !is_condition() && !has_rescue(),
            When | InPattern => is_body() && !has_rescue(),
            While | Until => is_body() && !has_rescue(),
            Block | Numblock | Itblock => {
                self.blocks_can_rescue
                    && is_body()
                    && !parent.has_braces()
                    && !parent.send_node().is_some_and(Node::is_lambda_literal)
            }
            _ => false,
        }
    }

    /// RuboCop reports the last of those inside a `begin`, itself included.
    fn is_last_redundant(&self, node: Node<'_>, cx: &Cx<'_>) -> bool {
        let mut inner = node.descendants().filter(|n| n.kind() == Kind::Kwbegin);
        self.is_redundant(node, cx) && !inner.any(|inner| self.is_redundant(inner, cx))
    }

    /// The opposite of `allowable_kwbegin?`.
    fn is_redundant(&self, node: Node<'_>, cx: &Cx<'_>) -> bool {
        let Some(first) = node.first_child() else {
            return false;
        };
        let is_alone = first.right_sibling().is_none();
        if first.is_any(&[Kind::Rescue, Kind::Ensure]) {
            return false;
        }
        let Some(parent) = node.parent() else {
            return true;
        };
        use Kind::*;
        is_alone
            && !parent.is_any(&[WhilePost, UntilPost, Send, And, Or])
            && !is_needed_in_ternary(node, parent)
            && !(parent.is_assignment() && self.is_needed_as_value(node, first, parent, cx))
    }

    /// Joined with the assignment, its only statement would be too long or need
    /// parentheses.
    fn is_needed_as_value(
        &self,
        node: Node<'_>,
        statement: Node<'_>,
        parent: Node<'_>,
        cx: &Cx<'_>,
    ) -> bool {
        let needs_parentheses = binds_loosely(statement);
        if statement.is_multiline() {
            return parent.kind() == Kind::OrAsgn && self.wraps_memoization && needs_parentheses;
        }
        self.max_length.is_some_and(|max| {
            let mut length = statement.source().chars().count() as i64;
            if needs_parentheses {
                length += self.parentheses_width;
            }
            i64::from(cx.column(node.span().start)) + length > max
        })
    }
}

/// `ternary_operand_requiring_begin?`
fn is_needed_in_ternary(node: Node<'_>, parent: Node<'_>) -> bool {
    let first = node.first_child();
    parent.is_ternary()
        && !first.is_some_and(|first| first.right_sibling().is_none() && !binds_loosely(first))
}

/// `low_precedence_statement?`
fn binds_loosely(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        If | While | Until => node.is_modifier_form(),
        Send => node.is_prefix_not(),
        _ => node.is_semantic_operator(),
    }
}

// --- the `end` ---

/// The `end` and the space before it.
fn before_end(end: Span, cx: &Cx<'_>) -> Span {
    let left = Space {
        side: Side::Left,
        ..Space::default()
    };
    with_surrounding_space(cx, end, left)
}

fn end_of_statements(node: Node<'_>, begin: Span) -> u32 {
    let last = node.children().last();
    last.map_or(begin.end, |last| last.span().end)
}

/// For `begin`, several lines, and `end if a`: the ` if a`, which goes with the statement.
fn modifier_after(node: Node<'_>) -> Option<Span> {
    let parent = node.parent().filter(|parent| parent.kind() == Kind::If)?;
    let (keyword, condition) = (parent.loc(Part::Keyword)?, parent.condition()?);
    let goes_along = parent.is_modifier_form() && !condition.is(node) && node.is_multiline();
    goes_along.then(|| keyword.to(condition.span()))
}

/// `closing_range`
fn closing(node: Node<'_>, end: Span) -> Span {
    modifier_after(node).map_or(end, |modifier| end.to(modifier))
}

fn rest_of_line<'a>(at: Span, cx: &Cx<'a>) -> &'a str {
    let line = cx.source().line_span(cx.line(at.end));
    cx.text(Span::new(at.end, line.end))
}

/// `code_after_end_on_its_own_line?`
fn has_code_after_end(node: Node<'_>, end: Span, cx: &Cx<'_>) -> bool {
    if !begins_its_line(cx, end) {
        return false;
    }
    let rest = rest_of_line(closing(node, end), cx);
    !is_blank(rest) && !rest.trim_start_matches(is_space).starts_with('#')
}

fn remove_end<'a>(fixer: &mut Fixer, node: Node<'a>, end: Span, cx: &Cx<'a>) {
    let (Some(modifier), Some(first)) = (modifier_after(node), node.first_child()) else {
        fixer.remove(if has_code_after_end(node, end, cx) {
            before_end(end, cx)
        } else {
            end
        });
        return;
    };
    fixer.insert_after(first, format!(" {}", cx.text(modifier)));
    let closing = closing(node, end);
    let begin = node.loc(Part::Begin).unwrap_or(node.span());
    fixer.remove(
        if before_end(end, cx).start == end_of_statements(node, begin) {
            before_end(end, cx).to(closing)
        } else if is_blank(rest_of_line(closing, cx)) {
            by_whole_lines_with_newline(cx, closing)
        } else {
            let right = Space {
                side: Side::Right,
                newlines: false,
                ..Space::default()
            };
            with_surrounding_space(cx, closing, right)
        },
    );
}

// --- the value of an assignment, a default or a `return` ---

/// The statement takes the place of the `begin`, and comments before it move to the front.
fn replace_with_statement<'a>(
    fixer: &mut Fixer,
    begin: Span,
    statement: Node<'a>,
    parent: Node<'a>,
    cx: &Cx<'a>,
) {
    let code = statement.source();
    if needs_parentheses(statement, parent) {
        fixer.replace(begin, format!("({code})"));
    } else {
        fixer.replace(begin, code);
    }
    fixer.remove(Span::new(begin.end, statement.span().end));
    let between = cx.text(Span::new(begin.end, statement.span().start));
    if !is_blank(between) {
        fixer.insert_before(parent, between);
    }
}

/// `parentheses_required?`
fn needs_parentheses(statement: Node<'_>, parent: Node<'_>) -> bool {
    if binds_loosely(statement) {
        return true;
    }
    let call = statement.send_node().unwrap_or(statement);
    if call.kind() == Kind::Defined || !call.is_command_call() {
        return false;
    }
    if !parent.is_assignment() {
        return parent.is_any(&[Kind::Optarg, Kind::Kwoptarg]);
    }
    let mut assignment = parent;
    while let Some(around) = assignment.parent().filter(|around| around.is_assignment()) {
        assignment = around;
    }
    !is_statement(assignment)
}

/// `statement_position?`
fn is_statement(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    match parent.kind() {
        Begin | Kwbegin | Block | Numblock | Itblock | Def | Defs | Class | Module | Sclass
        | Rescue | Resbody | Ensure => true,
        When | InPattern | For => parent.body().is_some_and(|body| body.is(node)),
        If if parent.is_ternary() => false,
        If | While | Until | Case | CaseMatch => !parent.condition().is_some_and(|c| c.is(node)),
        _ => false,
    }
}
