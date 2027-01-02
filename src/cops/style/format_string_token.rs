//! Adapted from RuboCop's `style/format_string_token.rb` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::format_string::{Style, Token};
use crate::cops::support::nodes_at::nodes_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Span, Value};

trait Described {
    fn description(self) -> &'static str;
}

impl Described for Style {
    fn description(self) -> &'static str {
        match self {
            Style::Annotated => "annotated tokens (like `%<foo>s`)",
            Style::Template => "template tokens (like `%{foo}`)",
            Style::Unannotated => "unannotated tokens (like `%s`)",
        }
    }
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FormatStringToken", |config| {
        let styles = [
            ("annotated", Style::Annotated),
            ("template", Style::Template),
            ("unannotated", Style::Unannotated),
        ];
        Ok(FormatStringToken {
            style: EnforcedStyle::new(config, &styles)?,
            max_unannotated: config.limit("MaxUnannotatedPlaceholdersAllowed")?,
            is_conservative: matches!(
                config.get("Mode"),
                Some(Value::Str(mode) | Value::Symbol(mode)) if mode == "conservative"
            ),
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct FormatStringToken {
    style: EnforcedStyle<Style>,
    max_unannotated: i64,
    is_conservative: bool,
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for FormatStringToken {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    /// Few strings have a `%`.
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let text = cx.source().text().as_bytes();
        let percents = memchr::memchr_iter(b'%', text).filter(|at| {
            let next = text.get(at + 1).copied();
            next.is_some_and(|next| b" #0+-.*<{123456789bBdiouxXeEfgGaAcps".contains(&next))
        });
        let percents: Vec<u32> = percents.map(|at| at as u32).collect();
        for string in nodes_at(cx, Kind::Str, &percents) {
            self.check_string(string, cx);
        }
    }
}

impl FormatStringToken {
    fn check_string<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let has_percent = match node.value() {
            Some(Literal::Str(text)) => text.contains('%'),
            Some(Literal::Bytes(text)) => text.contains(&b'%'),
            _ => false,
        };
        if !has_percent || node.source() == "__FILE__" {
            return;
        }
        let contents = contents(node);
        let mut tokens = Token::all(cx.text(contents));
        if tokens.is_empty() || self.is_allowed_place(node) {
            return;
        }
        let is_format = is_formatted(node);
        tokens.retain(|token| {
            is_format || token.style != Style::Unannotated && !self.is_conservative
        });
        let is_allowed = tokens.iter().all(|token| token.style == Style::Unannotated)
            && (tokens.len() as i64 <= self.max_unannotated
                || tokens.iter().any(|token| !self.can_correct(token)));
        if is_allowed {
            return;
        }
        for token in tokens {
            self.check(node, &token, contents.start, is_format, cx);
        }
    }

    fn is_allowed_place(&self, node: Node<'_>) -> bool {
        let mut call = None;
        for around in node.ancestors() {
            match around.kind() {
                Kind::Xstr | Kind::Regexp => return true,
                Kind::Send if call.is_none() => call = around.method_name(),
                _ => {}
            }
        }
        call.is_some_and(|name| self.methods.allow(name) || self.patterns.allow(name))
    }

    /// `correctable_sequence?`
    fn can_correct(&self, token: &Token<'_>) -> bool {
        token.kind == Some("s") || self.style.chosen() != Style::Template
    }

    fn check<'a>(
        &self,
        node: Node<'a>,
        token: &Token<'a>,
        start: u32,
        is_format: bool,
        cx: &mut Cx<'a>,
    ) {
        let style = self.style.chosen();
        if token.style == style {
            self.style.correct_style_detected(cx);
            return;
        }
        if !self.can_correct(token) {
            return;
        }
        self.style.unexpected_style_detected(token.style, cx);
        let (wanted, found) = (style.description(), token.style.description());
        let message = format!("Prefer {wanted} over {found}.");
        let at = Span::new(start + token.start as u32, start + token.end as u32);
        let is_in_format = is_format || {
            let mut around = node
                .ancestors()
                .filter(|around| around.kind() == Kind::Dstr);
            around.any(is_formatted)
        };
        cx.offense_with_fix(at, message, |fixer, _| {
            if let Some(name) = token.name.filter(|_| is_in_format) {
                let Token {
                    flags,
                    width,
                    precision,
                    ..
                } = token;
                match style {
                    Style::Annotated => {
                        let kind = match token.style {
                            Style::Template => "s",
                            _ => token.kind.unwrap_or_default(),
                        };
                        fixer.replace(at, format!("%<{name}>{flags}{width}{precision}{kind}"));
                    }
                    Style::Template => {
                        fixer.replace(at, format!("%{flags}{width}{precision}{{{name}}}"));
                    }
                    Style::Unannotated => {}
                }
            }
        });
    }
}

/// `str_contents`
fn contents(node: Node<'_>) -> Span {
    if let Some(body) = node.loc(Part::HeredocBody) {
        return body;
    }
    let at = node.span();
    match node.loc(Part::Begin) {
        Some(_) => Span::new(at.start + 1, (at.end - 1).max(at.start + 1)),
        None => at,
    }
}

/// `format_string_in_typical_context?`
fn is_formatted(node: Node<'_>) -> bool {
    let Some(call) = node.parent().filter(|parent| parent.kind() == Kind::Send) else {
        return false;
    };
    // RuboCop compares by value.
    let is_it = |other: Option<Node<'_>>| other.is_some_and(|other| other.same_code(node));
    match call.method_name() {
        Some("format" | "sprintf" | "printf") => is_it(call.first_argument()),
        Some("%") => is_it(call.receiver()) && call.arguments().count() == 1,
        _ => false,
    }
}
