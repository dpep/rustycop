//! RuboCop's formatters, byte for byte.

use super::lint::Offense;
use super::report::FileResult;
use super::similar_to;
use super::style::{Style, severity_code};
use crate::config::{Config, Env, POINTER};
use crate::cop::Severity;
use crate::engine::{Location, guarded};
use crate::fallback::{Corrections, TakenOver};
use std::collections::BTreeMap;
use std::fmt::Write;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Progress,
    /// Progress without the offenses, for `--auto-gen-config`.
    AutoGenConf,
    Simple,
    Clang,
    Json,
    Emacs,
    Quiet,
    Files,
    Offenses,
    GitHub,
}

/// RuboCop's names with the shortest form of each, and ours if we have it.
const FORMATS: &[(&str, &str, Option<Format>)] = &[
    ("a", "autogenconf", Some(Format::AutoGenConf)),
    ("c", "clang", Some(Format::Clang)),
    ("e", "emacs", Some(Format::Emacs)),
    ("fi", "files", Some(Format::Files)),
    ("fu", "fuubar", None),
    ("g", "github", Some(Format::GitHub)),
    ("h", "html", None),
    ("j", "json", Some(Format::Json)),
    ("ju", "junit", None),
    ("m", "markdown", None),
    ("o", "offenses", Some(Format::Offenses)),
    ("pa", "pacman", None),
    ("p", "progress", Some(Format::Progress)),
    ("q", "quiet", Some(Format::Quiet)),
    ("sa", "sarif", None),
    ("s", "simple", Some(Format::Simple)),
    ("t", "tap", None),
    ("w", "worst", None),
];

fn supported() -> String {
    let ours = FORMATS.iter().filter(|f| f.2.is_some()).map(|f| f.1);
    ours.collect::<Vec<_>>().join(", ")
}

impl Format {
    /// The long name for `name`, which may be short.
    pub(crate) fn full_name(name: &str) -> &str {
        let found = FORMATS.iter().find(|(short, ..)| name == *short);
        found.map_or(name, |(_, long, _)| long)
    }

    /// `None` for one that only RuboCop has: one of its own, or a class.
    pub(crate) fn from_name(name: &str) -> Result<Option<Self>, String> {
        let found = FORMATS
            .iter()
            .find(|(short, long, _)| name == *short || name == *long);
        match found {
            Some((_, _, format)) => Ok(*format),
            None if !name.starts_with(|c: char| c.is_ascii_uppercase() || c == ':') => {
                let names: Vec<String> = FORMATS.iter().map(|f| f.1.to_string()).collect();
                let hint = similar_to(name, &names).map(|n| format!(" Did you mean? \"{n}\""));
                let hint = hint.unwrap_or_default();
                let ours = supported();
                Err(format!(
                    "Formatter \"{name}\" not found.{hint}{POINTER}RustyCop has: {ours}"
                ))
            }
            None => Ok(None),
        }
    }
}

/// What a run tells its formatters at the end.
#[derive(Clone, Debug, Default)]
pub(crate) struct Totals {
    pub(crate) inspected: usize,
    /// Cops that are on and that nobody ran.
    pub(crate) not_run: Vec<String>,
}

/// One `--format`. Writing to a `String` never fails, so neither does this.
pub(crate) struct Formatter<'a> {
    format: Format,
    /// Written and not taken yet.
    out: String,
    style: Style,
    env: &'a Env,
    config: &'a Config,
    fail_level: Severity,
    links: bool,
    is_safe: bool,
    /// RuboCop's, for the JSON.
    version: &'a str,
    json_is_plain: bool,
    /// Kept for the formats that print at the end.
    kept: Vec<FileResult>,
    files: usize,
    offenses: usize,
    corrected: usize,
    correctable: usize,
    errors: usize,
    /// Offenses and links.
    by_cop: BTreeMap<String, (usize, String)>,
    /// Of cops that RuboCop ran.
    corrections: Corrections,
    /// In the JSON so far.
    written: usize,
    /// Files that it couldn't print, in words.
    unprinted: Vec<String>,
}

/// What formatters need to know of the run.
#[derive(Clone, Copy)]
pub(crate) struct Context<'a> {
    pub(crate) env: &'a Env,
    /// The working directory's.
    pub(crate) config: &'a Config,
    pub(crate) fail_level: Severity,
    pub(crate) style: Style,
    /// `--display-style-guide`
    pub(crate) links: bool,
    /// `--autocorrect`, which leaves unsafe corrections out.
    pub(crate) is_safe: bool,
    /// The RuboCop version that results are like.
    pub(crate) version: &'a str,
    /// Whether that version's JSON has neither corrections nor errors.
    pub(crate) json_is_plain: bool,
}

