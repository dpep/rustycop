use crate::cops::support::alignment::Alignment;
use crate::cops::support::lines::line_start;
use crate::cops::support::source_lines::{is_blank, looks_like_comment};
use crate::cops::support::util::is_space;
use crate::plugin::{Comment, Cop, CopDef, Cx, Interests, RubyRegex, Value};
use std::sync::LazyLock;

static CLOSING_WORD: LazyLock<RubyRegex> = LazyLock::new(|| regex(r"\A\s*end\b"));
static ACCESS_MODIFIER: LazyLock<RubyRegex> =
    LazyLock::new(|| regex(r"\A\s*(private|protected|public)\s*(#.*)?\z"));
static BRANCH: LazyLock<RubyRegex> =
    LazyLock::new(|| regex(r"^\s*(else|elsif|when|in|rescue|ensure)\b"));

fn regex(source: &str) -> RubyRegex {
    RubyRegex::new(source).expect("the pattern is fixed")
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/CommentIndentation", |config| {
        let modifiers = config.for_cop("Layout/AccessModifierIndentation");
        let modifiers = modifiers.get("EnforcedStyle").and_then(Value::as_str);
        let aligned = config.get("AllowForAlignment");
        Ok(CommentIndentation {
            alignment: Alignment::new(config),
            outdents_modifiers: modifiers == Some("outdent"),
            allows_alignment: aligned.is_some_and(Value::is_truthy),
        })
    })
}

struct CommentIndentation {
    alignment: Alignment,
    outdents_modifiers: bool,
    allows_alignment: bool,
}

impl Cop for CommentIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let comments = cx.comments();
        let mut above: Option<(Comment, i64)> = None;
        for (index, &comment) in comments.iter().enumerate() {
            let column = match above {
                Some((above, _)) if is_right_below(comment, above) => {
                    i64::from(comment.span.start - above.span.end - 1)
                }
                _ => column(comment, cx),
            };
            // Most are in a row of comments, where only the last can be wrong.
            let is_in_row = comments.get(index + 1).is_some_and(|&next| {
                is_right_below(next, comment)
                    && i64::from(next.span.start - comment.span.end - 1) == column
            });
            if !is_in_row {
                self.check(index, column, cx);
            }
            above = Some((comment, column));
        }
    }
}

impl CommentIndentation {
    fn check(&self, index: usize, column: i64, cx: &mut Cx<'_>) {
        let comment = cx.comments()[index];
        if !is_on_own_line(comment, cx) {
            return;
        }
        let next = code_below(comment, cx);
        let correct = next.map_or(0, |line| self.expected_column(line));
        let by = correct - column;
        if by == 0 {
            return;
        }
        // A comment above `else` can also belong to the branch before it.
        let has_branch = next.is_some_and(|line| BRANCH.is_match(line));
        let correct = if has_branch {
            correct + self.alignment.width
        } else {
            correct
        };
        if column == correct || self.allows_alignment && is_aligned(index, column, cx) {
            return;
        }
        let message =
            format!("Incorrect indentation detected (column {column} instead of {correct}).");
        cx.offense_with_fix(comment.span, message, |fixer, cx| {
            self.alignment.shift_span(fixer, comment.span, by, cx);
            let mut below = comment;
            for &above in cx.comments()[..index].iter().rev() {
                if !belongs_to(above, below, cx) {
                    break;
                }
                self.alignment.shift_span(fixer, above.span, by, cx);
                below = above;
            }
        });
    }

    /// That of the code below, or one level more if it ends what the comment is in.
    fn expected_column(&self, next: &str) -> i64 {
        let code = next.trim_start_matches(is_space);
        let ends_body = code.starts_with([')', '}', ']'])
            || code.starts_with("end") && CLOSING_WORD.is_match(next)
            || self.outdents_modifiers && ACCESS_MODIFIER.is_match(next);
        let column = (next.len() - code.len()) as i64;
        if ends_body {
            column + self.alignment.width
        } else {
            column
        }
    }
}

/// `own_line_comment?`, which `=begin` is not.
fn is_on_own_line(comment: Comment, cx: &Cx<'_>) -> bool {
    let is_marked = || cx.text(comment.span).starts_with('#');
    comment.own_line && is_marked() || looks_like_comment(cx.line_text(comment.line))
}

/// On the line after a comment that ends its own, where only a `#` comment can be.
fn is_right_below(comment: Comment, above: Comment) -> bool {
    comment.own_line && comment.line == above.line + 1
}

fn code_below<'a>(comment: Comment, cx: &Cx<'a>) -> Option<&'a str> {
    let source = cx.source();
    let end = source
        .data_start()
        .map_or(source.text().len(), |at| at as usize);
    let below = source.text()[comment.span.end as usize..end].split('\n');
    below.skip(1).find(|line| !is_blank(line))
}

fn column(comment: Comment, cx: &Cx<'_>) -> i64 {
    let start = comment.span.start;
    if comment.own_line {
        // Only spaces come before it, which the line's start is found from cheaply.
        return i64::from(start - line_start(cx, start));
    }
    i64::from(cx.column(start))
}

/// The last comment after code is in the same column.
fn is_aligned(index: usize, column: i64, cx: &Cx<'_>) -> bool {
    let mut above = cx.comments()[..index].iter().rev();
    above
        .find(|comment| !is_on_own_line(**comment, cx))
        .is_some_and(|comment| self::column(*comment, cx) == column)
}

fn belongs_to(above: Comment, below: Comment, cx: &Cx<'_>) -> bool {
    column(above, cx) == column(below, cx)
        && is_on_own_line(above, cx)
        && (above.line + 1..below.line).all(|line| is_blank(cx.line_text(line)))
}
