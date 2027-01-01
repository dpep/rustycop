//! What an `end` lines up with: RuboCop's `EndKeywordAlignment`.

use super::configurable_enforced_style::EnforcedStyle;
use super::range_help::column_offset_between;
use super::util::{is_space, same_line};
use crate::plugin::{Cx, Fixer, Node, Part, Span};

/// `check_end_kw_alignment`. `targets` has the code to line up with by each style, and
/// `fix` gets the `end`.
pub fn check_end<'a, S: Copy + PartialEq>(
    node: Node<'a>,
    style: &EnforcedStyle<S>,
    targets: &[(S, Span)],
    cx: &mut Cx<'a>,
    fix: impl FnOnce(&mut Fixer, Span, &mut Cx<'a>),
) {
    let Some(end) = node.loc(Part::End) else {
        return;
    };
    let chosen = targets.iter().find(|(name, _)| *name == style.chosen());
    let Some(&(_, chosen)) = chosen else {
        return;
    };
    let matches =
        |at: Span, cx: &Cx<'_>| same_line(cx, end, at) || column_offset_between(cx, at, end) == 0;
    if matches(chosen, cx) {
        return style.correct_style_detected(cx);
    }
    let fits: Vec<S> = targets
        .iter()
        .filter(|(_, at)| matches(*at, cx))
        .map(|(name, _)| *name)
        .collect();
    let message = format!(
        "`end` at {}, {} is not aligned with `{}` at {}, {}.",
        cx.line(end.start),
        cx.column(end.start),
        cx.text(chosen),
        cx.line(chosen.start),
        cx.column(chosen.start),
    );
    cx.offense_with_fix(end, message, |fixer, cx| fix(fixer, end, cx));
    style.ambiguous_style_detected(&fits, cx);
}

/// `start_line_range`: the code on the line that a node starts on.
pub fn start_line_span(node: Node<'_>, cx: &Cx<'_>) -> Span {
    let line = cx.source().line_span(node.first_line());
    let text = cx.text(line);
    let start = line.end - text.trim_start_matches(is_space).len() as u32;
    Span::new(
        start,
        line.start + text.trim_end_matches(is_space).len() as u32,
    )
}
