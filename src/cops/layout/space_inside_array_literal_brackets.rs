use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::surrounding_space::{
    Delimiters, SurroundingSpace, blank_after, blank_before, has_space_after, has_space_before,
};
use crate::cops::support::util::{begins_its_line, byte_at, is_space, same_line};
use crate::plugin::{
    Cop, CopConfig, CopDef, Cx, Fixer, Interests, Kind, Node, Span, Token, TokenKind, Value,
};

const SPACE: SurroundingSpace = SurroundingSpace {
    place: "inside array brackets",
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Space,
    NoSpace,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Empty {
    Space,
    NoSpace,
    Any,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideArrayLiteralBrackets", |config| {
        let styles = [
            ("space", Style::Space),
            ("no_space", Style::NoSpace),
            ("compact", Style::Compact),
        ];
        let empty = config.get("EnforcedStyleForEmptyBrackets");
        Ok(SpaceInsideArrayLiteralBrackets {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            empty: match empty.and_then(Value::as_str) {
                Some("space") => Empty::Space,
                Some("no_space") => Empty::NoSpace,
                _ => Empty::Any,
            },
            closes_on_new_line: closes_on_new_line(config),
        })
    })
}

/// Whether the cop for that wants the closing bracket of an array on its own line.
fn closes_on_new_line(config: &CopConfig) -> bool {
    const LAYOUT: &str = "Layout/MultilineArrayBraceLayout";
    let style = config.for_cop(LAYOUT);
    config.is_enabled(LAYOUT)
        && style.get("EnforcedStyle").and_then(Value::as_str) == Some("new_line")
}

struct SpaceInsideArrayLiteralBrackets {
    style: Style,
    empty: Empty,
    closes_on_new_line: bool,
}

/// So that arrays in most files needn't look for one around them.
#[derive(Default)]
struct HasConstPattern(bool);

/// The first opening and the last closing bracket in a node, which for a pattern
/// without brackets of its own are others'.
#[derive(Clone, Copy)]
struct Brackets<'a> {
    node: Node<'a>,
    at: Delimiters,
    /// The tokens between them.
    inner: &'a [Token],
}

impl Cop for SpaceInsideArrayLiteralBrackets {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Array, Kind::ArrayPattern, Kind::ConstPattern])
            .tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::ConstPattern {
            cx.state::<HasConstPattern>().0 = true;
            return;
        }
        if node.kind() == Kind::Array && !node.has_square_brackets() {
            return;
        }
        let pattern = if cx.state::<HasConstPattern>().0 {
            node.ancestors().find(|n| n.kind() == Kind::ConstPattern)
        } else {
            None
        };
        if pattern.is_none() && self.style == Style::NoSpace && has_no_space(node, cx) {
            return;
        }
        let Some(brackets) = Brackets::of(pattern.unwrap_or(node), cx) else {
            return;
        };
        let Brackets { node, at, inner } = brackets;
        let Some(first) = inner.first() else {
            self.check_empty(at, cx);
            return;
        };
        let between = |span| cx.text(span);
        let breaks_after_left = || between(Span::new(at.left.end, first.span.start)).contains('\n');
        match self.style {
            Style::NoSpace => {
                let start_ok = first.kind == TokenKind::Comment;
                let end_ok = begins_its_line(cx, at.right);
                SPACE.no_space_offenses(node, at, (start_ok, end_ok), cx);
            }
            Style::Space => {
                let end_ok = begins_its_line(cx, at.right);
                SPACE.space_offenses(node, at, (breaks_after_left(), end_ok), cx);
            }
            Style::Compact => self.check_compact(brackets, breaks_after_left(), cx),
        }
    }
}

impl SpaceInsideArrayLiteralBrackets {
    fn check_empty(&self, at: Delimiters, cx: &mut Cx<'_>) {
        let between = Span::new(at.left.end, at.right.start);
        let message = match self.empty {
            Empty::Space if cx.text(between) != " " => "Use one space inside empty array brackets.",
            Empty::NoSpace if !between.is_empty() => {
                "Do not use space inside empty array brackets."
            }
            _ => return,
        };
        cx.offense_with_fix(at.left.to(at.right), message, |fixer, _| {
            fixer.remove(between);
            if self.empty == Empty::Space {
                fixer.insert_after(at.left, " ");
            }
        });
    }

