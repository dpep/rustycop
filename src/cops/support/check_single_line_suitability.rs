//! Code on several lines that could be on one: RuboCop's
//! `CheckSingleLineSuitability`.

use super::line_length_help::LineLength;
use super::util::is_space;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Literal, Node, RubyRegex, Span};
use std::sync::LazyLock;

pub struct SingleLineSuitability(LineLength);

impl SingleLineSuitability {
    /// # Errors
    /// Those of `LineLength`.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        LineLength::new(config).map(Self)
    }

    /// `suitable_as_single_line?`
    pub fn is_suitable(&self, node: Node<'_>, cx: &Cx<'_>) -> bool {
        let lines = (node.first_line(), node.last_line());
        // Joining the lines comes last, as most code is ruled out without that.
        !self.is_much_too_long(lines, cx)
            && !has_comment(lines, cx)
            && can_be_joined(node)
            && !self.is_too_long(lines, cx)
    }

    /// `too_long_as_single_line?`, for the first and last of some lines.
    pub fn is_too_long(&self, lines: (u32, u32), cx: &Cx<'_>) -> bool {
        let code = Span::new(
            cx.source().line_span(lines.0).start,
            cx.source().line_span(lines.1).end,
        );
        let joined = to_single_line(cx.text(code));
        self.0.max.is_some_and(|max| self.0.of(&joined) > max)
    }

    /// Too long even without all that joining could take out of it.
    fn is_much_too_long(&self, (first, last): (u32, u32), cx: &Cx<'_>) -> bool {
        let Some(max) = self.0.max else {
            return false;
        };
        let mut length = 0;
        (first..=last).any(|line| {
            let text = cx.line_text(line).trim_matches(is_space);
            let text = text.strip_suffix('\\').unwrap_or(text);
            let text = text.trim_end_matches(is_space);
            length += text.chars().count() as i64 - 2;
            length > max
        })
    }
}

/// The code with its lines joined, and strings that a backslash continues made into one.
pub fn to_single_line(code: &str) -> String {
    // The first three are about a backslash, which is rare.
    static STEPS: LazyLock<[(RubyRegex, &str); 5]> = LazyLock::new(|| {
        [
            (r#"" *\\\n\s*'"#, r#"" + '"#),
            (r#"' *\\\n\s*""#, r#"' + ""#),
            (r#"(["']) *\\\n\s*\1"#, ""),
            (r"\n\s*(?=(&)?\.\w)", ""),
            (r"\s*\\?\n\s*", " "),
        ]
        .map(|(pattern, text)| {
            let pattern = RubyRegex::new(pattern);
            (pattern.expect("the pattern is fixed"), text)
        })
    });
    let mut code = code.to_owned();
    let needed = if code.contains("\\\n") { 0 } else { 3 };
    for (pattern, replacement) in &STEPS[needed..] {
        let mut out = String::with_capacity(code.len());
        let mut done = 0;
        while let Some((start, end)) = pattern.find_from(&code, done) {
            out.push_str(&code[done..start]);
            out.push_str(replacement);
            done = end;
        }
        out.push_str(&code[done..]);
        code = out;
    }
    code
}

fn has_comment((first, last): (u32, u32), cx: &Cx<'_>) -> bool {
    let comments = cx.comments();
    let next = comments.partition_point(|comment| comment.line < first);
    comments
        .get(next)
        .is_some_and(|comment| comment.line <= last)
}

/// `safe_to_split?`
fn can_be_joined(node: Node<'_>) -> bool {
    node.descendants().all(|inside| match inside.kind() {
        Kind::If | Kind::Case | Kind::Kwbegin | Kind::Rescue | Kind::Ensure => false,
        kind if kind.is_any_def() => false,
        Kind::Str => {
            !inside.is_heredoc()
                && !match inside.value() {
                    Some(Literal::Str(text)) => text.contains('\n'),
                    Some(Literal::Bytes(bytes)) => bytes.contains(&b'\n'),
                    _ => false,
                }
        }
        Kind::Dstr => !inside.is_heredoc(),
        Kind::Begin | Kind::Sym => inside.is_single_line(),
        _ => true,
    })
}
