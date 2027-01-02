//! `# rubocop:disable` and friends. Follows `DirectiveComment` and
//! `CommentConfig`. Adapted from RuboCop; see NOTICE.md.

mod file;
mod redundant;
#[cfg(test)]
mod tests;

pub use file::{DisabledLines, FileDirectives};
pub(crate) use file::{StatementEndOf, WithNames};
pub(crate) use redundant::{Found, Judge, redundant};

use crate::config::{CopSet, Registry, RubyRegex};
use crate::source::{Comment, is_blank, is_space};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};

const SYNTAX: &str = "Lint/Syntax";
pub(crate) const REDUNDANT_DISABLE: &str = "Lint/RedundantCopDisableDirective";
/// Its job is to report directives, so no directive silences it.
const NO_DIRECTIVES: &str = "Style/DisableCopsWithinSourceCodeDirective";

/// RuboCop's `DIRECTIVE_COMMENT_REGEXP`. Groups: 1 mode, 2 cops, 3 signed cops.
static DIRECTIVE: LazyLock<RubyRegex> = LazyLock::new(|| {
    let cop = r"(?:[A-Za-z]\w+/)*(?:[A-Za-z]\w+)";
    let signed = format!(r"[+\-]{cop}(?:\s+[+\-]{cop})*");
    let modes = "disable-next|enable-next|todo-next|disable|enable|todo|push|next|pop";
    RubyRegex::new(&format!(
        r"#\s*rubocop\s*:\s*({modes})\b(?:\s+(all|(?:{cop}\s*,\s*)*{cop})|\s+({signed}))?"
    ))
    .expect("the pattern is fixed")
});
static COMMENTED_OUT: LazyLock<RubyRegex> =
    LazyLock::new(|| RubyRegex::new(r"\A#\s*\z").expect("the pattern is fixed"));

/// What a directive does. `todo` is another word for `disable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Disable,
    Enable,
    Push,
    Pop,
    DisableNext,
    EnableNext,
    Next,
}

/// A piece of text that reads as a directive, wherever it is.
#[derive(Clone, Copy, Debug)]
pub struct WrittenDirective<'a> {
    /// In the text, in bytes.
    pub at: (usize, usize),
    /// Such as `disable-next`.
    pub word: &'a str,
    /// `all`, or names with commas between them.
    pub cops: Option<&'a str>,
    /// Names with a `+` or `-`.
    pub signed: Option<&'a str>,
}

impl<'a> WrittenDirective<'a> {
    /// All in a text, in order.
    pub fn each(text: &'a str) -> impl Iterator<Item = Self> + use<'a> {
        let mut from = 0;
        std::iter::from_fn(move || {
            let groups = DIRECTIVE.try_captures_from(text, from).ok()??;
            let group = |i: usize| groups[i].map(|(start, end)| &text[start..end]);
            let found = Self {
                at: groups[0]?,
                word: group(1)?,
                cops: group(2),
                signed: group(3),
            };
            from = found.at.1;
            Some(found)
        })
    }

    pub fn mode(&self) -> Mode {
        match self.word {
            "disable" | "todo" => Mode::Disable,
            "enable" => Mode::Enable,
            "push" => Mode::Push,
            "pop" => Mode::Pop,
            "disable-next" | "todo-next" => Mode::DisableNext,
            "enable-next" => Mode::EnableNext,
            _ => Mode::Next,
        }
    }
}

/// The directive in a comment's text, without a reason.
pub(crate) fn find(text: &str) -> Option<(usize, usize)> {
    let at = DIRECTIVE.find(text)?;
    (!COMMENTED_OUT.is_match(&text[..at.0])).then_some(at)
}

/// One directive comment.
#[derive(Clone, Debug)]
pub struct Directive {
    pub comment: Comment,
    pub mode: Mode,
    /// The mode as written, such as `todo`.
    pub word: String,
    /// What follows the mode, as written.
    cops: String,
    /// The directive in the comment's text, without a reason.
    at: (usize, usize),
    /// Nothing precedes it in its comment.
    leads: bool,
    /// What follows ` -- `.
    pub reason: Option<String>,
}

impl Directive {
    fn parse(comment: &Comment, text: &str) -> Option<Self> {
        let written = WrittenDirective::each(text).next()?;
        let at = written.at;
        if COMMENTED_OUT.is_match(&text[..at.0]) {
            return None;
        }
        let reason = text[at.1..].trim_start().strip_prefix("--").map(str::trim);
        Some(Self {
            comment: *comment,
            mode: written.mode(),
            word: written.word.into(),
            cops: written.cops.or(written.signed).unwrap_or_default().into(),
            at,
            leads: at.0 == 0,
            reason: reason.filter(|r| !r.is_empty()).map(str::to_string),
        })
    }