impl<'a> Formatter<'a> {
    pub(crate) fn new(format: Format, context: Context<'a>) -> Self {
        Self {
            format,
            out: String::new(),
            style: context.style,
            env: context.env,
            config: context.config,
            fail_level: context.fail_level,
            links: context.links,
            is_safe: context.is_safe,
            version: context.version,
            json_is_plain: context.json_is_plain,
            kept: Vec::new(),
            files: 0,
            offenses: 0,
            corrected: 0,
            correctable: 0,
            errors: 0,
            by_cop: BTreeMap::new(),
            corrections: Corrections::new(),
            written: 0,
            unprinted: Vec::new(),
        }
    }

    pub(crate) fn started(&mut self, files: usize, corrections: &Corrections) -> std::fmt::Result {
        self.files = files;
        if self.format == Format::Offenses {
            self.corrections = corrections.clone();
        }
        if matches!(self.format, Format::Progress | Format::AutoGenConf) {
            writeln!(self.out, "Inspecting {}", count(files, "file"))?;
        }
        Ok(())
    }

    /// What was written since the last call.
    pub(crate) fn take(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

    pub(crate) fn take_unprinted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.unprinted)
    }

    pub(crate) fn file(&mut self, file: &FileResult) -> std::fmt::Result {
        self.print(file, Self::add)
    }

    /// Prints a file, or nothing of it if that panics.
    fn print(
        &mut self,
        file: &FileResult,
        print: impl FnOnce(&mut Self, &FileResult) -> std::fmt::Result,
    ) -> std::fmt::Result {
        let before = self.out.len();
        guarded(|| print(self, file)).unwrap_or_else(|panic| {
            self.out.truncate(before);
            self.unprinted.push(format!(
                "An error occurred while RustyCop was reporting {}.\n{panic}",
                file.path
            ));
            Ok(())
        })
    }

    fn add(&mut self, file: &FileResult) -> std::fmt::Result {
        self.offenses += file.offenses.len();
        let corrected = file.offenses.iter().filter(|o| o.corrected.is_some());
        self.corrected += corrected.count();
        let correctable = file.offenses.iter().filter(|o| o.corrected.is_none());
        self.correctable += correctable.filter(|o| is_correctable(o)).count();
        match self.format {
            Format::Progress | Format::AutoGenConf => {
                let worst = file.offenses.iter().map(|offense| offense.severity).max();
                let mark = match worst {
                    Some(severity) => self.style.code(severity),
                    None => self.style.green("."),
                };
                self.out.push_str(&mark);
                if self.format == Format::Progress {
                    self.keep(file);
                }
            }
            Format::Clang => {
                self.clang(file)?;
            }
            Format::Simple | Format::Quiet => {
                if !file.offenses.is_empty() {
                    self.simple(file)?;
                }
            }
            Format::Emacs => {
                for offense in &file.offenses {
                    let message = format!("{}{}", status(offense), offense.message);
                    writeln!(
                        self.out,
                        "{}:{}:{}: {}: {}",
                        file.path,
                        offense.at.start_line,
                        offense.at.start_column,
                        severity_code(offense.severity),
                        message.replace('\n', " ")
                    )?;
                }
            }
            Format::Files => {
                if !file.offenses.is_empty() {
                    writeln!(self.out, "{}", file.path)?;
                }
            }
            Format::Offenses => {
                for offense in &file.offenses {
                    let entry = self.by_cop.entry(offense.cop.to_string()).or_default();
                    entry.0 += 1;
                    if self.links && entry.1.is_empty() {
                        entry.1 = trailing_links(&offense.message).into();
                    }
                }
                self.keep(file);
            }
            Format::GitHub => self.keep(file),
            Format::Json => {
                if self.written == 0 {
                    self.json_start()?;
                } else {
                    write!(self.out, ",")?;
                }
                self.json_file(file)?;
                self.written += 1;
            }
        }
        Ok(())
    }

    fn keep(&mut self, file: &FileResult) {
        if !file.offenses.is_empty() {
            self.kept.push(FileResult {
                path: file.path.clone(),
                offenses: file.offenses.clone(),
                text: file.text.clone(),
                errors: Vec::new(),
            });
        }
    }

    pub(crate) fn finished(&mut self, totals: &Totals) -> std::fmt::Result {
        match self.format {
            Format::Progress | Format::AutoGenConf => {
                writeln!(self.out)?;
                if !self.kept.is_empty() {
                    write!(self.out, "\nOffenses:\n\n")?;
                    for file in std::mem::take(&mut self.kept) {
                        self.print(&file, Self::clang)?;
                    }
                }
                self.summary(totals.inspected)?;
            }
            Format::Quiet if self.offenses == 0 => {}
            Format::Clang | Format::Simple | Format::Quiet => self.summary(totals.inspected)?,
            Format::Emacs | Format::Files => {}
            Format::Offenses => self.offense_counts()?,
            Format::GitHub => {
                for file in &self.kept {
                    for offense in &file.offenses {
                        let is_warning = offense.severity < self.fail_level;
                        let message = offense.message.replace('%', "%25");
                        write!(
                            self.out,
                            "\n::{} file={},line={},col={}::{}",
                            if is_warning { "warning" } else { "error" },
                            self.env.smart(&file.path),
                            offense.at.start_line,
                            offense.at.start_column,
                            message.replace('\n', "%0A").replace('\r', "%0D")
                        )?;
                    }
                }
                writeln!(self.out)?;
            }
            Format::Json => self.json_end(totals)?,
        }
        Ok(())
    }

    fn simple(&mut self, file: &FileResult) -> std::fmt::Result {
        let heading = format!("== {} ==", self.env.smart(&file.path));
        writeln!(self.out, "{}", self.style.yellow(&heading))?;
        for offense in &file.offenses {
            writeln!(
                self.out,
                "{}:{:>3}:{:>3}: {}",
                self.style.code(offense.severity),
                offense.at.start_line,
                offense.at.start_column,
                self.message(offense)
            )?;
        }
        Ok(())
    }

    fn clang(&mut self, file: &FileResult) -> std::fmt::Result {
        let path = self.style.cyan(&self.env.smart(&file.path));
        let mut lines = Lines::new(&file.text);
        for offense in &file.offenses {
            let at = &offense.at;
            writeln!(
                self.out,
                "{path}:{}:{}: {}: {}",
                at.start_line,
                at.start_column,
                self.style.code(offense.severity),
                self.message(offense)
            )?;
            // An offense of the whole file has no line to show.
            if *at == WHOLE_FILE {
                continue;
            }
            let line = match &offense.corrected {
                Some(line) => line,
                None => lines.get(at.start_line),
            };
            if line.trim().is_empty() {
                continue;
            }
            let column = at.start_column as usize - 1;
            let is_single = at.start_line == at.last_line;
            let length = if is_single {
                (at.end_pos - at.begin_pos) as usize
            } else {
                line.chars().count().saturating_sub(column)
            };
            let more = self.style.yellow("...");
            match is_single {
                true => writeln!(self.out, "{line}")?,
                false => writeln!(self.out, "{line} {more}")?,
            }
            let before: String = line.chars().take(column).collect();
            let marked: String = line.chars().skip(column).take(length).collect();
            let tabs = before.matches('\t').count();
            writeln!(
                self.out,
                "{}{}{}",
                "\t".repeat(tabs),
                " ".repeat(width(&before.replace('\t', ""))),
                "^".repeat(width(&marked))
            )?;
        }
        Ok(())
    }

    /// The message with its `code` in color, and the offense's status.
    fn message(&self, offense: &Offense) -> String {
        let status = match status(offense) {
            "" => String::new(),
            text if offense.suppressed.is_some() => self.style.magenta(text),
            text if offense.corrected.is_some() => self.style.green(text),
            text => self.style.yellow(text),
        };
        let mut out = status;
        let mut rest = offense.message.as_str();
        while let Some(start) = rest.find('`') {
            let Some(length) = rest[start + 1..].find('`') else {
                break;
            };
            let code = &rest[start + 1..start + 1 + length];
            out.push_str(&rest[..start]);
            out.push_str(&self.style.yellow(code));
            rest = &rest[start + length + 2..];
        }
        out.push_str(rest);
        out
    }

    fn summary(&mut self, inspected: usize) -> std::fmt::Result {
        let style = self.style;
        let offenses = match self.offenses {
            0 => style.green("no offenses"),
            n => style.red(&count(n, "offense")),
        };
        write!(
            self.out,
            "\n{} inspected, {offenses} detected",
            count(inspected, "file")
        )?;
        if self.corrected > 0 {
            let corrected = count(self.corrected, "offense");
            let corrected = match self.corrected == self.offenses {
                true => style.green(&corrected),
                false => style.cyan(&corrected),
            };
            write!(self.out, ", {corrected} corrected")?;
        }
        if self.correctable > 0 && self.is_safe {
            let correctable = style.yellow(&count(self.correctable, "more offense"));
            write!(
                self.out,
                ", {correctable} can be corrected with `rubocop -A`"
            )?;
        } else if self.correctable > 0 {
            let correctable = style.yellow(&count(self.correctable, "offense"));
            write!(self.out, ", {correctable} autocorrectable")?;
        }
        writeln!(self.out)
    }

    fn offense_counts(&mut self) -> std::fmt::Result {
        let mut counts: Vec<_> = self.by_cop.iter().collect();
        counts.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
        let total: usize = counts.iter().map(|(_, (count, _))| count).sum();
        let width = total.to_string().len() + 2;
        writeln!(self.out)?;
        for (cop, (count, links)) in counts {
            let safety = self.corrections.get(cop).copied();
            let correctable = match safety.unwrap_or_else(|| self.config.correction_safety(cop)) {
                Some(true) => self.style.yellow(" [Safe Correctable]"),
                Some(false) => self.style.yellow(" [Unsafe Correctable]"),
                None => String::new(),
            };
            writeln!(self.out, "{count:<width$}{cop}{correctable}{links}")?;
        }
        writeln!(self.out, "--")?;
        let files = count(self.kept.len(), "file");
        writeln!(self.out, "{total}  Total in {files}\n")
    }

    /// RuboCop's metadata also describes the Ruby that ran it. There is none,
    /// unless RuboCop handed over to us.
    fn json_start(&mut self) -> std::fmt::Result {
        let version = json(self.version);
        write!(self.out, "{{\"metadata\":{{\"rubocop_version\":{version}")?;
        let from = TakenOver::read(self.env);
        for (name, value) in from.iter().flat_map(|from| &from.metadata) {
            write!(self.out, ",{}:{}", json(name), json(value))?;
        }
        let version = env!("CARGO_PKG_VERSION");
        write!(
            self.out,
            ",\"rustycop_version\":\"{version}\"}},\"files\":["
        )
    }

    fn json_end(&mut self, totals: &Totals) -> std::fmt::Result {
        if self.written == 0 {
            self.json_start()?;
        }
        write!(
            self.out,
            "],\"summary\":{{\"offense_count\":{},\"target_file_count\":{},\
             \"inspected_file_count\":{}",
            self.offenses, self.files, totals.inspected
        )?;
        if self.errors > 0 {
            write!(self.out, ",\"error_count\":{}", self.errors)?;
        }
        if !totals.not_run.is_empty() {
            let cops = totals.not_run.iter().map(|cop| json(cop));
            let cops = cops.collect::<Vec<_>>().join(",");
            write!(self.out, ",\"cops_not_run\":[{cops}]")?;
        }
        write!(self.out, "}}}}")
    }

    fn json_file(&mut self, file: &FileResult) -> std::fmt::Result {
        let path = self.env.smart(&file.path);
        write!(self.out, "{{\"path\":{},\"offenses\":[", json(&path))?;
        for (i, offense) in file.offenses.iter().enumerate() {
            if i > 0 {
                write!(self.out, ",")?;
            }
            self.json_offense(offense)?;
        }
        write!(self.out, "]")?;
        let errors = unique_problems(&file.errors, &file.path, &path);
        if !errors.is_empty() && !self.json_is_plain {
            self.errors += errors.len();
            let listed: Vec<String> = errors.iter().map(|error| json(error)).collect();
            write!(self.out, ",\"errors\":[{}]", listed.join(","))?;
        }
        write!(self.out, "}}")
    }

    fn json_offense(&mut self, offense: &Offense) -> std::fmt::Result {
        let at = &offense.at;
        write!(
            self.out,
            "{{\"severity\":\"{}\",\"message\":{},\"cop_name\":{},\"corrected\":{},\
             \"correctable\":{},\"location\":{{{},\"length\":{},\"line\":{},\"column\":{}}}",
            offense.severity.name(),
            json(&offense.message),
            json(&offense.cop),
            offense.corrected.is_some(),
            is_correctable(offense),
            json_lines(at),
            at.end_pos - at.begin_pos,
            at.start_line,
            at.start_column
        )?;
        if let Some(reason) = &offense.suppressed {
            let reason = reason.as_ref().map_or("null".into(), |reason| json(reason));
            write!(self.out, ",\"suppressed\":true,\"justification\":{reason}")?;
        }
        let correction = offense.correction.as_ref().filter(|_| !self.json_is_plain);
        if let Some(correction) = correction.filter(|c| !c.edits.is_empty()) {
            write!(
                self.out,
                ",\"correction\":{{\"safe\":{},\"edits\":[",
                correction.safe
            )?;
            for (i, edit) in correction.edits.iter().enumerate() {
                write!(
                    self.out,
                    "{}{{{},\"begin_pos\":{},\"end_pos\":{},\"replacement\":{}}}",
                    if i > 0 { "," } else { "" },
                    json_lines(&edit.at),
                    edit.at.begin_pos,
                    edit.at.end_pos,
                    json(&edit.replacement)
                )?;
            }
            write!(self.out, "]}}")?;
        }
        write!(self.out, "}}")
    }
}

