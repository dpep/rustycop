//! Adapted from RuboCop's `style/magic_comment_format.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::magic_comment::{Magic, MagicComment};
use crate::plugin::{
    Comment, ConfigError, Cop, CopConfig, CopDef, Cx, Interests, RubyRegex, Span, TokenKind, Value,
};
use std::borrow::Cow;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MagicCommentFormat", |config| {
        let styles = [("snake_case", ('-', '_')), ("kebab_case", ('_', '-'))];
        let (wrong, right) = EnforcedStyle::new(config, &styles)?.chosen();
        let names = Case::of(config, "DirectiveCapitalization")?;
        let case = match names {
            Some(Case::Lower) => "lower ",
            Some(Case::Upper) => "upper ",
            None => "",
        };
        let style = if right == '_' { "snake" } else { "kebab" };
        let keywords = Magic::ALL.map(|magic| format!("(?i-mx:{})", magic.keyword()));
        let keywords = keywords.join("|");
        let regex = |pattern: &str| RubyRegex::new(pattern).map_err(ConfigError);
        Ok(MagicCommentFormat {
            wrong,
            right,
            names,
            values: Case::of(config, "ValueCapitalization")?,
            message: format!("Prefer {case}{style} case for magic comments."),
            name: regex(&keywords)?,
            value: regex(&format!("(?:(?-mix:{keywords}): *)(.*?)(?=;|$)"))?,
        })
    })
}

struct MagicCommentFormat {
    /// The separators of words.
    wrong: char,
    right: char,
    names: Option<Case>,
    values: Option<Case>,
    message: String,
    name: RubyRegex,
    value: RubyRegex,
}

#[derive(Clone, Copy)]
enum Case {
    Lower,
    Upper,
}

impl Case {
    fn of(config: &CopConfig, option: &str) -> Result<Option<Self>, ConfigError> {
        match config.get(option) {
            None | Some(Value::Null | Value::Bool(false)) => Ok(None),
            Some(Value::Str(case) | Value::Symbol(case)) if case == "lowercase" => {
                Ok(Some(Self::Lower))
            }
            Some(Value::Str(case) | Value::Symbol(case)) if case == "uppercase" => {
                Ok(Some(Self::Upper))
            }
            Some(other) => {
                let message = format!("Unknown `{option}` {} selected!", other.inspect());
                Err(ConfigError(message))
            }
        }
    }

    fn apply(self, text: &str) -> String {
        match self {
            Self::Lower => text.to_lowercase(),
            Self::Upper => text.to_uppercase(),
        }
    }
}

impl Cop for MagicCommentFormat {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        if cx.root().is_none() || cx.comments().is_empty() {
            return;
        }
        let mut code = cx.tokens().iter();
        let code = code.find(|token| token.kind != TokenKind::Comment);
        let end = code.map_or(u32::MAX, |token| cx.line(token.span.start));
        for &comment in cx
            .comments()
            .iter()
            .take_while(|comment| comment.line < end)
        {
            if MagicComment::parse(cx.text(comment)).is_valid() {
                self.check(comment, cx);
            }
        }
    }
}

impl MagicCommentFormat {
    fn check(&self, comment: Comment, cx: &mut Cx<'_>) {
        // What is right as a whole has nothing wrong in it, which needs no search.
        let whole = cx.text(comment);
        let names = match self.fixed_name(whole) == whole {
            true => Vec::new(),
            false => places(&self.name, 0, comment, cx),
        };
        for name in names {
            let text = cx.text(name);
            let fixed = self.fixed_name(text);
            if fixed != text {
                cx.offense_with_fix(name, self.message.clone(), |fixer, _| {
                    fixer.replace(name, fixed);
                });
            }
        }
        let Some(case) = self.values.filter(|case| case.apply(whole) != whole) else {
            return;
        };
        for value in places(&self.value, 1, comment, cx) {
            let text = cx.text(value);
            let fixed = case.apply(text);
            if fixed != text {
                let case = match case {
                    Case::Lower => "lowercase",
                    Case::Upper => "uppercase",
                };
                let message = format!("Prefer {case} for magic comment values.");
                cx.offense_with_fix(value, message, |fixer, _| fixer.replace(value, fixed));
            }
        }
    }

    fn fixed_name<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let mut text: Cow<'t, str> = match self.names {
            Some(case) => case.apply(text).into(),
            None => text.into(),
        };
        if text.contains(self.wrong) {
            text = text
                .replace(self.wrong, self.right.encode_utf8(&mut [0; 4]))
                .into();
        }
        text
    }
}

/// What a group of each match covers.
fn places(pattern: &RubyRegex, group: usize, comment: Comment, cx: &Cx<'_>) -> Vec<Span> {
    let text = cx.text(comment);
    let (mut from, mut found) = (0, Vec::new());
    while let Some(groups) = pattern.captures_from(text, from) {
        let (Some((_, end)), Some((first, last))) = (groups[0], groups[group]) else {
            break;
        };
        from = end;
        let start = comment.span.start;
        found.push(Span::new(start + first as u32, start + last as u32));
    }
    found
}
