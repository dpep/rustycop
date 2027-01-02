//! `Lint/Syntax`, which reports what stops every other cop.
//!
//! The wording follows rubocop-ast's `prism_parser.rb` and the parser gem's
//! `messages.rb` (both MIT, Copyright (c) Bozhidar Batsov, whitequark and
//! contributors).

use super::report::{Location, Report, Reported, location, sort};
use crate::cop::{Severity, Suppresses};
use crate::source::{Source, Span};
use crate::tree::Diagnostic;
use rustc_hash::FxHashSet;
use std::sync::Arc;

const NAME: &str = "Lint/Syntax";

/// For source that parses with errors. `ruby` is the configured target.
pub(crate) fn errors(
    source: &Source,
    errors: &[Diagnostic],
    ruby: (u8, u8),
    suppresses: Suppresses<'_>,
) -> Report {
    let mut seen = FxHashSet::default();
    let mut chars = source.char_cursor();
    let mut offenses = Vec::new();
    for error in errors {
        let (message, at) = describe(source, error);
        let at = visible(source, at);
        if !seen.insert(at) {
            continue;
        }
        let message = format!(
            "{message}\n(Using Ruby {}.{} parser; configure using `TargetRubyVersion` \
             parameter, under `AllCops`)",
            ruby.0, ruby.1
        );
        let suppressed = suppresses(NAME, source.line(at.start), source.line(at.end));
        let at = location(source, &mut chars, Some(at));
        offenses.push(offense(message, at, suppressed));
    }
    sort(&mut offenses);
    Report {
        offenses,
        ..Report::default()
    }
}

/// For a file whose bytes aren't text.
pub(crate) fn unreadable(message: String) -> Report {
    Report {
        offenses: vec![offense(message, Location::FILE, false)],
        ..Report::default()
    }
}

fn offense(message: String, at: Location, suppressed: bool) -> Reported {
    Reported {
        cop: Arc::from(NAME),
        message: message.into(),
        severity: Severity::Fatal,
        at,
        suppressed,
        correctable: false,
        corrected: false,
        correction: None,
    }
}

/// An empty range can't be underlined, so it takes in a neighbour.
fn visible(source: &Source, at: Span) -> Span {
    let text = source.text();
    if !at.is_empty() {
        return at;
    }
    let (before, after) = text.split_at(at.start as usize);
    if let Some(next) = after.chars().next() {
        return Span::new(at.start, at.start + next.len_utf8() as u32);
    }
    let last = before.chars().next_back().map_or(0, char::len_utf8);
    Span::new(at.start - last as u32, at.end)
}

fn describe(source: &Source, error: &Diagnostic) -> (String, Span) {
    let mut at = error.span;
    let end = source.text().len() as u32;
    match error.kind.as_str() {
        "begin_lonely_else" => at.end = at.start + 4,
        "incomplete_variable_class"
        | "incomplete_variable_class_3_3"
        | "incomplete_variable_instance"
        | "incomplete_variable_instance_3_3" => {
            at.end = (at.end + 1).min(end);
            at = source.whole_characters(at);
        }
        _ => {}
    }
    let name = source.slice(at);
    let message = match error.kind.as_str() {
        "argument_block_multi" => "both block argument and literal block are passed",
        "argument_formal_constant" => "formal argument cannot be a constant",
        "argument_formal_class" => "formal argument cannot be a class variable",
        "argument_formal_global" => "formal argument cannot be a global variable",
        "argument_formal_ivar" => "formal argument cannot be an instance variable",
        "argument_no_forwarding_amp" => "no anonymous block parameter",
        "argument_no_forwarding_star" => "no anonymous rest parameter",
        "argument_no_forwarding_star_star" => "no anonymous keyword rest parameter",
        "begin_lonely_else" => "else without rescue is useless",
        "class_name" | "module_name" => "class or module name must be a constant literal",
        "class_in_method" => "class definition in method body",
        "def_endless_setter" => "setter method cannot be defined in an endless method definition",
        "embdoc_term" => {
            "embedded document meets end of file (and they embark on a romantic journey)"
        }
        "incomplete_variable_class" | "incomplete_variable_class_3_3" => {
            return (
                format!("`{name}' is not allowed as a class variable name"),
                at,
            );
        }
        "incomplete_variable_instance" | "incomplete_variable_instance_3_3" => {
            return (
                format!("`{name}' is not allowed as an instance variable name"),
                at,
            );
        }
        "invalid_variable_global" | "invalid_variable_global_3_3" => {
            return (
                format!("`{name}' is not allowed as a global variable name"),
                at,
            );
        }
        "module_in_method" => "module definition in method body",
        "numbered_parameter_ordinary" => "ordinary parameter is defined",
        "numbered_parameter_outer_scope" => "numbered parameter is already used in an outer scope",
        "parameter_circular" => return (format!("circular argument reference {name}"), at),
        "parameter_name_repeat" => "duplicate argument name",
        "parameter_numbered_reserved" => {
            return (format!("{name} is reserved for numbered parameter"), at);
        }
        "regexp_unknown_options" => {
            let options = name.get(1..).unwrap_or("");
            return (format!("unknown regexp options: {options}"), at);
        }
        "singleton_for_literals" => "cannot define a singleton method for a literal",
        "string_literal_eof" => "unterminated string meets end of file",
        "unexpected_token_ignore" => return (format!("unexpected token {name}"), at),
        "write_target_in_method" => "dynamic constant assignment",
        _ => &error.message,
    };
    (message.to_owned(), at)
}
