//! Adapted from RuboCop's `style/regexp_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{
    ConfigError, Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value,
};

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Slashes,
    PercentR,
    /// Slashes on one line, and `%r` on several.
    Mixed,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RegexpLiteral", |config| {
        let styles = [
            ("slashes", Style::Slashes),
            ("percent_r", Style::PercentR),
            ("mixed", Style::Mixed),
        ];
        let literals = config.for_cop("Style/PercentLiteralDelimiters");
        let literals = literals.get("PreferredDelimiters").and_then(Value::as_map);
        let preferred = literals.and_then(|literals| literals.get("%r")?.as_str());
        let mut preferred = preferred.unwrap_or_default().chars();
        let (Some(open), Some(close)) = (preferred.next(), preferred.next()) else {
            return Err(ConfigError("PreferredDelimiters has none for `%r`".into()));
        };
        let calls = config.for_cop("Style/MethodCallWithArgsParentheses");
        let calls = calls.get("EnforcedStyle").and_then(Value::as_str);
        Ok(RegexpLiteral {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            allows_slashes: config
                .get("AllowInnerSlashes")
                .is_some_and(Value::is_truthy),
            preferred: [open, close],
            omits_parentheses: calls == Some("omit_parentheses"),
        })
    })
}

struct RegexpLiteral {
    style: Style,
    allows_slashes: bool,
    preferred: [char; 2],
    omits_parentheses: bool,
}

impl Cop for RegexpLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let has_slashes = node.is_slash_literal();
        let has_bad_slash = !self.allows_slashes && parts(node).any(|part| part.contains('/'));
        let message = if has_slashes {
            let is_right = match self.style {
                Style::Slashes => !has_bad_slash,
                Style::PercentR => false,
                Style::Mixed => node.is_single_line() && !has_bad_slash,
            };
            if is_right || self.conflicts(node) {
                return;
            }
            "Use `%r` around regular expression."
        } else {
            let is_right = self.style == Style::PercentR
                || self.style == Style::Mixed && node.is_multiline()
                || has_bad_slash;
            if is_right || self.is_ambiguous_with_slashes(node) {
                return;
            }
            "Use `//` around regular expression."
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            self.correct(node, has_slashes, fixer, cx);
        });
    }
}

/// The code of each part that isn't an interpolation.
fn parts<'a>(node: Node<'a>) -> impl Iterator<Item = &'a str> {
    let parts = node.children().filter(|part| part.kind() == Kind::Str);
    parts.map(Node::source)
}

impl RegexpLiteral {
    /// `percent_r_delimiters_conflict?`: the regexp has such a bracket without its other
    /// half.
    fn conflicts(&self, node: Node<'_>) -> bool {
        let [open, close] = self.preferred;
        if !matches!(
            (open, close),
            ('(', ')') | ('[', ']') | ('{', '}') | ('<', '>')
        ) {
            return false;
        }
        let body: String = parts(node).collect();
        let (mut depth, mut chars) = (0i64, body.chars().peekable());
        while let Some(c) = chars.next() {
            if c == '\\' {
                chars.next_if(|next| *next != '\n');
            } else if c == open {
                depth += 1;
            } else if c == close {
                depth -= 1;
                if depth < 0 {
                    return true;
                }
            }
        }
        depth != 0
    }

    /// `allowed_omit_parentheses_with_percent_r_literal?`: `foo / a/` would divide.
    fn is_ambiguous_with_slashes(&self, node: Node<'_>) -> bool {
        let Some(call) = node.parent().filter(|parent| parent.kind().is_call()) else {
            return false;
        };
        let strings = node.children().filter(|part| part.kind() == Kind::Str);
        let content: String = strings.filter_map(Node::str_value).collect();
        let is_command = || {
            call.first_argument().is_some_and(|first| first.is(node))
                && !call.is_parenthesized()
                && !call.is_operator_method()
                && !call.is_setter_method()
        };
        self.omits_parentheses
            || content.starts_with([' ', '='])
            || content.starts_with(is_space) && is_command()
    }

    fn correct(&self, node: Node<'_>, has_slashes: bool, fixer: &mut Fixer, cx: &Cx<'_>) {
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        let [open, close] = match has_slashes {
            true => [
                format!("%r{}", self.preferred[0]),
                self.preferred[1].to_string(),
            ],
            false => ["/".into(), "/".into()],
        };
        let slash = |opening: &str| match opening {
            "/" | "%r/" => "\\/",
            _ => "/",
        };
        let (old, new) = (slash(cx.text(begin)), slash(&open));
        fixer.replace(begin, open);
        fixer.replace(end, close);

        let strings = || node.children().filter(|part| part.kind() == Kind::Str);
        let at = |string: Node<'_>, at: usize, size: usize| {
            let start = string.span().start + at as u32;
            Span::new(start, start + size as u32)
        };
        for string in strings() {
            for (index, _) in string.source().match_indices(old) {
                fixer.replace(at(string, index, old.len()), new);
            }
        }
        let delimiter = cx.text(begin).chars().next_back().filter(|_| !has_slashes);
        let Some(delimiter) = delimiter.filter(|c| !"/$*+.?^|()[]{}<>".contains(*c)) else {
            return;
        };
        for string in strings() {
            let mut chars = string.source().char_indices();
            while let Some((index, c)) = chars.next() {
                if c != '\\' || chars.next().is_none_or(|(_, c)| c != delimiter) {
                    continue;
                }
                let next = chars.clone().next().map(|(_, c)| c);
                let text = match delimiter {
                    '#' if next.is_some_and(|c| "{@$".contains(c)) => {
                        let is_extended = node.has_regexp_option('x');
                        if is_extended { "#\\" } else { "\\#" }.to_owned()
                    }
                    delimiter => delimiter.to_string(),
                };
                fixer.replace(at(string, index, 1 + delimiter.len_utf8()), text);
            }
        }
    }
}