    /// Where it is in its comment, without a reason, in bytes: `range`.
    pub fn place(&self) -> (usize, usize) {
        self.at
    }

    /// As written in the file's `text`, without what is around it.
    pub(crate) fn written<'a>(&self, text: &'a str) -> &'a str {
        let start = self.comment.span.start as usize;
        &text[start + self.at.0..start + self.at.1]
    }

    fn disables(&self) -> bool {
        matches!(self.mode, Mode::Disable | Mode::DisableNext)
    }

    /// What follows the mode, as written.
    pub fn cops(&self) -> &str {
        &self.cops
    }

    pub fn is_for_all(&self) -> bool {
        self.cops == "all"
    }

    fn is_signed(&self) -> bool {
        matches!(self.mode, Mode::Push | Mode::Next)
    }

    /// The names as written: `raw_cop_names`.
    pub fn raw_names(&self) -> Vec<&str> {
        if self.cops.is_empty() {
            return Vec::new();
        }
        let mut names: Vec<&str> = self.cops.split(',').map(str::trim_start).collect();
        while names.last().is_some_and(|name| name.is_empty()) {
            names.pop();
        }
        names
    }

    /// `+A -B` as `('+', "A"), ('-', "B")`, grouped by sign in order of use:
    /// `signed_args`.
    pub fn signed_names(&self) -> Vec<(char, &str)> {
        if !self.is_signed() {
            return Vec::new();
        }
        let args = self.cops.split_whitespace();
        let mut names: Vec<(char, &str)> = args
            .filter_map(|arg| {
                let sign = arg.chars().next().filter(|c| matches!(c, '+' | '-'))?;
                Some((sign, &arg[1..]))
            })
            .collect();
        if let Some((first, _)) = names.first().copied() {
            names.sort_by_key(|(sign, _)| *sign != first);
        }
        names
    }

    /// The cops it names, with departments and `all` spelled out.
    fn names(&self, registry: &Registry) -> Vec<String> {
        let spared = |name: &str| name == REDUNDANT_DISABLE || name == SYNTAX;
        if self.is_for_all() {
            let names = registry.names().filter(|name| !spared(name));
            return names.map(str::to_string).collect();
        }
        let mut names = Vec::new();
        for name in self.raw_names() {
            if registry.is_department(name) {
                let cops = registry.in_department(name);
                names.extend(
                    cops.filter(|cop| name != "Lint" || !spared(cop))
                        .map(str::to_string),
                );
            } else {
                names.push(name.to_string());
            }
        }
        names.retain(|name| name != SYNTAX);
        names
    }
}

/// Lines where a cop is off, both ends included.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LineRange {
    first: i64,
    last: i64,
    /// `None` when it is the config that switches the cop off.
    directive: Option<usize>,
}

/// What a cop's ranges up to one and from that one on can cover.
#[derive(Clone, Copy, Debug)]
struct Reach {
    /// The furthest end of it and those before it.
    end: i64,
    /// The earliest start of it and those after it.
    start: i64,
}

impl Reach {
    fn of(ranges: &[LineRange]) -> Vec<Self> {
        let mut end = FROM_CONFIG;
        let ends = ranges.iter().map(|range| {
            end = end.max(range.last);
            Self {
                end,
                start: range.first,
            }
        });
        let mut all: Vec<Self> = ends.collect();
        let mut start = TO_THE_END;
        for reach in all.iter_mut().rev() {
            start = start.min(reach.start);
            reach.start = start;
        }
        all
    }
}

/// So many ranges are as fast to go through as to search.
const FEW: usize = 16;

const FROM_CONFIG: i64 = i64::MIN;
const TO_THE_END: i64 = i64::MAX;

#[derive(Clone, Debug, Default)]
struct Analysis {
    ranges: Vec<LineRange>,
    open: Option<Open>,
}

/// Where a cop was switched off and not yet on again, and the directive.
type Open = (i64, Option<usize>);

