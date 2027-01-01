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
        let code = cx.text(code);
        let joined = if code.contains('\r') {
            let lines: Vec<&str> = (lines.0..=lines.1).map(|line| cx.line_text(line)).collect();
            to_single_line(&lines.join("\n"))
        } else {
            to_single_line(code)
        };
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
    if code.contains("\\\n") {
        return join_lines(&join_strings(code));
    }
    join_lines(code)
}

/// The first three steps are about a backslash, which is rare.
fn join_strings(code: &str) -> String {
    static STEPS: LazyLock<[(RubyRegex, &str); 3]> = LazyLock::new(|| {
        [
            (r#"" *\\\n\s*'"#, r#"" + '"#),
            (r#"' *\\\n\s*""#, r#"' + ""#),
            (r#"(["']) *\\\n\s*\1"#, ""),
        ]
        .map(|(pattern, text)| {
            let pattern = RubyRegex::new(pattern);
            (pattern.expect("the pattern is fixed"), text)
        })
    });
    let mut code = code.to_owned();
    for (pattern, replacement) in &*STEPS {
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

/// Ruby's `gsub(/\n\s*(?=(&)?\.\w)/, '').gsub(/\s*\\?\n\s*/, ' ')`, by hand because it
/// runs for most code that spans lines.
fn join_lines(code: &str) -> String {
    let bytes = code.as_bytes();
    let spaces = |from: usize| {
        let spaces = bytes[from..].iter().take_while(|&&b| is_space(b.into()));
        from + spaces.count()
    };
    let mut out = String::with_capacity(code.len());
    let mut done = 0;
    while let Some(at) = memchr::memchr(b'\n', &bytes[done..]) {
        let newline = done + at;
        let mut before = &code[done..newline];
        let mut next = spaces(newline);
        if continues_chain(&bytes[next..]) {
            out.push_str(before);
            done = next;
            continue;
        }
        match before.strip_suffix('\\') {
            Some(code) => before = code,
            // The `\\?` may find its backslash after a newline that `\s*` took.
            None if bytes[next..].starts_with(b"\\\n") => {
                let after = spaces(next + 1);
                if !continues_chain(&bytes[after..]) {
                    next = after;
                }
            }
            None => {}
        }
        out.push_str(before.trim_end_matches(is_space));
        out.push(' ');
        done = next;
    }
    out.push_str(&code[done..]);
    out
}

/// A `.` or `&.` and a word character.
fn continues_chain(code: &[u8]) -> bool {
    let code = code.strip_prefix(b"&").unwrap_or(code);
    matches!(code, [b'.', next, ..] if next.is_ascii_alphanumeric() || *next == b'_')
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

#[cfg(test)]
mod tests {
    use super::*;

    /// RuboCop's two regexps are the judge, on every short text of what they look at.
    #[test]
    fn lines_are_joined_as_rubocop_joins_them() {
        let gsub = |code: &str, pattern: &RubyRegex, text: &str| {
            let (mut out, mut done) = (String::new(), 0);
            while let Some((start, end)) = pattern.find_from(code, done) {
                out.push_str(&code[done..start]);
                out.push_str(text);
                done = end;
            }
            out + &code[done..]
        };
        let chain = RubyRegex::new(r"\n\s*(?=(&)?\.\w)").unwrap();
        let newline = RubyRegex::new(r"\s*\\?\n\s*").unwrap();
        let letters = ['\n', ' ', '\\', '.', 'a', '&'];
        for length in 0..=6 {
            for number in 0..letters.len().pow(length) {
                let digit = |place| number / letters.len().pow(place) % letters.len();
                let code: String = (0..length).map(|place| letters[digit(place)]).collect();
                let expected = gsub(&gsub(&code, &chain, ""), &newline, " ");
                assert_eq!(join_lines(&code), expected, "{code:?}");
            }
        }
    }
}
