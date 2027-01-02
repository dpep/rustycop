//! Adapted from RuboCop's `style/command_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::preferred_delimiters::PreferredDelimiters;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CommandLiteral", |config| {
        let styles = [
            ("backticks", Quotes::Backticks),
            ("percent_x", Quotes::PercentX),
            ("mixed", Quotes::Mixed),
        ];
        Ok(CommandLiteral {
            style: EnforcedStyle::new(config, &styles)?,
            allows_inner: config.is_on("AllowInnerBackticks"),
            delimiters: PreferredDelimiters::new(config)?,
        })
    })
}

struct CommandLiteral {
    style: EnforcedStyle<Quotes>,
    allows_inner: bool,
    delimiters: PreferredDelimiters,
}

impl Cop for CommandLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Xstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        if node.is_heredoc() {
            return;
        }
        let has_backtick = cx.text(Span::new(begin.end, end.start)).contains('`');
        let wants_backticks = match self.style.chosen() {
            Quotes::Backticks => true,
            Quotes::PercentX => false,
            Quotes::Mixed => node.is_single_line(),
        } && (self.allows_inner || !has_backtick);
        if wants_backticks == (cx.text(begin) == "`")
            || !wants_backticks && self.style.chosen() == Quotes::PercentX && cx.text(begin) != "`"
        {
            return;
        }
        let message = match wants_backticks {
            true => "Use backticks around command string.",
            false => "Use `%x` around command string.",
        };
        cx.offense_with_fix(node, message, |fixer, _| {
            if has_backtick {
                return;
            }
            if wants_backticks {
                fixer.replace(begin, "`");
                fixer.replace(end, "`");
            } else if let Some([open, close]) = self.delimiters.get("%x") {
                fixer.replace(begin, format!("%x{open}"));
                fixer.replace(end, close);
            }
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Quotes {
    Backticks,
    PercentX,
    Mixed,
}
