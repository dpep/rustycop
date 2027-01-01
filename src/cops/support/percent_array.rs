//! Arrays of words or symbols in percent syntax or in brackets: RuboCop's `ArrayMinSize`,
//! `PercentArray` and `PercentLiteralCorrector`.

use super::configurable_enforced_style::EnforcedStyle;
use super::preferred_delimiters::PreferredDelimiters;
use super::util::{double_quotes_required, inspect, is_space};
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Literal, Node, Part, Span};

pub struct PercentArrays {
    wants_percent: bool,
    min_size: usize,
    delimiters: PreferredDelimiters,
    /// `w` or `i`.
    letter: char,
    items: &'static str,
}

impl PercentArrays {
    /// # Errors
    /// On an invalid style, or invalid `PreferredDelimiters`.
    pub fn new(config: &CopConfig, letter: char, items: &'static str) -> Result<Self, ConfigError> {
        let styles = [("percent", true), ("brackets", false)];
        let min_size = config.minimum("MinSize")?;
        Ok(Self {
            wants_percent: EnforcedStyle::new(config, &styles)?.chosen(),
            min_size: usize::try_from(min_size).unwrap_or(0),
            delimiters: PreferredDelimiters::new(config)?,
            letter,
            items,
        })
    }

    /// `check_bracketed_array`, for one whose items could be written with percent syntax.
    pub fn check_bracketed<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let size = node.children().count();
        if size < self.min_size || has_comments(node, cx) || is_ambiguous_with_block(node) {
            return;
        }
        cx.array_style_detected(false, size as u32);
        if !self.wants_percent {
            return;
        }
        let (letter, upper) = (self.letter, self.letter.to_ascii_uppercase());
        let message = format!(
            "Use `%{letter}` or `%{upper}` for an array of {}.",
            self.items
        );
        cx.offense_with_fix(node, message, |fixer, cx| match self.percent(node, cx) {
            Some(code) => fixer.replace(node, code),
            None => cx.hand_over("unusual delimiters or characters"),
        });
    }

    /// `check_percent_array`. `literal` writes one item that has no interpolation.
    pub fn check_percent<'a>(
        &self,
        node: Node<'a>,
        needs_brackets: bool,
        literal: impl Fn(&str) -> String,
        cx: &mut Cx<'a>,
    ) {
        cx.array_style_detected(true, node.children().count() as u32);
        if self.wants_percent && !needs_brackets {
            return;
        }
        if needs_brackets {
            cx.no_acceptable_style();
        }
        let Some(code) = self.brackets(node, literal, cx) else {
            return cx.hand_over("an item that isn't UTF-8");
        };
        let preferred = match code.contains('\n') {
            true => "an array literal `[...]`".to_owned(),
            false => format!("`{code}`"),
        };
        let message = format!("Use {preferred} for an array of {}.", self.items);
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, code));
    }

    /// `build_bracketed_array`
    fn brackets(
        &self,
        node: Node<'_>,
        literal: impl Fn(&str) -> String,
        cx: &Cx<'_>,
    ) -> Option<String> {
        if has_bytes(node, cx) {
            return None;
        }
        let items: Vec<Node<'_>> = node.children().collect();
        let ([first, ..], [.., last]) = (&items[..], &items[..]) else {
            return Some("[]".into());
        };
        let between = match items.get(1) {
            Some(second) => cx.text(Span::new(first.span().end, item_start(*second))),
            None => " ",
        };
        let mut codes = Vec::new();
        for item in &items {
            codes.push(match item.kind() {
                Kind::Dstr | Kind::Dsym => {
                    let colon = if item.kind() == Kind::Dsym { ":" } else { "" };
                    format!("{colon}{}", interpolated(*item)?)
                }
                _ => literal(text_of(*item)?),
            });
        }
        let (begin, end) = (node.loc(Part::Begin)?, node.loc(Part::End)?);
        let before = cx.text(Span::new(begin.end, item_start(*first)));
        let after = cx.text(Span::new(last.span().end, end.start));
        let codes = codes.join(&format!(",{between}"));
        Some(format!("[{before}{codes}{after}]"))
    }

    /// The array in percent syntax.
    fn percent(&self, node: Node<'_>, cx: &Cx<'_>) -> Option<String> {
        if has_bytes(node, cx) {
            return None;
        }
        let texts: Option<Vec<&str>> = node.children().map(text_of).collect();
        let texts = texts?;
        let escapes = texts.iter().any(|text| needs_escaping(text));
        let letter = match escapes {
            true => self.letter.to_ascii_uppercase(),
            false => self.letter,
        };
        let pair = self.delimiters.get(&format!("%{letter}"))?;
        // `gsub` gives these a meaning after a backslash.
        if pair
            .iter()
            .any(|c| c.is_alphanumeric() || "\\&'`+".contains(*c))
        {
            return None;
        }
        let item = |text: &str| {
            let text = match escapes {
                true => escaped(text),
                false => text.to_owned(),
            };
            escape_delimiters(text, pair)
        };
        let mut contents = String::new();
        if node.is_multiline() {
            let mut line = node.first_line();
            for (n, (word, text)) in node.children().zip(&texts).enumerate() {
                if word.first_line() != line {
                    // What is on the lines since, comments too, up to the same code.
                    let lines = cx.source().line_span(line + 1).start
                        ..cx.source().line_span(word.first_line()).end;
                    let gap = cx.text(Span::new(lines.start, lines.end.min(node.span().end)));
                    let gap = gap.split(word.source()).next().unwrap_or_default();
                    contents.push('\n');
                    contents.push_str(gap);
                } else if n > 0 {
                    contents.push(' ');
                }
                contents.push_str(&item(text));
                line = word.last_line();
            }
            let source = node.source();
            let last = source.rsplit('\n').next().unwrap_or_default();
            let code = last.trim_start_matches(is_space);
            // It can be the end of a string above, as RuboCop has it.
            if code.starts_with(']') {
                let space = &last[..last.len() - code.len()];
                contents.push('\n');
                contents.push_str(space);
            }
        } else {
            let items: Vec<String> = texts.iter().map(|text| item(text)).collect();
            contents = items.join(" ");
        }
        Some(format!("%{letter}{}{contents}{}", pair[0], pair[1]))
    }
}

