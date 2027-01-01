use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::parser_tokens::token_before;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span, Token, TokenKind};

const EXTRA: &str = "Space inside parentheses detected.";
const MISSING: &str = "No space inside parentheses detected.";

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Space,
    Compact,
    NoSpace,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideParens", |config| {
        let styles = [
            ("space", Style::Space),
            ("compact", Style::Compact),
            ("no_space", Style::NoSpace),
        ];
        let style = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(SpaceInsideParens { style })
    })
}

struct SpaceInsideParens {
    style: Style,
}

impl Cop for SpaceInsideParens {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let tokens = cx.tokens();
        let after_open = cx.token_places(TokenKind::LeftParen);
        let before_close = cx
            .token_places(TokenKind::RightParen)
            .filter_map(|close| close.checked_sub(1))
            .filter(|&before| !opens(tokens[before]));
        for place in after_open.chain(before_close) {
            let Some(&right) = tokens.get(place + 1) else {
                continue;
            };
            let mut left = tokens[place];
            if !opens(left) {
                left.span = token_before(cx, tokens, place + 1);
            }
            let (after_open, before_close) = (opens(left), closes(right));
            let between = Span::new(left.span.end, right.span.start);
            if self.style == Style::NoSpace {
                // A comment after a parenthesis means a line break.
                if right.kind != TokenKind::Comment && is_space_on_one_line(left, right, cx) {
                    report_extra(between, cx);
                }
                continue;
            }
            if cx.text(left.span.join(right.span)) == "()" {
                continue;
            }
            if after_open && before_close {
                report_extra(between, cx);
                continue;
            }
            let consecutive = after_open && opens(right) || closes(left) && before_close;
            if self.style == Style::Compact && consecutive {
                if cx.text(between) == " " {
                    report_extra(between, cx);
                }
            } else if right.kind != TokenKind::Comment && is_missing_space(left, right, cx) {
                let at = match after_open {
                    true => first_character(right, cx),
                    false => right.span,
                };
                cx.offense_with_fix(at, MISSING, |fixer, _| fixer.insert_before(at, " "));
            }
        }
    }
}

fn opens(token: Token) -> bool {
    token.kind == TokenKind::LeftParen
}

fn closes(token: Token) -> bool {
    token.kind == TokenKind::RightParen
}

/// The left one may be a newline, which ends on the next line.
fn is_space_on_one_line(left: Token, right: Token, cx: &Cx<'_>) -> bool {
    let between = Span::new(left.span.end, right.span.start);
    cx.text(between).starts_with(is_space) && cx.line(left.span.start) == cx.line(right.span.start)
}

fn is_missing_space(left: Token, right: Token, cx: &Cx<'_>) -> bool {
    let after = &cx.source().text()[left.span.end as usize..];
    !after.starts_with(is_space) && cx.line(left.span.start) == cx.line(right.span.start)
}

fn first_character(token: Token, cx: &Cx<'_>) -> Span {
    let text = &cx.source().text()[token.span.start as usize..];
    let size = text.chars().next().map_or(0, char::len_utf8) as u32;
    Span::new(token.span.start, token.span.start + size)
}

fn report_extra(between: Span, cx: &mut Cx<'_>) {
    cx.offense_with_fix(between, EXTRA, |fixer, _| fixer.remove(between));
}
