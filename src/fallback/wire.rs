//! The text that passes between rustycop and the Ruby it starts, and that the
//! cache keeps: a line per fact, with tabs between fields.

use crate::cli::lint::Offense;
use crate::cop::{Allowed, Severity};
use crate::engine::{Correction, Edit, Location};
use std::sync::Arc;

/// Adds a line.
pub(super) fn line<'a>(out: &mut String, fields: impl IntoIterator<Item = &'a str>) {
    for (i, field) in fields.into_iter().enumerate() {
        if i > 0 {
            out.push('\t');
        }
        for c in field.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                c => out.push(c),
            }
        }
    }
    out.push('\n');
}

pub(super) fn fields(line: &str) -> Vec<String> {
    line.split('\t').map(plain).collect()
}

fn plain(field: &str) -> String {
    let mut out = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            other => out.extend(other),
        }
    }
    out
}

/// What RuboCop says of one file.
#[derive(Clone, Debug, Default)]
pub(super) struct Block {
    pub(super) path: String,
    /// Whether RuboCop parsed the file. It doesn't if no cop wants it.
    pub(super) is_parsed: bool,
    /// Cops with nothing to report that ran in rustycop instead.
    pub(super) here: Vec<String>,
    /// Cops that RuboCop has no reason to call on the file, and didn't get.
    pub(super) idle: Vec<String>,
    pub(super) offenses: Vec<Offense>,
    /// What cops noted of settings that would have allowed the file.
    pub(super) allowed: Vec<(Arc<str>, Allowed)>,
    pub(super) errors: Vec<String>,
    pub(super) warnings: Vec<String>,
    /// The source that positions refer to, if every cop ran there.
    pub(super) source: Option<String>,
    /// The file's new bytes, if RuboCop has corrected it.
    pub(super) rewrite: Option<Vec<u8>>,
}

impl Block {
    pub(super) fn write(&self, out: &mut String) {
        let state = if self.is_parsed {
            "inspected"
        } else {
            "skipped"
        };
        line(out, ["file", &self.path, state]);
        for (kind, cops) in [("here", &self.here), ("idle", &self.idle)] {
            if !cops.is_empty() {
                let cops = cops.iter().map(String::as_str);
                line(out, [kind].into_iter().chain(cops));
            }
        }
        for offense in &self.offenses {
            write_offense(out, offense);
        }
        for (cop, allowed) in &self.allowed {
            write_allowed(out, cop, allowed);
        }
        if let Some(source) = &self.source {
            line(out, ["source", source]);
        }
        for error in &self.errors {
            line(out, ["error", error]);
        }
        for warning in &self.warnings {
            line(out, ["warning", warning]);
        }
        line(out, ["end"]);
    }

    /// Reads a block from its first line on. `None` if it makes no sense.
    pub(super) fn read<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        let first = fields(lines.next()?);
        let [kind, path, state] = &first[..] else {
            return None;
        };
        if kind != "file" || !["inspected", "skipped"].contains(&state.as_str()) {
            return None;
        }
        let mut block = Self {
            path: path.clone(),
            is_parsed: state == "inspected",
            ..Self::default()
        };
        loop {
            let fields = fields(lines.next()?);
            match (fields[0].as_str(), &fields[1..]) {
                ("end", []) => return Some(block),
                ("here", cops) => block.here = cops.to_vec(),
                ("idle", cops) => block.idle = cops.to_vec(),
                ("source", [source]) => block.source = Some(source.clone()),
                ("rewrite", [hex]) => block.rewrite = Some(bytes(hex)?),
                ("error", [error]) => block.errors.push(error.clone()),
                ("warning", [warning]) => block.warnings.push(warning.clone()),
                ("allows", [cop, note @ ..]) => read_allowed(cop, note, &mut block.allowed)?,
                (kind, rest) => read_offense(kind, rest, &mut block.offenses)?,
            }
        }
    }
}

