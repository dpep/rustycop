//! Whether a closing bracket is on the line of the last element: RuboCop's
//! `MultilineLiteralBraceLayout` and `MultilineLiteralBraceCorrector`.

use super::configurable_enforced_style::EnforcedStyle;
use super::directive_comment::is_disabled_in;
use super::lines::next_line;
use super::range_help::{Side, Space, by_whole_lines, with_surrounding_space};
use super::util::{begins_its_line, same_line};
use crate::plugin::{ConfigError, CopConfig, Cx, Fixer, Kind, Node, Part, Span};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Symmetrical,
    NewLine,
    SameLine,
}

#[derive(Debug)]
pub struct BraceMessages {
    pub same_line: &'static str,
    pub new_line: &'static str,
    pub always_new_line: &'static str,
    pub always_same_line: &'static str,
}

#[derive(Debug)]
pub struct BraceLayout {
    style: Style,
    messages: BraceMessages,
    /// `Lint/HeredocMethodCallPosition` is on.
    moves_heredoc_calls: bool,
}

impl BraceLayout {
    /// # Errors
    /// On a style that isn't one of the three.
    pub fn new(config: &CopConfig, messages: BraceMessages) -> Result<Self, ConfigError> {
        let styles = [
            ("symmetrical", Style::Symmetrical),
            ("new_line", Style::NewLine),
            ("same_line", Style::SameLine),
        ];
        Ok(Self {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            messages,
            moves_heredoc_calls: config.is_enabled("Lint/HeredocMethodCallPosition"),
        })
    }

    /// `check_brace_layout`, of a literal or the arguments of a call.
    pub fn check<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        if next_line(cx, begin.start).is_none_or(|next| next > end.start) {
            return;
        }
        let first = if node.kind().is_call() {
            node.first_argument()
        } else {
            node.first_child()
        };
        let Some((first, last)) = first.zip(node.children().last()) else {
            return;
        };
        let end_line = cx.line(end.start);
        let closes_on_line = end_line == last.last_line();
        let message = match self.style {
            Style::Symmetrical => match (same_line(cx, begin, first), closes_on_line) {
                (true, false) => self.messages.same_line,
                (false, true) => self.messages.new_line,
                _ => return,
            },
            Style::NewLine if closes_on_line => self.messages.always_new_line,
            Style::SameLine if !closes_on_line => self.messages.always_same_line,
            _ => return,
        };
        if self.is_held_by_heredoc(node, last, end_line, cx) {
            return;
        }
        let correction = match closes_on_line {
            true => Correction::Down,
            false => match Correction::up(node, last, end, cx) {
                Some(correction) => correction,
                None => {
                    // RuboCop raises an error, but not where it doesn't correct.
                    if is_disabled_in(end, "Layout/MultilineMethodCallBraceLayout", cx) {
                        cx.offense(end, message);
                    }
                    return;
                }
            },
        };
        cx.offense_with_fix(end, message, |fixer, cx| correction.make(fixer, end, cx));
    }

    /// Moving the bracket would make the code invalid.
    fn is_held_by_heredoc(
        &self,
        node: Node<'_>,
        last: Node<'_>,
        end_line: u32,
        cx: &Cx<'_>,
    ) -> bool {
        let mut heredocs = node.heredocs().peekable();
        if heredocs.peek().is_none() {
            return false;
        }
        let last_line = last.last_line();
        let end_of = |heredoc: Node<'_>| heredoc.loc(Part::HeredocEnd);
        let is_in_last = |heredoc: Node<'_>| heredoc.is(last) || last.contains(heredoc);
        let ends_below = |heredoc: Node<'_>| {
            is_in_last(heredoc)
                && end_of(heredoc).is_some_and(|end| cx.line(end.start) >= last_line)
        };
        // `<<~A.b` with more of the call below the heredoc's body.
        let has_call_below = |heredoc: Node<'_>| {
            let call = heredoc.parent().filter(|_| heredoc.is_chained());
            call.zip(end_of(heredoc))
                .is_some_and(|(call, end)| end.end < call.span().end)
        };
        heredocs.any(|heredoc| {
            ends_below(heredoc)
                || heredoc.first_line() == end_line
                || self.moves_heredoc_calls && is_in_last(heredoc) && has_call_below(heredoc)
        })
    }
}

