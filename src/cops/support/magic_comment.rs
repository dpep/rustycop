//! Comments that set something for the file: RuboCop's `MagicComment`.

use super::util::{has_word, is_space};
use crate::plugin::{Cx, RubyRegex};
use std::sync::LazyLock;

/// What a magic comment can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Magic {
    Encoding,
    FrozenStringLiteral,
    RbsInline,
    WarnIndent,
    ShareableConstantValue,
    Typed,
}

impl Magic {
    pub const ALL: [Magic; 6] = [
        Magic::Encoding,
        Magic::FrozenStringLiteral,
        Magic::RbsInline,
        Magic::WarnIndent,
        Magic::ShareableConstantValue,
        Magic::Typed,
    ];

    /// As a pattern.
    pub fn keyword(self) -> &'static str {
        match self {
            Magic::Encoding => "(?:en)?coding",
            Magic::FrozenStringLiteral => "frozen[_-]string[_-]literal",
            Magic::RbsInline => "rbs_inline",
            Magic::WarnIndent => "warn[_-]indent",
            Magic::ShareableConstantValue => "shareable[_-]constant[_-]value",
            Magic::Typed => "typed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// `# -*- coding: utf-8; frozen_string_literal: true -*-`
    Emacs,
    /// `# vim: filetype=ruby, fileencoding=utf-8`
    Vim,
    /// `# frozen_string_literal: true`
    Simple,
}

/// A comment, or any line, read as a magic one.
#[derive(Clone, Copy, Debug)]
pub struct MagicComment<'a> {
    text: &'a str,
    form: Form,
    /// What an editor's comment has between its markers.
    settings: &'a str,
}

const TOKEN: &str = r"[[:alnum:]\-_]+";

fn regex(pattern: &str) -> RubyRegex {
    RubyRegex::new(pattern).expect("the pattern is fixed")
}

impl<'a> MagicComment<'a> {
    pub fn parse(text: &'a str) -> Self {
        let (form, settings) = if let Some(settings) = emacs_settings(text) {
            (Form::Emacs, settings)
        } else if let Some(settings) = vim_settings(text) {
            (Form::Vim, settings)
        } else {
            (Form::Simple, "")
        };
        Self {
            text,
            form,
            settings,
        }
    }

    /// The value as written, or in lower case if the comment is an editor's.
    pub fn value(&self, magic: Magic) -> Option<String> {
        match (self.form, magic) {
            (Form::Simple, _) => self.simple_value(magic).map(str::to_owned),
            (Form::Vim, Magic::Encoding) if self.tokens().count() < 2 => None,
            (Form::Vim, Magic::Encoding)
            | (
                Form::Emacs,
                Magic::Encoding
                | Magic::FrozenStringLiteral
                | Magic::WarnIndent
                | Magic::ShareableConstantValue,
            ) => self.editor_value(magic),
            _ => None,
        }
    }

    /// Whether it sets this. RuboCop counts `rbs_inline` only with a known value.
    pub fn is_specified(&self, magic: Magic) -> bool {
        match self.value(magic) {
            Some(value) if magic == Magic::RbsInline => {
                matches!(value.as_str(), "enabled" | "disabled")
            }
            value => value.is_some(),
        }
    }

    /// `any?`
    pub fn is_any(&self) -> bool {
        Magic::ALL.into_iter().any(|magic| self.is_specified(magic))
    }

    /// `valid?`: a comment without space before it, and not the whole line of one.
    pub fn is_valid(&self) -> bool {
        self.text.starts_with('#') && self.is_any()
    }