/// Where RuboCop puts an offense that belongs to no line.
const WHOLE_FILE: Location = Location {
    start_line: 1,
    start_column: 1,
    last_line: 1,
    last_column: 1,
    begin_pos: 0,
    end_pos: 0,
};

fn is_correctable(offense: &Offense) -> bool {
    offense.correctable && offense.suppressed.is_none()
}

fn status(offense: &Offense) -> &'static str {
    if offense.suppressed.is_some() {
        "[Suppressed] "
    } else if offense.corrected.is_some() {
        "[Corrected] "
    } else if offense.correctable {
        "[Correctable] "
    } else {
        ""
    }
}

/// ` (https://…)` at the end of a message.
fn trailing_links(message: &str) -> &str {
    match message.find(" (http") {
        Some(at) if message.ends_with(')') && !message[at + 2..].contains(char::is_whitespace) => {
            &message[at..]
        }
        _ => "",
    }
}

/// A cop that fails does so once per node, so messages that differ only in
/// their line and column are listed once.
fn unique_problems(problems: &[String], absolute: &str, shown: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for problem in problems {
        let mut bare = String::new();
        let mut parts = problem.split(absolute);
        bare.push_str(parts.next().unwrap_or_default());
        for part in parts {
            bare.push_str(part.trim_start_matches(|c: char| c == ':' || c.is_ascii_digit()));
        }
        if !seen.contains(&bare) {
            seen.push(bare);
            out.push(problem.replace(absolute, shown));
        }
    }
    out
}