enum Correction<'a> {
    Down,
    /// A comment is in the way.
    Impossible,
    Up {
        node: Node<'a>,
        last: Node<'a>,
        /// The end of the last element and the comma after it.
        to: u32,
        /// What is called on a call with a heredoc.
        chain: Option<Span>,
    },
}

impl<'a> Correction<'a> {
    /// `None` where RuboCop raises an error.
    fn up(node: Node<'a>, last: Node<'a>, end: Span, cx: &Cx<'a>) -> Option<Self> {
        let is_moved = |nested| is_moved_before_comment(nested, node, last, cx);
        if needs_new_line(node, last, cx) || node.descendants().any(is_moved) {
            return Some(Self::Impossible);
        }
        let is_plain_heredoc = |a: Node<'_>| a.kind() == Kind::Str && a.is_heredoc();
        let has_heredoc =
            node.kind().is_call() && node.first_argument().is_some_and(is_plain_heredoc);
        let outer = node
            .parent()
            .filter(|outer| has_heredoc && outer.kind().is_call());
        let chain = match outer {
            Some(outer) => Some(Span::new(outer.loc(Part::Dot)?.start, outer.span().end)),
            None => None,
        };
        let to = end_with_comma(last, cx).min(end.start);
        Some(Self::Up {
            node,
            last,
            to,
            chain,
        })
    }

    fn make(self, fixer: &mut Fixer, end: Span, cx: &Cx<'a>) {
        let (node, last, to, chain) = match self {
            Self::Down => return fixer.insert_before(end, "\n"),
            Self::Impossible => return,
            Self::Up {
                node,
                last,
                to,
                chain,
            } => (node, last, to, chain),
        };
        let space = Space {
            side: Side::Left,
            continuations: true,
            ..Space::default()
        };
        let space = with_surrounding_space(cx, end, space);
        fixer.remove(Span::new(space.start.max(to), space.end));
        let to = Span::new(to, to);
        if has_comment_before_end(last, end, cx) {
            let rest = Span::new(end.start, by_whole_lines(cx, node).end);
            fixer.remove(rest);
            fixer.insert_before(to, cx.text(rest));
        } else {
            fixer.insert_before(to, cx.text(end));
        }
        if let Some(chain) = chain {
            fixer.remove(chain);
            fixer.insert_after(to, cx.text(chain));
        }
    }
}

/// `new_line_needed_before_closing_brace?`: what follows the bracket would become part of
/// a comment.
fn needs_new_line(node: Node<'_>, last: Node<'_>, cx: &Cx<'_>) -> bool {
    let line = cx.line(end_with_comma(last, cx));
    cx.comment_on_line(line).is_some() && (node.is_chained() || node.is_argument())
}

fn end_with_comma(last: Node<'_>, cx: &Cx<'_>) -> u32 {
    let space = Space {
        side: Side::Right,
        ..Space::default()
    };
    let end = with_surrounding_space(cx, last, space).end;
    let has_comma = cx.source().text()[end as usize..].starts_with(',');
    if has_comma { end + 1 } else { last.span().end }
}

fn has_comment_before_end(last: Node<'_>, end: Span, cx: &Cx<'_>) -> bool {
    let mut lines = last.last_line()..cx.line(end.start);
    lines.any(|line| cx.comment_on_line(line).is_some())
}

/// `nested_closing_bracket_to_move?`: the same fix for something inside would put its
/// bracket in front of a comment.
fn is_moved_before_comment(nested: Node<'_>, node: Node<'_>, last: Node<'_>, cx: &Cx<'_>) -> bool {
    let is_same_kind =
        nested.kind() == node.kind() || nested.kind().is_call() && node.kind().is_call();
    let Some(end) = nested.loc(Part::End).filter(|_| is_same_kind) else {
        return false;
    };
    if !matches!(cx.text(end), "}" | "]" | ")")
        || !begins_its_line(cx, end)
        || cx.line(end.start) != last.last_line()
    {
        return false;
    }
    let last = match nested.kind().is_call() {
        true => nested.last_argument(),
        false => nested.children().last(),
    };
    last.is_some_and(|last| {
        !needs_new_line(nested, last, cx) && has_comment_before_end(last, end, cx)
    })
}