    /// `frozen_string_literal`, when it is `true` or `false` in any case.
    pub fn frozen_string_literal(&self) -> Option<bool> {
        match self
            .value(Magic::FrozenStringLiteral)?
            .to_lowercase()
            .as_str()
        {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    /// `without`: the comment with this taken out, which may leave nothing.
    pub fn without(&self, magic: Magic) -> String {
        if self.form == Form::Simple {
            let pattern = regex(&format!(r"(?i)\A#\s*{}", magic.keyword()));
            let text = if pattern.is_match(self.text) {
                ""
            } else {
                self.text
            };
            return text.to_owned();
        }
        let pattern = regex(&format!(r"\A{}", self.keyword(magic)));
        let rest: Vec<&str> = self.tokens().filter(|t| !pattern.is_match(t)).collect();
        match (self.form, rest.is_empty()) {
            (_, true) => String::new(),
            (Form::Vim, _) => format!("# vim: {}", rest.join(", ")),
            _ => format!("# -*- {} -*-", rest.join(";")),
        }
    }

    /// `new_frozen_string_literal`: a comment of the same form that sets just this.
    pub fn new_frozen_string_literal(&self, value: bool) -> String {
        match self.form {
            Form::Emacs => format!("# -*- frozen_string_literal: {value} -*-"),
            _ => format!("# frozen_string_literal: {value}"),
        }
    }

    fn keyword(&self, magic: Magic) -> &'static str {
        match (self.form, magic) {
            (Form::Vim, Magic::Encoding) => "fileencoding",
            _ => magic.keyword(),
        }
    }

    fn tokens(&self) -> impl Iterator<Item = &'a str> {
        let separator = if self.form == Form::Vim { ", " } else { ";" };
        self.settings
            .split(separator)
            .map(|token| token.trim_matches(is_space))
    }

    fn editor_value(&self, magic: Magic) -> Option<String> {
        let operator = if self.form == Form::Vim { '=' } else { ':' };
        let keyword = self.keyword(magic);
        let pattern = regex(&format!(r"\A{keyword}\s*{operator}\s*{TOKEN}\z"));
        let token = self.tokens().find(|token| pattern.is_match(token))?;
        Some(after_last(token, operator).to_lowercase())
    }

    fn simple_value(&self, magic: Magic) -> Option<&'a str> {
        static PATTERNS: LazyLock<[RubyRegex; 6]> = LazyLock::new(|| {
            Magic::ALL.map(|magic| {
                let keyword = magic.keyword();
                regex(&match magic {
                    Magic::Encoding => format!(
                        r"(?i)\A\s*#\s*(?:frozen_string_literal:\s*(?:true|false))?\s*{keyword}: {TOKEN}"
                    ),
                    _ => format!(r"(?i)\A\s*#\s*{keyword}:\s*{TOKEN}\s*\z"),
                })
            })
        });
        // As nearly all of these are written.
        if magic == Magic::FrozenStringLiteral
            && let Some(value) = self.text.strip_prefix("# frozen_string_literal: ")
            && !value.is_empty()
            && value.bytes().all(|byte| byte.is_ascii_lowercase())
        {
            return Some(value);
        }
        // Most comments are none of these, which one word shows. `ſ` is an `s` too.
        let code = self.text.trim_start_matches(is_space).strip_prefix('#')?;
        let code = code.trim_start_matches(is_space);
        let word = match magic {
            Magic::Encoding => "coding",
            Magic::FrozenStringLiteral => "frozen",
            Magic::RbsInline => "rbs_inline",
            Magic::WarnIndent => "warn",
            Magic::ShareableConstantValue => "shareable",
            Magic::Typed => "typed",
        };
        let has_it = match magic {
            Magic::Encoding => has_word(code, word),
            _ => has_word(code.get(..word.len()).unwrap_or(""), word),
        };
        if !has_it && !code.contains('ſ') {
            return None;
        }
        let (start, end) = PATTERNS[magic as usize].find_from(self.text, 0)?;
        Some(after_last(&self.text[start..end], ':'))
    }
}

/// The value, which has no operator in it.
fn after_last(setting: &str, operator: char) -> &str {
    let value = setting.rsplit(operator).next().unwrap_or(setting);
    value.trim_matches(is_space)
}

/// The first line with something between two `-*-`.
fn emacs_settings(text: &str) -> Option<&str> {
    memchr::memmem::find(text.as_bytes(), b"-*-")?;
    text.split('\n').find_map(|line| {
        let start = line.find("-*-")? + 3;
        let settings = &line[start..];
        settings
            .rfind("-*-")
            .filter(|&end| end > 0)
            .map(|end| &settings[..end])
    })
}

fn vim_settings(text: &str) -> Option<&str> {
    memchr::memmem::find(text.as_bytes(), b"vim:")?;
    static VIM: LazyLock<RubyRegex> = LazyLock::new(|| regex(r"#\s*vim:\s*(?=.)"));
    let (_, start) = VIM.find_from(text, 0)?;
    text[start..].split('\n').next()
}

