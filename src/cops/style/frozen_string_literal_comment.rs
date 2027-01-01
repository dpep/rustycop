use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::magic_comment::{Magic, MagicComment, leading_comment_lines};
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

const MISSING: &str = "Missing frozen string literal comment.";
const MISSING_TRUE: &str = "Missing magic comment `# frozen_string_literal: true`.";
const UNNECESSARY: &str = "Unnecessary frozen string literal comment.";
const DISABLED: &str = "Frozen string literal comment must be set to `true`.";
const ENABLED: &str = "# frozen_string_literal: true";

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Always,
    AlwaysTrue,
    Never,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FrozenStringLiteralComment", |config| {
        let styles = [
            ("always", Style::Always),
            ("always_true", Style::AlwaysTrue),
            ("never", Style::Never),
        ];
        let style = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(FrozenStringLiteralComment { style })
    })
    .min_ruby(2, 3)
}

struct FrozenStringLiteralComment {
    style: Style,
}

impl Cop for FrozenStringLiteralComment {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        if cx.tokens().is_empty() {
            return;
        }
        let mut comments = leading_comment_lines(cx).map(MagicComment::parse);
        match self.style {
            Style::Always => {
                if !comments.any(|comment| comment.frozen_string_literal().is_some()) {
                    report_missing(MISSING, cx);
                }
            }
            Style::AlwaysTrue => {
                match comments.find(|comment| comment.is_specified(Magic::FrozenStringLiteral)) {
                    None => report_missing(MISSING_TRUE, cx),
                    Some(comment) if comment.frozen_string_literal() != Some(true) => {
                        let Some(at) = frozen_string_literal_comment(cx) else {
                            return;
                        };
                        cx.offense_with_fix(at, DISABLED, |fixer, cx| {
                            let line = cx.source().line_span(cx.line(at.start));
                            let comment = MagicComment::parse(cx.text(at));
                            fixer.replace(line, comment.new_frozen_string_literal(true));
                        });
                    }
                    Some(_) => {}
                }
            }
            Style::Never => {
                if comments.any(|comment| comment.frozen_string_literal().is_some())
                    && let Some(at) = frozen_string_literal_comment(cx)
                {
                    cx.offense_with_fix(at, UNNECESSARY, |fixer, cx| {
                        let space = Space {
                            side: Side::Right,
                            ..Space::default()
                        };
                        fixer.remove(with_surrounding_space(cx, at, space));
                    });
                }
            }
        }
    }
}

fn report_missing(message: &'static str, cx: &mut Cx<'_>) {
    // RuboCop's range for it is one character long.
    let first = cx.source().text().chars().next().map_or(1, char::len_utf8);
    cx.offense_with_fix(
        Span::new(0, first as u32),
        message,
        |fixer, cx| match last_special_comment(cx) {
            Some(comment) => {
                let line = cx.source().line_span(cx.line(comment.start));
                fixer.insert_after(line, format!("\n{ENABLED}"));
            }
            None => {
                let whole = Span::new(0, cx.source().text().len() as u32);
                fixer.insert_before(whole, format!("{ENABLED}\n"));
            }
        },
    );
}

/// The comment that the new one goes after: a shebang, and one that sets the encoding.
fn last_special_comment(cx: &Cx<'_>) -> Option<Span> {
    let token = |index: usize| cx.tokens().get(index).map(|token| token.span);
    let shebang = token(0).filter(|&at| cx.text(at).starts_with("#!"));
    let next = token(usize::from(shebang.is_some()));
    let sets_encoding = |at: &Span| MagicComment::parse(cx.text(*at)).is_specified(Magic::Encoding);
    next.filter(sets_encoding).or(shebang)
}

/// RuboCop goes through all tokens for it, strings included.
fn frozen_string_literal_comment(cx: &Cx<'_>) -> Option<Span> {
    let mut tokens = cx.tokens().iter().map(|token| token.span);
    tokens.find(|&at| MagicComment::parse(cx.text(at)).is_specified(Magic::FrozenStringLiteral))
}