impl Analysis {
    fn close(&mut self, last: i64) {
        if let Some((first, directive)) = self.open
            && last >= first
        {
            self.ranges.push(LineRange {
                first,
                last,
                directive,
            });
        }
    }
}

/// The last line of the largest statement that starts on a line, heredoc
/// bodies included. `None` if no node starts there.
pub(crate) type StatementEnd<'a> = dyn Fn(u32) -> Option<u32> + 'a;

/// A file's directives, resolved against the registry.
#[derive(Debug, Default)]
pub(crate) struct Directives {
    directives: Vec<Directive>,
    /// By cop, in the order RuboCop meets them.
    ranges: Vec<(String, Vec<LineRange>)>,
    by_cop: HashMap<String, usize>,
    /// For the cops in `ranges` that have many, so that a lookup is a search.
    reaches: HashMap<usize, Vec<Reach>>,
    /// `-next` directives with no statement after them.
    detached: Vec<usize>,
    opted_in: Vec<String>,
    warnings: Vec<String>,
}

impl Directives {
    /// For the scan.
    pub(crate) fn with_names<'a>(
        &'a self,
        cops: &'a CopSet,
        statement_end: StatementEndOf,
    ) -> WithNames<'a> {
        WithNames {
            directives: self,
            cops,
            statement_end,
        }
    }

    /// `path` is for messages only. `comments` are in source order.
    pub(crate) fn new(
        text: &str,
        comments: &[Comment],
        path: &str,
        cops: &CopSet,
        statement_end: &StatementEnd<'_>,
    ) -> Self {
        if !text.contains("rubocop") {
            return Self::default();
        }
        let directives: Vec<Directive> = comments
            .iter()
            .filter_map(|comment| {
                let span = comment.span.start as usize..comment.span.end as usize;
                Directive::parse(comment, text.get(span)?)
            })
            .collect();
        if directives.is_empty() {
            return Self::default();
        }
        let mut analyzer = Analyzer {
            registry: cops.config.registry(),
            path,
            lines: Lines::new(text, comments),
            statement_end,
            directives: &directives,
            names: Vec::new(),
            by_cop: HashMap::new(),
            analyses: Vec::new(),
            stack: Vec::new(),
            detached: Vec::new(),
            warnings: Vec::new(),
        };
        analyzer.run(cops);
        let opted_in = analyzer.opted_in();

        let mut ranges = Vec::new();
        let mut by_cop = HashMap::new();
        let mut reaches = HashMap::new();
        let always_runs = cops.config.is_switched_on(NO_DIRECTIVES);
        for (name, mut analysis) in analyzer.names.into_iter().zip(analyzer.analyses) {
            if *name == *NO_DIRECTIVES && always_runs {
                continue;
            }
            analysis.close(TO_THE_END);
            by_cop.insert(name.to_string(), ranges.len());
            if analysis.ranges.len() > FEW {
                reaches.insert(ranges.len(), Reach::of(&analysis.ranges));
            }
            ranges.push((name.to_string(), analysis.ranges));
        }
        Self {
            ranges,
            by_cop,
            reaches,
            detached: analyzer.detached,
            warnings: analyzer.warnings,
            opted_in,
            directives,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.directives.is_empty()
    }

    /// Whether a directive covers any line of `first..=last` for this cop.
    pub(crate) fn suppresses(&self, cop: &str, first: u32, last: u32) -> bool {
        self.suppressing(cop, first, last).is_some()
    }

    /// The reason given by the directive that covers the lines, if any.
    pub(crate) fn justification(&self, cop: &str, first: u32, last: u32) -> Option<&str> {
        let range = self.suppressing(cop, first, last)?;
        self.directives[range.directive?].reason.as_deref()
    }

    fn suppressing(&self, cop: &str, first: u32, last: u32) -> Option<&LineRange> {
        let index = *self.by_cop.get(cop)?;
        let (first, last) = (i64::from(first), i64::from(last));
        let mut ranges = &self.ranges[index].1[..];
        if let Some(reaches) = self.reaches.get(&index) {
            let from = reaches.partition_point(|reach| reach.end < first);
            let size = reaches[from..].partition_point(|reach| reach.start <= last);
            ranges = &ranges[from..from + size];
        }
        let mut ranges = ranges.iter();
        ranges.find(|range| range.last >= first && range.first <= last)
    }

    fn ranges_of(&self, cop: &str) -> &[LineRange] {
        self.by_cop.get(cop).map_or(&[], |i| &self.ranges[*i].1)
    }

    /// Lines where a directive switches the cop off, both ends included, and
    /// that directive. No last line means the end of the file.
    pub(crate) fn switching_off(
        &self,
        cop: &str,
    ) -> impl Iterator<Item = (u32, Option<u32>, &Directive)> {
        self.ranges_of(cop).iter().filter_map(|range| {
            let directive = &self.directives[range.directive?];
            let first = u32::try_from(range.first).ok()?;
            Some((first, u32::try_from(range.last).ok(), directive))
        })
    }

    /// Cops that this file switches on whatever the config says, sorted. Names
    /// are as written, so some may be unknown.
    pub(crate) fn opted_in(&self) -> &[String] {
        &self.opted_in
    }

    /// Problems with the names, for stderr.
    pub(crate) fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

struct Analyzer<'a> {
    registry: &'a Registry,
    path: &'a str,
    lines: Lines<'a>,
    statement_end: &'a StatementEnd<'a>,
    directives: &'a [Directive],
    names: Vec<Arc<str>>,
    by_cop: HashMap<Arc<str>, usize>,
    analyses: Vec<Analysis>,
    /// What was off at each `push`.
    stack: Vec<Vec<Option<Open>>>,
    detached: Vec<usize>,
    warnings: Vec<String>,
}