    fn check_compact<'a>(&self, brackets: Brackets<'a>, breaks: bool, cx: &mut Cx<'a>) {
        let Brackets { node, at, .. } = brackets;
        let fix = |fixer: &mut Fixer, cx: &Cx<'a>| self.make_compact(brackets, fixer, cx);
        if !brackets.opens_with_bracket() {
            if !breaks && blank_after(cx, at.left).is_empty() {
                SPACE.want_space(node, at.left, fix, cx);
            }
        } else if has_space_after(cx, at.left) {
            SPACE.avoid_space(node, blank_after(cx, at.left), fix, cx);
        }
        if self.is_closing_kept_apart(brackets, cx) {
            return;
        }
        if !brackets.closes_with_bracket() {
            let is_ok = begins_its_line(cx, at.right);
            if !is_ok && blank_before(cx, at.right).is_empty() {
                SPACE.want_space(node, at.right, fix, cx);
            }
        } else if has_space_before(cx, at.right) {
            SPACE.avoid_space(node, blank_before(cx, at.right), fix, cx);
        }
    }

    fn make_compact(&self, brackets: Brackets<'_>, fixer: &mut Fixer, cx: &Cx<'_>) {
        let Delimiters { left, right } = brackets.at;
        let text = cx.source().text();
        let blank = [' ', '\t', '\n'];
        if brackets.opens_with_bracket() {
            let after = &text[left.end as usize..];
            let size = after.len() - after.trim_start_matches(blank).len();
            fixer.remove(Span::new(left.end, left.end + size as u32));
        } else if !has_space_after(cx, left) {
            fixer.insert_after(left, " ");
        }
        if self.is_closing_kept_apart(brackets, cx) {
            return;
        }
        if brackets.closes_with_bracket() {
            let before = text[..right.start as usize].trim_end_matches(blank);
            fixer.remove(Span::new(before.len() as u32, right.start));
        } else if !has_space_before(cx, right) {
            fixer.insert_before(right, " ");
        }
    }

    fn is_closing_kept_apart(&self, brackets: Brackets<'_>, cx: &Cx<'_>) -> bool {
        let node = brackets.node;
        if !begins_its_line(cx, brackets.at.right) {
            return false;
        }
        if node.kind() == Kind::Array && self.closes_on_new_line {
            return true;
        }
        !brackets.opens_with_bracket()
            && node
                .first_child()
                .is_none_or(|first| !same_line(cx, brackets.at.left, first))
    }
}

impl<'a> Brackets<'a> {
    fn of(node: Node<'a>, cx: &Cx<'a>) -> Option<Self> {
        let tokens = cx.tokens_in(node);
        let left = tokens.iter().position(opens)?;
        let right = tokens.iter().rposition(closes)?;
        let at = Delimiters {
            left: tokens[left].span,
            right: tokens[right].span,
        };
        let inner = tokens.get(left + 1..right)?;
        Some(Self { node, at, inner })
    }

    /// `multi_dimensional_array?` on the left side.
    fn opens_with_bracket(&self) -> bool {
        self.inner.iter().find(is_code).is_some_and(opens)
    }

    fn closes_with_bracket(&self) -> bool {
        self.inner.iter().rfind(is_code).is_some_and(closes)
    }
}

/// As most arrays: it has something in it, and no whitespace beside it.
fn has_no_space(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let Span { start, end } = node.span();
    let is_code = |at| byte_at(cx, at).is_some_and(|byte| !is_space(byte.into()));
    byte_at(cx, start) == Some(b'[') && end - start > 2 && is_code(start + 1) && is_code(end - 2)
}

fn is_code(token: &&Token) -> bool {
    token.kind != TokenKind::Newline
}

fn opens(token: &Token) -> bool {
    use TokenKind::{LeftArrayBracket, LeftIndexBracket};
    matches!(token.kind, LeftArrayBracket | LeftIndexBracket)
}

fn closes(token: &Token) -> bool {
    token.kind == TokenKind::RightBracket
}
