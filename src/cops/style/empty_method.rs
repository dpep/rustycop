//! Adapted from RuboCop's `style/empty_method.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::heredoc;
use crate::cops::support::line_length_help::max_line_length;
use crate::cops::support::lines::line_start;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyMethod", |config| {
        let styles = [("compact", true), ("expanded", false)];
        let single_line = "Style/SingleLineMethods";
        let allows_empty = config.for_cop(single_line);
        let allows_empty = allows_empty.get("AllowIfMethodIsEmpty");
        let is_disallowed = allows_empty == Some(&Value::Bool(false));
        Ok(EmptyMethod {
            is_compact: EnforcedStyle::new(config, &styles)?.chosen(),
            can_be_compact: !(config.is_enabled(single_line) && is_disallowed),
            max_length: max_line_length(config)?,
        })
    })
}

struct EmptyMethod {
    is_compact: bool,
    /// `Style/SingleLineMethods` lets empty methods be.
    can_be_compact: bool,
    max_length: Option<i64>,
}

impl Cop for EmptyMethod {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.body().is_some() || self.is_right(node) || self.is_compact && !self.can_be_compact {
            return;
        }
        let mut lines = node.first_line()..=node.last_line();
        if lines.any(|line| cx.comment_on_line(line).is_some()) {
            return;
        }
        let message = if self.is_compact {
            "Put empty method definitions on a single line."
        } else {
            "Put the `end` of empty method definitions on the next line."
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            let lines = Span::new(line_start(cx, node.span().start), node.span().end);
            if heredoc::all(cx).any(|heredoc| lines.contains(heredoc.span())) {
                return;
            }
            let corrected = self.corrected(node, cx);
            let is_long = |max| corrected.chars().count() as i64 > max;
            if !(self.is_compact && self.max_length.is_some_and(is_long)) {
                fixer.replace(node, corrected);
            }
        });
    }
}

impl EmptyMethod {
    fn is_right(&self, node: Node<'_>) -> bool {
        // A receiver or parameter on many lines can't be on one.
        let is_compact = node.is_single_line()
            || node.receiver().is_some_and(Node::is_multiline)
            || node.arguments().any(Node::is_multiline);
        match self.is_compact {
            true => is_compact,
            false => node.is_multiline(),
        }
    }

    fn corrected(&self, node: Node<'_>, cx: &Cx<'_>) -> String {
        let mut text = String::from("def ");
        if let (Some(receiver), Some(keyword)) = (node.receiver(), node.loc(Part::Keyword)) {
            let between = Span::new(keyword.end, receiver.span().start);
            let receiver = receiver.source();
            text += &match cx.text(between).contains('(') {
                true => format!("({receiver})."),
                false => format!("{receiver}."),
            };
        }
        text += node.method_name().unwrap_or_default();
        let sources: Vec<&str> = node.arguments().map(Node::source).collect();
        let parameters = sources.join(", ");
        let has_parentheses = node.args().is_some_and(|args| args.loc_is(Part::End, ")"));
        text += &match has_parentheses {
            _ if sources.is_empty() => String::new(),
            true => format!("({parameters})"),
            false => format!(" {parameters}"),
        };
        if self.is_compact {
            text + "; end"
        } else {
            let keyword = node.loc(Part::Keyword).unwrap_or(node.span());
            let indent = " ".repeat(cx.column(keyword.start) as usize);
            text + "\n" + &indent + "end"
        }
    }
}
