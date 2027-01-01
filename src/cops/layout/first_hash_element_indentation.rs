use crate::cops::support::alignment::arguments_have_fixed_indentation;
use crate::cops::support::hash_alignment_styles::HashStyle;
use crate::cops::support::multiline_element_indentation::{BaseKind, ElementIndentation, Place};
use crate::cops::support::util::{begins_its_line, same_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/FirstHashElementIndentation", |config| {
        let alignment = config.for_cop("Layout/HashAlignment");
        let is_separator =
            |option| alignment.get(option).and_then(Value::as_str) == Some("separator");
        Ok(FirstHashElementIndentation {
            indentation: ElementIndentation::new(config, "align_braces")?,
            arguments_are_fixed: arguments_have_fixed_indentation(config),
            colons_are_aligned: is_separator("EnforcedColonStyle"),
            rockets_are_aligned: is_separator("EnforcedHashRocketStyle"),
        })
    })
}

struct FirstHashElementIndentation {
    indentation: ElementIndentation,
    /// `Layout/ArgumentAlignment` indents by a fixed width.
    arguments_are_fixed: bool,
    /// By `Layout/HashAlignment`.
    colons_are_aligned: bool,
    rockets_are_aligned: bool,
}

impl Cop for FirstHashElementIndentation {
    fn interests(&self) -> Interests {
        Interests::new().multiline().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, hash: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(end)) = (hash.loc(Part::Begin), hash.loc(Part::End)) else {
            return;
        };
        let first = hash.pairs().next();
        if first.is_some_and(|first| same_line(cx, first, begin)) {
            return;
        }
        let first_to_check = first.filter(|&first| begins_its_line(cx, first));
        if first_to_check.is_none() && !begins_its_line(cx, end) {
            return;
        }
        let place = Place::of(hash, begin, !self.arguments_are_fixed, cx);
        if let Some(first) = first_to_check {
            let offset = self.offset(hash, first, cx);
            let message = |kind| self.message(kind);
            self.indentation
                .check_first(first, place, offset, cx, message, |fixer, by, cx| {
                    let alignment = self.indentation.alignment;
                    let line = first.first_line();
                    let value_line = first.pair_value().map_or(line, Node::first_line);
                    if value_line > line {
                        alignment.shift_lines(fixer, [line], by, cx);
                    } else {
                        alignment.shift(fixer, first, by, cx);
                    }
                });
        }
        self.indentation
            .check_closing_bracket(end, first, place, cx, brace_message);
    }
}

impl FirstHashElementIndentation {
    /// Where separators are in a column, the longest key has the indentation.
    fn offset(&self, hash: Node<'_>, first: Node<'_>, cx: &Cx<'_>) -> i64 {
        let is_aligned = if first.has_colon() {
            self.colons_are_aligned
        } else {
            self.rockets_are_aligned
        };
        if !is_aligned || !HashStyle::Separator.can_check(hash) {
            return 0;
        }
        let Some(first_key) = first.key().filter(|key| key.is_single_line()) else {
            return 0;
        };
        let length = |key: Node<'_>| i64::from(cx.source().chars(key.span()));
        let keys = hash.pairs().filter_map(Node::key);
        let longest = keys.filter(|key| key.is_single_line()).map(length).max();
        longest.map_or(0, |longest| longest - length(first_key))
    }

    fn message(&self, base: BaseKind) -> String {
        let width = self.indentation.alignment.width;
        let base = match base {
            BaseKind::Bracket => "the position of the opening brace",
            BaseKind::AfterParenthesis => "the first position after the preceding left parenthesis",
            BaseKind::ParentKey => "the parent hash key",
            BaseKind::StartOfLine => "the start of the line where the left curly brace is",
        };
        format!("Use {width} spaces for indentation in a hash, relative to {base}.")
    }
}

fn brace_message(base: BaseKind) -> String {
    let base = match base {
        BaseKind::Bracket => "left brace",
        BaseKind::AfterParenthesis => "first position after the preceding left parenthesis",
        BaseKind::ParentKey => "parent hash key",
        BaseKind::StartOfLine => "start of the line where the left brace is",
    };
    format!("Indent the right brace the same as the {base}.")
}
