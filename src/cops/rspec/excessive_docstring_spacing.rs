//! Adapted from rubocop-rspec's `rspec/excessive_docstring_spacing.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex, Span};
use std::borrow::Cow;
use std::sync::LazyLock;

const MSG: &str = "Excessive whitespace.";

static EXCESSIVE: LazyLock<RubyRegex> = LazyLock::new(|| {
    let literal = r"/\A[[:blank:]]|[[:blank:]]\z|[^[[:space:]]][[:blank:]]{2,}[^[[:blank:]]]/";
    RubyRegex::from_literal(literal).expect("the pattern is fixed")
});

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/ExcessiveDocstringSpacing", |config| {
        Ok(ExcessiveDocstringSpacing {
            language: Language::new(config)?,
        })
    })
}

struct ExcessiveDocstringSpacing {
    language: Language,
}

impl Cop for ExcessiveDocstringSpacing {
    fn interests(&self) -> Interests {
        let language = &self.language;
        let names = language
            .examples
            .iter()
            .chain(language.example_groups.iter());
        Interests::new().sends(&names.collect::<Vec<&str>>())
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(description) = node.first_argument().filter(|it| is_description(*it)) else {
            return;
        };
        if !is_on_rspec(node) || description.is_heredoc() {
            return;
        }
        let Some(text) = text(description) else {
            return cx.hand_over("RuboCop fails on a description that isn't valid UTF-8");
        };
        if !may_be_excessive(&text) || !EXCESSIVE.is_match(&text) {
            return;
        }
        let last = description.source().chars().next_back();
        let Span { start, end } = description.span();
        let docstring = Span::new(start + 1, end - last.map_or(0, char::len_utf8) as u32);
        cx.offense_with_fix(docstring, MSG, |fixer, cx| {
            if cx.text(docstring) == text {
                fixer.replace(docstring, stripped(&text));
            }
        });
    }
}

fn is_description(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Str => true,
        // Interpolation at the start counts if there is a symbol in it.
        Kind::Dstr => node.first_child().is_some_and(|start| {
            start.is_any(&[Kind::Str, Kind::Dstr])
                || start.each_node().any(|it| it.kind() == Kind::Sym)
        }),
        _ => false,
    }
}

/// Its value, with interpolation as written.
fn text(node: Node<'_>) -> Option<Cow<'_, str>> {
    match node.kind() {
        Kind::Dstr => node
            .children()
            .map(text)
            .collect::<Option<String>>()
            .map(Cow::Owned),
        Kind::Str => node.str_value().map(Cow::Borrowed),
        Kind::Sym => node.name().map(Cow::Borrowed),
        _ => Some(Cow::Borrowed(node.source())),
    }
}

/// Costs less to see than the pattern.
fn may_be_excessive(text: &str) -> bool {
    let is_blank = |byte: u8| !byte.is_ascii() || is_blank(char::from(byte));
    let bytes = text.as_bytes();
    bytes.first().copied().is_some_and(is_blank)
        || bytes.last().copied().is_some_and(is_blank)
        || bytes
            .windows(2)
            .any(|two| is_blank(two[0]) && is_blank(two[1]))
}

/// `[[:blank:]]`
fn is_blank(c: char) -> bool {
    matches!(
        c,
        '\t' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

/// `strip_excessive_whitespace`
fn stripped(text: &str) -> String {
    let mut words = String::with_capacity(text.len());
    let mut blanks = text.chars().peekable();
    while let Some(c) = blanks.next() {
        let mut is_row = false;
        while is_blank(c) && blanks.next_if(|next| is_blank(*next)).is_some() {
            is_row = true;
        }
        words.push(if is_row { ' ' } else { c });
    }
    words.trim_matches(is_blank).to_owned()
}