impl Analyzer<'_> {
    fn run(&mut self, cops: &CopSet) {
        for name in cops.disabled_names() {
            self.of(name).open = Some((FROM_CONFIG, None));
        }
        for index in 0..self.directives.len() {
            let directive = &self.directives[index];
            let line = i64::from(directive.comment.line);
            match directive.mode {
                Mode::Disable | Mode::Enable => {
                    let whole_line = directive.comment.alone && directive.leads;
                    for name in directive.names(self.registry) {
                        let name = self.qualify(&name);
                        let analysis = self.of(&name);
                        if whole_line {
                            analysis.close(line);
                            let open = directive.disables().then_some((line, Some(index)));
                            analysis.open = open;
                        } else if directive.disables() {
                            analysis.ranges.push(LineRange {
                                first: line,
                                last: line,
                                directive: Some(index),
                            });
                        }
                    }
                }
                Mode::Push => {
                    let open = self.analyses.iter().map(|analysis| analysis.open);
                    self.stack.push(open.collect());
                    for (sign, name) in self.signed(directive) {
                        let analysis = self.of(&name);
                        if sign == '+' && analysis.open.is_some() {
                            analysis.close(line);
                            analysis.open = None;
                        } else if sign == '-' && analysis.open.is_none() {
                            analysis.open = Some((line, Some(index)));
                        }
                    }
                }
                Mode::Pop => {
                    let Some(before) = self.stack.pop() else {
                        continue;
                    };
                    for (i, analysis) in self.analyses.iter_mut().enumerate() {
                        analysis.close(line - 1);
                        let open = before.get(i).copied().flatten();
                        analysis.open = open.map(|(_, directive)| (line, directive));
                    }
                }
                Mode::DisableNext | Mode::EnableNext | Mode::Next => {
                    self.apply_to_next(index, directive);
                }
            }
        }
    }

    fn apply_to_next(&mut self, index: usize, directive: &Directive) {
        let code = self.lines.code_after(&directive.comment);
        let Some(first) = code else {
            self.detached.push(index);
            return;
        };
        let last = (self.statement_end)(first).unwrap_or(first).max(first);
        let (first, last) = (i64::from(first), i64::from(last));
        let names = match directive.mode {
            Mode::Next => self.signed(directive),
            mode => {
                let sign = if mode == Mode::DisableNext { '-' } else { '+' };
                let names = directive.names(self.registry);
                let names = names.iter().map(|name| (sign, self.qualify(name)));
                names.collect()
            }
        };
        for (sign, name) in names {
            let analysis = self.of(&name);
            if sign == '-' {
                analysis.ranges.push(LineRange {
                    first,
                    last,
                    directive: Some(index),
                });
            } else if let Some((_, directive)) = analysis.open {
                analysis.close(first - 1);
                analysis.open = Some((last + 1, directive));
            }
        }
    }

    fn of(&mut self, name: &str) -> &mut Analysis {
        let index = match self.by_cop.get(name) {
            Some(index) => *index,
            None => {
                let name: Arc<str> = name.into();
                self.names.push(name.clone());
                self.by_cop.insert(name, self.analyses.len());
                self.analyses.push(Analysis::default());
                self.analyses.len() - 1
            }
        };
        &mut self.analyses[index]
    }

    fn signed(&mut self, directive: &Directive) -> Vec<(char, String)> {
        let mut out = Vec::new();
        for (sign, name) in directive.signed_names() {
            out.extend(self.expand(name).into_iter().map(|name| (sign, name)));
        }
        out
    }

    fn expand(&mut self, name: &str) -> Vec<String> {
        if self.registry.is_department(name) {
            let cops = self.registry.in_department(name);
            cops.map(str::to_string).collect()
        } else {
            vec![self.qualify(name)]
        }
    }

    fn qualify(&mut self, name: &str) -> String {
        let name = name.trim();
        if self.registry.index(name).is_some() {
            return name.into();
        }
        match self.registry.qualify(name, self.path, false) {
            Ok(qualified) => {
                for warning in qualified.warnings {
                    if !self.warnings.contains(&warning) {
                        self.warnings.push(warning);
                    }
                }
                qualified.name
            }
            Err(ambiguous) => {
                self.warnings.push(ambiguous);
                name.into()
            }
        }
    }

    fn opted_in(&mut self) -> Vec<String> {
        let mut names = BTreeSet::new();
        for directive in self.directives {
            match directive.mode {
                Mode::Push | Mode::Next => {
                    let signed = self.signed(directive).into_iter();
                    names.extend(signed.filter(|(sign, _)| *sign == '+').map(|(_, n)| n));
                }
                Mode::Enable if !directive.is_for_all() => {
                    names.extend(directive.raw_names().into_iter().map(str::to_string));
                }
                Mode::EnableNext if !directive.is_for_all() => {
                    names.extend(directive.names(self.registry));
                }
                _ => {}
            }
        }
        names.into_iter().collect()
    }
}

