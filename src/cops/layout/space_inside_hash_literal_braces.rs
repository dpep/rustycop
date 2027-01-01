use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::parser_tokens::{token_at, token_before};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span, Token, TokenKind, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Space,
    NoSpace,
    Compact,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideHashLiteralBraces", |config| {
        let styles = [
            ("space", Style::Space),
            ("no_space", Style::NoSpace),
            ("compact", Style::Compact),
        ];
        let empty = config.get("EnforcedStyleForEmptyBraces");
        Ok(SpaceInsideHashLiteralBraces {
            style: EnforcedStyle::new(config, &styles)?,
            empties_have_space: empty.and_then(Value::as_str) != Some("no_space"),
        })
    })
}

struct SpaceInsideHashLiteralBraces {
    style: EnforcedStyle<Style>,
    empties_have_space: bool,
}

impl Cop for SpaceInsideHashLiteralBraces {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Hash, Kind::HashPattern])
            .tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let at = node.span();
        // Without braces of its own, it can still start and end with those of others.
        if !node.source().starts_with('{') || !node.source().ends_with('}') {
            return;
        }
        let tokens = cx.tokens_in(at);
        let [open, second, ..] = tokens else {
            return;
        };
        let [.., close] = tokens else {
            return;
        };
        if open.kind != TokenKind::LeftHashBrace || close.kind != TokenKind::RightBrace {
            return;
        }
        if second.kind != TokenKind::Comment
            && !cx
                .text(Span::new(open.span.end, second.span.start))
                .contains('\n')
        {
            let (span, _) = token_at(cx, tokens, 1);
            let second = Token { span, ..*second };
            self.check(*open, second, cx);
        }
        if tokens.len() > 2 {
            // It may be a string that started on the line above.
            let before = token_before(cx, tokens, tokens.len() - 1);
            let last = Token {
                span: before,
                ..tokens[tokens.len() - 2]
            };
            let place = Span::new(before.start, close.span.start);
            if last.kind != TokenKind::Comment && !cx.text(place).contains('\n') {
                self.check(last, *close, cx);
            }
        }
        if !self.empties_have_space {
            let inside = Span::new(open.span.end, close.span.start);
            if !inside.is_empty() && cx.text(inside).chars().all(is_space) {
                let message = "Space inside empty hash literal braces detected.";
                cx.offense_with_fix(inside, message, |fixer, _| fixer.remove(inside));
            }
        }
    }
}

impl SpaceInsideHashLiteralBraces {
    /// Two tokens in a row on one line, of which one is a brace of the hash.
    fn check(&self, left: Token, right: Token, cx: &mut Cx<'_>) {
        let style = self.style.chosen();
        let opens = left.kind == TokenKind::LeftHashBrace;
        let is_empty = opens && right.kind == TokenKind::RightBrace;
        let wants_space = if left.kind == right.kind && style == Style::Compact {
            false
        } else if is_empty {
            self.empties_have_space
        } else {
            style != Style::NoSpace
        };
        let after = &cx.source().text()[left.span.end as usize..];
        if after.starts_with(is_space) == wants_space {
            self.style.correct_style_detected(cx);
            return;
        }
        let brace = if opens { left.span } else { right.span };
        let at = if wants_space {
            brace
        } else {
            space_beside(brace, opens, cx)
        };
        let message = format!(
            "Space inside {} {}.",
            if is_empty {
                "empty hash literal braces"
            } else {
                cx.text(brace)
            },
            if wants_space { "missing" } else { "detected" }
        );
        cx.offense_with_fix(at, message, |fixer, cx| {
            if cx.text(at).contains(is_space) {
                fixer.remove(at);
            } else if cx.text(at) == "{" {
                fixer.insert_after(at, " ");
            } else {
                fixer.insert_before(at, " ");
            }
            // The style in use is a String in the Ruby, which RuboCop notes as `nil`.
            let has_same_text = text_of(left, cx) == text_of(right, cx);
            let used: &[&str] = if has_same_text {
                &["", "compact"]
            } else {
                &[""]
            };
            cx.style_detected("EnforcedStyle", used);
        });
    }
}

/// A string in one token is known by its value.
fn text_of<'a>(token: Token, cx: &Cx<'a>) -> &'a str {
    let code = cx.text(token);
    let inside = |quote| code.strip_prefix(quote)?.strip_suffix(quote);
    inside('"').or(inside('\'')).unwrap_or(code)
}

/// The spaces and tabs on the inner side of a brace.
fn space_beside(brace: Span, opens: bool, cx: &Cx<'_>) -> Span {
    let (before, after) = cx.source().text().split_at(brace.start as usize);
    let is_blank = [' ', '\t'];
    if opens {
        let after = &after[1..];
        let size = after.len() - after.trim_start_matches(is_blank).len();
        Span::new(brace.end, brace.end + size as u32)
    } else {
        Span::new(
            before.trim_end_matches(is_blank).len() as u32,
            brace.end - 1,
        )
    }
}