pub(super) fn write_allowed(out: &mut String, cop: &str, allowed: &Allowed) {
    for note in allowed.lines() {
        let fields = ["allows", cop].into_iter();
        line(out, fields.chain(note.iter().map(String::as_str)));
    }
}

/// Reads an `allows` line. A cop's lines follow each other.
pub(super) fn read_allowed(
    cop: &str,
    note: &[String],
    all: &mut Vec<(Arc<str>, Allowed)>,
) -> Option<()> {
    if all.last().is_none_or(|(last, _)| **last != *cop) {
        all.push((cop.into(), Allowed::default()));
    }
    all.last_mut()?.1.read(note)
}

pub(super) fn write_offense(out: &mut String, offense: &Offense) {
    let is_safe = offense.correction.as_ref().is_none_or(|fix| fix.safe);
    let position = position(&offense.at);
    let mut fields = vec![
        "offense",
        &offense.cop,
        offense.severity.name(),
        flag(offense.correctable),
        flag(offense.suppressed.is_some()),
        flag(is_safe),
    ];
    fields.extend(position.iter().map(String::as_str));
    fields.push(&offense.message);
    if let Some(Some(reason)) = &offense.suppressed {
        fields.push(reason);
    }
    line(out, fields);
    for edit in offense.correction.iter().flat_map(|fix| &fix.edits) {
        let position = self::position(&edit.at);
        let fields = ["edit"].into_iter();
        let fields = fields.chain(position.iter().map(String::as_str));
        line(out, fields.chain([&*edit.replacement]));
    }
}

/// Reads an `offense` line, or an `edit` line of the last offense.
pub(super) fn read_offense(
    kind: &str,
    fields: &[String],
    offenses: &mut Vec<Offense>,
) -> Option<()> {
    match (kind, fields) {
        ("offense", [cop, severity, correctable, suppressed, safe, rest @ ..]) => {
            let (at, rest) = rest.split_at_checked(6)?;
            let (message, reason) = rest.split_first()?;
            offenses.push(Offense {
                cop: cop.as_str().into(),
                message: message.clone(),
                severity: Severity::from_name(severity)?,
                at: location(at)?,
                suppressed: is_true(suppressed)?.then(|| reason.first().cloned()),
                correctable: is_true(correctable)?,
                corrected: None,
                correction: Some(Correction {
                    safe: is_true(safe)?,
                    edits: Vec::new(),
                }),
            });
        }
        ("corrected", [line]) => offenses.last_mut()?.corrected = Some(line.as_str().into()),
        ("edit", [at @ .., replacement]) => {
            let fix = offenses.last_mut()?.correction.as_mut()?;
            fix.edits.push(Edit {
                at: location(at)?,
                replacement: replacement.clone(),
            });
        }
        _ => return None,
    }
    Some(())
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let pairs = hex.as_bytes().chunks(2);
    let byte = |pair: &[u8]| {
        let [high, low] = *pair else { return None };
        u8::try_from(digit(high)? * 16 + digit(low)?).ok()
    };
    pairs.map(byte).collect()
}

fn flag(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

fn is_true(field: &str) -> Option<bool> {
    field.parse().ok()
}

fn position(at: &Location) -> [String; 6] {
    [
        at.start_line,
        at.start_column,
        at.last_line,
        at.last_column,
        at.begin_pos,
        at.end_pos,
    ]
    .map(|number| number.to_string())
}

fn location(fields: &[String]) -> Option<Location> {
    let numbers: Option<Vec<u32>> = fields.iter().map(|field| field.parse().ok()).collect();
    let [
        start_line,
        start_column,
        last_line,
        last_column,
        begin_pos,
        end_pos,
    ] = numbers?[..]
    else {
        return None;
    };
    Some(Location {
        start_line,
        start_column,
        last_line,
        last_column,
        begin_pos,
        end_pos,
    })
}
