//! Offenses as RuboCop prints them: sorted, and counted in characters.

use crate::cop::{Allowed, Found, Severity};
use crate::engine::{ActiveCop, Round};
use crate::source::{CharCursor, Source, Span};
use std::borrow::Cow;
use std::sync::Arc;

/// What linting one file found.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Report {
    /// In RuboCop's order.
    pub offenses: Vec<Reported>,
    /// Cops that panicked. Their other offenses still count.
    pub errors: Vec<CopError>,
    /// Cops that have to run in Ruby on this file. Nothing of theirs is above.
    pub handed_over: Vec<HandedOver>,
    /// What cops noted of settings that would have allowed this file.
    pub allowed: Vec<(Arc<str>, Allowed)>,
    pub(crate) round: Round,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Reported {
    pub cop: Arc<str>,
    pub message: Cow<'static, str>,
    pub severity: Severity,
    pub at: Location,
    /// A directive covers it. RuboCop leaves it out of ordinary output.
    pub suppressed: bool,
    pub correctable: bool,
    /// This run applied its correction.
    pub corrected: bool,
    /// There can be one even when the offense doesn't count as correctable.
    pub correction: Option<Correction>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Correction {
    pub safe: bool,
    /// In RuboCop's order.
    pub edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Edit {
    pub at: Location,
    pub replacement: String,
}

/// A range as `rubocop -f json` gives it, in characters. Lines and columns
/// count from 1 and include the last one; positions count from 0 and don't.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct Location {
    pub start_line: u32,
    pub start_column: u32,
    pub last_line: u32,
    pub last_column: u32,
    pub begin_pos: u32,
    pub end_pos: u32,
}

impl Location {
    /// Where RuboCop places an offense of the whole file.
    pub(super) const FILE: Location = Location {
        start_line: 1,
        start_column: 1,
        last_line: 1,
        last_column: 1,
        begin_pos: 0,
        end_pos: 0,
    };

    pub fn length(&self) -> u32 {
        self.end_pos - self.begin_pos
    }

    fn new(source: &Source, chars: &mut CharCursor<'_>, at: Span) -> Self {
        let (start_line, start_column) = source.position(at.start);
        let (begin_pos, end_pos) = (chars.offset(at.start), chars.offset(at.end));
        let (last_line, last_column) = if source.is_on_line(at.end, start_line) {
            (start_line, start_column + end_pos - begin_pos)
        } else {
            source.position(at.end)
        };
        Self {
            start_line,
            start_column: start_column + 1,
            last_line,
            last_column: last_column.max(1),
            begin_pos,
            end_pos,
        }
    }
}

/// A cop that couldn't do a file, which RuboCop has to do for it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct HandedOver {
    pub cop: Arc<str>,
    pub reason: String,
}

/// A cop that failed on a file. RuboCop has these too, on stderr.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CopError {
    pub cop: Arc<str>,
    pub message: String,
    /// The place in the cop's code, as `file:line:column`.
    pub thrown_at: String,
    /// The node it was called for, or `None` for the start or end of the file.
    pub at: Option<Location>,
}

/// Sorts as RuboCop does: by line, column, cop, message and severity.
pub(crate) fn sort(offenses: &mut [Reported]) {
    fn key(o: &Reported) -> (u32, u32, &str, &str, Severity) {
        let at = (o.at.start_line, o.at.start_column);
        (at.0, at.1, &o.cop, &o.message, o.severity)
    }
    offenses.sort_by(|a, b| key(a).cmp(&key(b)));
}

pub(crate) fn reported(
    source: &Source,
    cops: &[ActiveCop],
    found: impl Iterator<Item = Found>,
) -> Vec<Reported> {
    let mut chars = source.char_cursor();
    let mut offenses: Vec<Reported> = Vec::with_capacity(found.size_hint().1.unwrap_or(0));
    offenses.extend(found.map(|found| {
        let cop = &cops[found.cop];
        let whole = location(source, &mut chars, found.at);
        let correctable = found.fix.is_some() && cop.corrects();
        let fix = found.fix.filter(|_| !cop.hides_fixes());
        let correction = fix.map(|fix| Correction {
            safe: cop.is_safe(),
            edits: fix
                .into_edits()
                .into_iter()
                .map(|(at, replacement)| Edit {
                    // Most fixes replace just what the offense is at.
                    at: match found.at == Some(at) {
                        true => whole,
                        false => Location::new(source, &mut chars, at),
                    },
                    replacement,
                })
                .collect(),
        });
        Reported {
            cop: cop.name().clone(),
            message: found.message,
            severity: found.severity,
            at: whole,
            suppressed: found.suppressed,
            correctable,
            corrected: found.corrected,
            correction,
        }
    }));
    sort(&mut offenses);
    offenses
}

pub(crate) fn location(source: &Source, chars: &mut CharCursor<'_>, at: Option<Span>) -> Location {
    at.map_or(Location::FILE, |at| Location::new(source, chars, at))
}
