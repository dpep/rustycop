use crate::cops::support::util::{byte_at, double_quotes_required};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex};
use std::sync::LazyLock;

static INTERPOLATION: LazyLock<RubyRegex> = LazyLock::new(|| regex(r"#\{.+\}"));
static ESCAPED_QUOTE: LazyLock<RubyRegex> = LazyLock::new(|| regex(r#"(?<!\\)(?:\\\\)*\\""#));
static UNESCAPED_QUOTE: LazyLock<RubyRegex> = LazyLock::new(|| regex(r#"(?<!\\)(?:\\\\)*""#));

fn regex(source: &str) -> RubyRegex {
    RubyRegex::new(source).expect("the pattern is fixed")
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantPercentQ", |_config| Ok(RedundantPercentQ))
}

struct RedundantPercentQ;

impl Cop for RedundantPercentQ {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str, Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if byte_at(cx, node.span().start) != Some(b'%') {
            return;
        }
        let code = node.source();
        let is_capital = code.starts_with("%Q");
        if !is_capital && !code.starts_with("%q") {
            return;
        }
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        let has_both_quotes = code.contains('\'') && code.contains('"');
        let needs_percent = match is_capital {
            true => needs_capital_q(node, code),
            false => needs_q(code),
        };
        if has_both_quotes || needs_percent {
            return;
        }
        let message = if is_capital {
            "Use `%Q` only for strings that contain both single quotes and double quotes, \
             or for dynamic strings that contain double quotes."
        } else {
            "Use `%q` only for strings that contain both single quotes and double quotes."
        };
        cx.offense_with_fix(node, message, |fixer, _| {
            let is_double = code.contains('\'')
                || is_capital && (!code.contains('"') || ESCAPED_QUOTE.is_match(code));
            let quote = if is_double { "\"" } else { "'" };
            fixer.replace(begin, quote);
            fixer.replace(end, quote);
        });
    }
}

/// It escapes something other than a backslash, or would be interpolated.
fn needs_q(code: &str) -> bool {
    if code.contains('\'') && INTERPOLATION.is_match(code) {
        return true;
    }
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        // A newline is not what a backslash escapes, to the Ruby's regexp.
        if c == '\\'
            && let Some(escaped) = chars.next_if(|&next| next != '\n')
            && escaped != '\\'
        {
            return true;
        }
    }
    false
}

fn needs_capital_q(node: Node<'_>, code: &str) -> bool {
    code.contains('"')
        && (INTERPOLATION.is_match(code)
            || node.kind() == Kind::Str && double_quotes_required(code)
            || ESCAPED_QUOTE.is_match(code) && UNESCAPED_QUOTE.is_match(code))
}