/// What is on each line, as far as `-next` directives care.
struct Lines<'a> {
    text: &'a str,
    comments: &'a [Comment],
}

impl<'a> Lines<'a> {
    fn new(text: &'a str, comments: &'a [Comment]) -> Self {
        Self { text, comments }
    }

    /// The first line of code below a comment that has its line to itself,
    /// unless a blank line comes first.
    fn code_after(&self, comment: &Comment) -> Option<u32> {
        if !comment.alone {
            return None;
        }
        let after = self
            .comments
            .partition_point(|c| c.span.start <= comment.span.start);
        let mut following = self.comments[after..].iter().peekable();
        let mut at = self.next_line(comment.span.end as usize);
        let mut line = comment.line + lines_in(&self.text[comment.span.start as usize..at]);
        while at < self.text.len() {
            let end = self.next_line(at);
            let text = &self.text[at..end];
            if is_blank(text) || text.trim_end() == "__END__" {
                return None;
            }
            // No token is on this line, so it counts as one of comments.
            if text.trim_matches(is_space) == "\\" {
                line += 1;
                at = end;
                continue;
            }
            let on_this_line = following.next_if(|c| (c.span.start as usize) < end);
            match on_this_line {
                Some(comment) if comment.alone => {
                    let next = self.next_line(comment.span.end as usize);
                    line += lines_in(&self.text[at..next]);
                    at = next;
                }
                _ => return Some(line),
            }
        }
        None
    }

    /// The start of the line after the one that holds `at`. A `=begin` comment
    /// ends past its own line break.
    fn next_line(&self, at: usize) -> usize {
        if at > 0 && self.text[..at].ends_with('\n') && self.comment_ends_at(at) {
            return at;
        }
        let rest = &self.text.as_bytes()[at..];
        rest.iter()
            .position(|b| *b == b'\n')
            .map_or(self.text.len(), |i| at + i + 1)
    }

    fn comment_ends_at(&self, at: usize) -> bool {
        let index = self
            .comments
            .partition_point(|c| (c.span.end as usize) < at);
        self.comments
            .get(index)
            .is_some_and(|c| c.span.end as usize == at)
    }
}

fn lines_in(text: &str) -> u32 {
    text.bytes().filter(|b| *b == b'\n').count() as u32
}