pub(crate) fn count(number: usize, thing: &str) -> String {
    match number {
        1 => format!("1 {thing}"),
        _ => format!("{number} {thing}s"),
    }
}

/// Columns on a terminal, as the unicode-display_width gem counts them.
fn width(text: &str) -> usize {
    let mut columns = 0isize;
    let mut printed = String::new();
    for c in text.chars() {
        match c {
            '\x08' => columns -= 1,
            // The gem doesn't widen a character that asks to be shown as emoji.
            '\0' | '\x05' | '\x07' | '\n'..='\x0f' | '\u{fe0f}' => {}
            c if c.is_control() => columns += 1,
            c => printed.push(c),
        }
    }
    (columns + printed.width() as isize).max(0) as usize
}

fn json_lines(at: &Location) -> String {
    format!(
        "\"start_line\":{},\"start_column\":{},\"last_line\":{},\"last_column\":{}",
        at.start_line, at.start_column, at.last_line, at.last_column
    )
}

/// A string as Ruby's `to_json` writes it.
pub(crate) fn json(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Finds lines by number. Offenses come sorted, so it mostly moves forward.
pub(crate) struct Lines<'t> {
    text: &'t str,
    line: u32,
    at: usize,
}

impl<'t> Lines<'t> {
    pub(crate) fn new(text: &'t str) -> Self {
        Self {
            text,
            line: 1,
            at: 0,
        }
    }

    pub(crate) fn get(&mut self, line: u32) -> &'t str {
        if line < self.line {
            *self = Self::new(self.text);
        }
        while self.line < line {
            let Some(end) = self.text[self.at..].find('\n') else {
                return "";
            };
            self.at += end + 1;
            self.line += 1;
        }
        let rest = &self.text[self.at..];
        &rest[..rest.find('\n').unwrap_or(rest.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from `Unicode::DisplayWidth.of`.
    #[test]
    fn widths_are_the_gems() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        for (text, expected) in [
            ("a\t\x07b\x08", 2),
            ("\x08", 0),
            ("\u{65e5}\u{672c}", 4),
            ("\u{ff71}", 1),
            ("e\u{301}", 1),
            ("\u{1f44d}\u{1f3fd}", 2),
            (family, 2),
            ("\u{2764}\u{fe0f}", 1),
        ] {
            assert_eq!(width(text), expected, "{text:?}");
        }
    }
}
