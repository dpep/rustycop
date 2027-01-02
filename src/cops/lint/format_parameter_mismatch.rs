//! Adapted from RuboCop's `lint/format_parameter_mismatch.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::format_string::{Style, Token};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/FormatParameterMismatch", |_config| {
        Ok(FormatParameterMismatch)
    })
}

struct FormatParameterMismatch;

impl Cop for FormatParameterMismatch {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["format", "sprintf", "%"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(selector), Some(name)) = (node.selector(), node.method_name()) else {
            return;
        };
        let is_operator = name == "%";
        let receiver = node.receiver();
        let text = match is_operator {
            true => receiver.filter(|it| is_string(*it)),
            false => node.first_argument().filter(|it| is_string(*it)),
        };
        let Some(text) = text else {
            return;
        };
        let Some(first) = node.first_argument() else {
            cx.hand_over("RuboCop fails on `%` without an argument");
            return;
        };
        let is_heredoc = first.source().starts_with("<<");
        if is_operator && is_heredoc
            || !is_operator && !(takes_format(receiver) && node.arguments().count() > 1)
        {
            return;
        }
        let tokens = Token::all(text.source());
        let mut kinds: Vec<Sequence> = tokens.iter().map(Sequence::of).collect();
        kinds.dedup();
        if kinds.len() > 1 {
            let message = "Format string is invalid because formatting sequence types (numbered, \
                           named or unnumbered) are mixed.";
            cx.offense(selector, message);
            return;
        }
        let given = match is_operator {
            true if first.kind() == Kind::Array => first.children().count(),
            true => return,
            false if is_heredoc || node.arguments().skip(1).any(|it| it.kind() == Kind::Splat) => {
                return;
            }
            false => node.arguments().count() - 1,
        };
        let highest = tokens.iter().filter_map(highest_number).max();
        if highest.is_some() && text.source().contains("%%") {
            cx.hand_over("RuboCop fails on `%%` among numbered sequences");
            return;
        }
        let expected = match (kinds.first(), highest) {
            (Some(Sequence::Named), _) => 1,
            (_, Some(highest)) if highest > 0 => highest,
            _ => tokens
                .iter()
                .map(|token| 1 + token.text.matches('*').count())
                .sum(),
        };
        if expected == given || expected == 0 && first.is_any(&[Kind::Dstr, Kind::Array]) {
            return;
        }
        let method = if is_operator { "String#%" } else { name };
        let message = format!(
            "Number of arguments ({given}) to `{method}` doesn't match the number of fields \
             ({expected})."
        );
        cx.offense(selector, message);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Sequence {
    Named,
    Numbered,
    Unnumbered,
}

impl Sequence {
    fn of(token: &Token<'_>) -> Self {
        match token.style {
            Style::Annotated | Style::Template => Sequence::Named,
            Style::Unannotated if highest_number(token).is_some() => Sequence::Numbered,
            Style::Unannotated => Sequence::Unnumbered,
        }
    }
}

/// `max_digit_dollar_num`: the 2 of `%2$s`.
fn highest_number(token: &Token<'_>) -> Option<usize> {
    let numbers = token.text.match_indices('$').filter_map(|(at, _)| {
        let before = &token.text[..at];
        let start = before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        before[start..].parse().ok()
    });
    numbers.max()
}

fn is_string(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Str, Kind::Dstr])
}

fn takes_format(receiver: Option<Node<'_>>) -> bool {
    receiver
        .is_none_or(|it| is_string(it) || it.kind() == Kind::Const && it.name() == Some("Kernel"))
}
