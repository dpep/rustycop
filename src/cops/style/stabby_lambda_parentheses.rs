//! Adapted from RuboCop's `style/stabby_lambda_parentheses.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::source_lines::is_blank;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/StabbyLambdaParentheses", |config| {
        let styles = [
            ("require_parentheses", true),
            ("require_no_parentheses", false),
        ];
        let required = EnforcedStyle::new(config, &styles)?;
        Ok(StabbyLambdaParentheses { required })
    })
}

struct StabbyLambdaParentheses {
    required: EnforcedStyle<bool>,
}

impl Cop for StabbyLambdaParentheses {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["lambda"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(block) = node.parent().filter(|_| node.is_lambda_literal()) else {
            return;
        };
        let Some(args) = block.args() else {
            return;
        };
        let (Some(first), Some(last)) = (args.first_child(), args.children().last()) else {
            return;
        };
        let parentheses = args.loc(Part::Begin).zip(args.loc(Part::End));
        match parentheses {
            None if self.required.chosen() => {
                let message = "Wrap stabby lambda arguments with parentheses.";
                cx.offense_with_fix(args, message, |fixer, _| fixer.wrap(args, "(", ")"));
            }
            Some((begin, end)) if !self.required.chosen() => {
                let before = Span::new(begin.start, first.span().start);
                let after = Span::new(last.span().end, end.end);
                let is_padded = !is_blank(cx.text(Span::new(begin.end, before.end)))
                    || !is_blank(cx.text(Span::new(after.start, end.start)));
                if is_padded || needs_parentheses(args) {
                    return;
                }
                let message = "Do not wrap stabby lambda arguments with parentheses.";
                cx.offense_with_fix(args, message, |fixer, _| {
                    fixer.remove(before);
                    fixer.remove(after);
                });
            }
            _ => {}
        }
    }
}

/// `arguments_require_parentheses?`
fn needs_parentheses(args: Node<'_>) -> bool {
    args.first_child()
        .is_some_and(|first| first.kind() == Kind::Mlhs)
        || args.children().any(|it| it.kind() == Kind::Shadowarg)
        || args
            .descendants()
            .any(|it| it.kind().is_any_block() || it.kind() == Kind::Hash && it.has_braces())
}