/// Ruby inspects letters as bytes in a file that is binary.
fn has_bytes(node: Node<'_>, cx: &Cx<'_>) -> bool {
    cx.source().is_binary() && !node.source().is_ascii()
}

/// `comments_in_array?`, which leaves out the last line.
fn has_comments(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let lines = node.first_line()..node.last_line();
    !lines.is_empty() && {
        let start = cx.source().line_span(lines.start).start;
        let end = cx.source().line_span(lines.end).start;
        !cx.comments_in(Span::new(start, end)).is_empty()
    }
}

/// `invalid_percent_array_context?`: in `foo %w[a] { }` the block would be the array's.
fn is_ambiguous_with_block(node: Node<'_>) -> bool {
    node.parent().is_some_and(|call| {
        call.kind() == Kind::Send
            && call.has_block()
            && !call.is_parenthesized()
            && call.arguments().any(|argument| argument.same_code(node))
    })
}

/// The value of a string or a symbol. `None` if it isn't UTF-8.
fn text_of(item: Node<'_>) -> Option<&str> {
    match item.value() {
        Some(Literal::Str(text)) => Some(text),
        Some(_) => None,
        None => item.name(),
    }
}

/// The parser leaves the `#` out of `#@foo` at the start of an item.
fn item_start(item: Node<'_>) -> u32 {
    let first = item.first_child();
    let is_short = first.is_some_and(|first| !first.is_any(&[Kind::Str, Kind::Begin]));
    item.span().start - u32::from(is_short)
}

/// `build_interpolated_string_literal`
fn interpolated(item: Node<'_>) -> Option<String> {
    let mut code = String::from("\"");
    for part in item.children() {
        match part.kind() {
            Kind::Str => {
                let text = inspect(part.str_value()?);
                code.push_str(&text[1..text.len() - 1]);
            }
            Kind::Begin => code.push_str(part.source()),
            _ => code.push_str(&format!("#{{{}}}", part.source())),
        }
    }
    code.push('"');
    Some(code)
}

/// `escape_string`
fn escaped(text: &str) -> String {
    let inspected = inspect(text);
    inspected[1..inspected.len() - 1].replace("\\\"", "\"")
}

fn needs_escaping(text: &str) -> bool {
    !text
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && double_quotes_required(&escaped(text))
}

fn escape_delimiters(text: String, [open, close]: [char; 2]) -> String {
    if open != close && text.matches(open).count() == text.matches(close).count() {
        return text;
    }
    let text = text.replace(open, &format!("\\{open}"));
    text.replace(close, &format!("\\{close}"))
}
