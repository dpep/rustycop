use crate::cops::support::alignment::{
    Alignment, aligns_separators, arguments_have_fixed_indentation, bad_alignments, display_column,
    moves_already,
};
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::lines::line_indentation;
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/FirstArgumentIndentation", |config| {
        let styles = [
            ("consistent", Style::Consistent),
            ("consistent_relative_to_receiver", Style::RelativeToReceiver),
            ("special_for_inner_method_call", Style::InnerCall),
            (
                "special_for_inner_method_call_in_parentheses",
                Style::InnerCallInParentheses,
            ),
        ];
        Ok(FirstArgumentIndentation {
            alignment: Alignment::new(config),
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            others_are_fixed: arguments_have_fixed_indentation(config),
            separators_are_aligned: aligns_separators(config),
            first_has_own_line: config.is_enabled("Layout/FirstMethodArgumentLineBreak"),
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Consistent,
    RelativeToReceiver,
    InnerCall,
    InnerCallInParentheses,
}

struct FirstArgumentIndentation {
    alignment: Alignment,
    style: Style,
    /// `Layout/ArgumentAlignment` indents by a fixed width.
    others_are_fixed: bool,
    separators_are_aligned: bool,
    /// `Layout/FirstMethodArgumentLineBreak` is on.
    first_has_own_line: bool,
}

impl Cop for FirstArgumentIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
            .multiline()
            .every_call()
            .kinds(&[Kind::Super])
    }

    fn on_node<'a>(&self, call: Node<'a>, cx: &mut Cx<'a>) {
        let Some(argument) = call.first_argument() else {
            return;
        };
        // Then it isn't on the line that the call starts on.
        if !begins_its_line(cx, argument)
            || call.is_operator_method() && !call.is_dot()
            || call.is_setter_method()
            || self.others_are_fixed
                && (!self.first_has_own_line || self.conflicts_with_fixed_indentation(call, cx))
        {
            return;
        }
        let column = self.base_indentation(call, argument, cx) + self.alignment.width;
        for (argument, by) in bad_alignments([argument], Some(column), cx) {
            if moves_already(argument, cx) {
                cx.offense(argument, "Bad indentation of the first argument.");
                continue;
            }
            let message = self.message(call, argument, cx);
            cx.offense_with_fix(argument, message, |fixer, cx| {
                let moved = self.node_to_move(call, argument, by, cx);
                self.alignment.shift(fixer, moved, by, cx);
            });
        }
    }
}

impl FirstArgumentIndentation {
    fn base_indentation(&self, call: Node<'_>, argument: Node<'_>, cx: &Cx<'_>) -> i64 {
        if !self.is_special_inner_call(call) {
            return previous_code_indentation(cx, argument.first_line());
        }
        let base = base_range(call, argument);
        let text = cx.text(base).trim_matches(is_space);
        match text.matches('\n').count() as u32 {
            0 => display_column(cx, base),
            newlines => previous_code_indentation(cx, cx.line(base.start) + newlines + 1),
        }
    }

    /// Whether what counts is where the call starts, and not its line.
    fn is_special_inner_call(&self, call: Node<'_>) -> bool {
        match self.style {
            Style::Consistent => return false,
            Style::RelativeToReceiver => return true,
            Style::InnerCall | Style::InnerCallInParentheses => {}
        }
        let is_outer = |parent: &Node<'_>| parent.kind().is_call() && !parent.is_method("[]=");
        let Some(outer) = call.parent().filter(is_outer) else {
            return false;
        };
        (outer.is_parenthesized() || self.style != Style::InnerCallInParentheses)
            // Otherwise it is the first part of a chain.
            && call.span().start > outer.span().start
    }

    fn message(&self, call: Node<'_>, argument: Node<'_>, cx: &Cx<'_>) -> String {
        let text = cx.text(base_range(call, argument)).trim_matches(is_space);
        let last_line = text.rsplit('\n').next().unwrap_or(text);
        let base = if !text.contains('\n') && self.is_special_inner_call(call) {
            format!("`{text}`")
        } else if last_line.trim_start_matches(is_space).starts_with('#') {
            "the start of the previous line (not counting the comment)".to_owned()
        } else {
            "the start of the previous line".to_owned()
        };
        format!("Indent the first argument one step more than {base}.")
    }

    fn node_to_move<'a>(
        &self,
        call: Node<'a>,
        argument: Node<'a>,
        by: i64,
        cx: &Cx<'a>,
    ) -> Node<'a> {
        let mut chain = call;
        while let Some(parent) = chain.parent()
            && parent.kind() == Kind::Send
            && parent.receiver().is_some_and(|r| r.same_code(chain))
            && parent.loc(Part::Dot).is_some()
        {
            chain = parent;
        }
        if self.moves_whole_chain(call, chain, by, cx) {
            return chain;
        }
        // `Layout/ArgumentAlignment` takes care of the other pairs.
        let has_pairs_aligned = argument.kind() == Kind::Hash
            && !argument.has_braces()
            && self.others_are_fixed
            && has_aligned_arguments(call)
            && !self.separators_are_aligned;
        let first_pair = argument.first_child().filter(|_| has_pairs_aligned);
        first_pair.unwrap_or(argument)
    }

    fn moves_whole_chain(&self, call: Node<'_>, chain: Node<'_>, by: i64, cx: &Cx<'_>) -> bool {
        let is_inner = chain
            .parent()
            .is_some_and(|outer| outer.kind() == Kind::Send && outer.is_parenthesized());
        self.style == Style::InnerCallInParentheses
            && is_inner
            && display_column(cx, call) < -by
            && (!chain.is(call)
                || chain
                    .loc(Part::End)
                    .is_some_and(|end| begins_its_line(cx, end)))
    }

    fn conflicts_with_fixed_indentation(&self, call: Node<'_>, cx: &Cx<'_>) -> bool {
        let method = call.loc(Part::Selector).or(call.loc(Part::Begin));
        let (Some(method), Some(argument)) = (method, call.first_argument()) else {
            return false;
        };
        self.is_special_inner_call(call)
            && has_aligned_arguments(call)
            && self.base_indentation(call, argument, cx)
                != line_indentation(cx, cx.line(method.start))
    }
}

/// `argument_alignment_applies?`
fn has_aligned_arguments(call: Node<'_>) -> bool {
    let mut arguments = call.arguments();
    let first = arguments.next();
    call.kind().is_call()
        && !call.is_method("[]=")
        && (!arguments.is_empty() || first.is_some_and(|first| first.pairs().nth(1).is_some()))
}

/// From the start of the call, or the splat it is in, to the argument.
fn base_range(call: Node<'_>, argument: Node<'_>) -> Span {
    let is_splat = |parent: &Node<'_>| matches!(parent.kind(), Kind::Splat | Kind::Kwsplat);
    let start = call.parent().filter(is_splat).unwrap_or(call);
    Span::new(start.span().start, argument.span().start)
}

/// Of the last line before this one with more than a comment on it.
fn previous_code_indentation(cx: &Cx<'_>, line: u32) -> i64 {
    let is_comment = |line| cx.comment_on_line(line).is_some_and(|c| c.own_line);
    let is_code = |line: &u32| !cx.line_text(*line).chars().all(is_space) && !is_comment(*line);
    let line = (1..line).rev().find(is_code);
    line.map_or(0, |line| line_indentation(cx, line))
}