/// `leading_comment_lines`: the lines above the first code.
pub fn leading_comment_lines<'a>(cx: &Cx<'a>) -> impl Iterator<Item = &'a str> + use<'a> {
    let source = cx.source();
    let count = first_code(cx).map_or(source.code_line_count(), |code| source.line(code) - 1);
    (1..=count).map(|line| source.line_text(line))
}

/// Where the first token that isn't a comment starts.
fn first_code(cx: &Cx<'_>) -> Option<u32> {
    let text = cx.source().text();
    let mut comments = cx.comments().iter();
    let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
    loop {
        let rest = text[at..].trim_start_matches(is_space);
        at = text.len() - rest.len();
        if rest.starts_with("\\\n") {
            at += 2;
            continue;
        }
        match comments.next() {
            Some(comment) if comment.span.start as usize == at => at = comment.span.end as usize,
            _ => break,
        }
    }
    let end = cx
        .source()
        .data_start()
        .map_or(text.len(), |end| end as usize);
    (at < end).then_some(at as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Magic::*;

    fn all(text: &str) -> Vec<(Magic, String)> {
        let comment = MagicComment::parse(text);
        let values = Magic::ALL.map(|magic| comment.value(magic).map(|value| (magic, value)));
        values.into_iter().flatten().collect()
    }

    /// Recorded from RuboCop 1.93.0.
    #[test]
    #[rustfmt::skip]
    fn comments_are_read_as_rubocop_does() {
        type Values = &'static [(Magic, &'static str)];
        let cases: &[(&str, Values, bool, &str)] = &[
            ("# frozen_string_literal: true", &[(FrozenStringLiteral, "true")], true, ""),
            ("#frozen-string_LITERAL:TRUE  ", &[(FrozenStringLiteral, "TRUE")], true, ""),
            ("  # Frozen_String_Literal: x-1", &[(FrozenStringLiteral, "x-1")], true, "  # Frozen_String_Literal: x-1"),
            ("# frozen_string_literal: true # x", &[], false, ""),
            ("# frozen_string_literal: true encoding: utf-8", &[(Encoding, "utf-8")], true, ""),
            ("# Encoding: UTF-8 and more", &[(Encoding, "UTF-8")], true, "# Encoding: UTF-8 and more"),
            ("# encoding:utf-8", &[], false, "# encoding:utf-8"),
            ("#!coding: a", &[], false, "#!coding: a"),
            ("# -*- encoding: UTF-8; frozen_string_literal: True -*-", &[(Encoding, "utf-8"), (FrozenStringLiteral, "true")], true, "# -*- encoding: UTF-8 -*-"),
            ("# -*- coding : x ; warn-indent: true -*- -*-", &[(Encoding, "x")], true, "# -*- coding : x;warn-indent: true -*- -*-"),
            ("# -*--*-", &[], false, "# -*--*-"),
            ("-*- typed: true -*-", &[], false, "# -*- typed: true -*-"),
            ("# vim: filetype=ruby, fileencoding=ASCII-8bit", &[(Encoding, "ascii-8bit")], true, "# vim: filetype=ruby, fileencoding=ASCII-8bit"),
            ("# vim: fileencoding=utf-8", &[], false, "# vim: fileencoding=utf-8"),
            ("# vim:ft=a,fileencoding=b, x", &[], false, "# vim: ft=a,fileencoding=b, x"),
            ("# typed: strict", &[(Typed, "strict")], true, "# typed: strict"),
            ("# rbs_inline: enabled", &[(RbsInline, "enabled")], true, "# rbs_inline: enabled"),
            ("# rbs_inline: on", &[(RbsInline, "on")], false, "# rbs_inline: on"),
            ("# shareable_constant_value: literal", &[(ShareableConstantValue, "literal")], true, "# shareable_constant_value: literal"),
            ("# warn_indent: é", &[(WarnIndent, "é")], true, "# warn_indent: é"),
            ("# warn past", &[], false, "# warn past"),
            ("# ſhareable_constant_value: none", &[(ShareableConstantValue, "none")], true, "# ſhareable_constant_value: none"),
        ];
        for (text, values, any, without) in cases {
            let comment = MagicComment::parse(text);
            let expected: Vec<_> = values.iter().map(|(m, v)| (*m, (*v).to_owned())).collect();
            assert_eq!(all(text), expected, "{text}");
            assert_eq!(comment.is_any(), *any, "{text}");
            assert_eq!(comment.without(FrozenStringLiteral), *without, "{text}");
        }
    }
}
