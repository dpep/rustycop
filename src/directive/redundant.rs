//! `Lint/RedundantCopDisableDirective`: directives that suppress nothing. It
//! needs every other cop's offenses, so it is a stage of its own.

use super::{Directive, Directives, FROM_CONFIG, LineRange, Mode, REDUNDANT_DISABLE, TO_THE_END};
use crate::config::{CopSet, department_of, similar};
use crate::source::{Span, is_blank};
use std::cell::{LazyCell, OnceCell};
use std::collections::HashMap;

/// An offense of another cop, suppressed or not.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Found<'a> {
    pub(crate) cop: &'a str,
    pub(crate) first_line: u32,
    pub(crate) last_line: u32,
}

/// What the verdict depends on besides the directives.
pub(crate) struct Judge<'a> {
    pub(crate) text: &'a str,
    pub(crate) cops: &'a CopSet,
    /// `--except`, qualified.
    pub(crate) except: &'a [String],
    /// Whether we ran the cop, or know that it must not run on this file. A
    /// directive for a cop that fails this is never called redundant.
    pub(crate) is_settled: &'a dyn Fn(&str) -> bool,
    /// Whether the config's registry may lack cops that RuboCop has.
    pub(crate) may_have_unknown_cops: bool,
}

/// One offense of the cop.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Redundant {
    pub(crate) at: Span,
    pub(crate) message: String,
    /// The range to replace, and its replacement.
    pub(crate) fix: Option<(Span, &'static str)>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Name {
    All,
    /// Sorts as RuboCop's marker, `DEPARTMENTStyle`.
    Department(String),
    Cop(String),
}

impl Name {
    fn sort_key(&self) -> String {
        match self {
            Name::All => "all".into(),
            Name::Department(name) => format!("DEPARTMENT{name}"),
            Name::Cop(name) => name.clone(),
        }
    }

    fn text(&self) -> &str {
        match self {
            Name::All => "all",
            Name::Department(name) | Name::Cop(name) => name,
        }
    }
}

/// The offenses to report. The caller decides whether the cop runs at all: not
/// with `--only`, and not where config excludes it.
pub(crate) fn redundant(
    directives: &Directives,
    offenses: &[Found<'_>],
    judge: &Judge<'_>,
) -> Vec<Redundant> {
    let mut by_directive: Vec<(usize, Vec<Name>)> = Vec::new();
    let mut places: HashMap<usize, usize> = HashMap::new();
    let mut add = |directive: usize, name: Name| {
        let index = *places.entry(directive).or_insert_with(|| {
            by_directive.push((directive, Vec::new()));
            by_directive.len() - 1
        });
        let names = &mut by_directive[index].1;
        let name = match name {
            Name::Cop(cop) if cop == "all" => Name::All,
            name => name,
        };
        if !names.contains(&name) {
            names.push(name);
        }
    };
    for index in &directives.detached {
        let directive = &directives.directives[*index];
        if directive.mode == Mode::Next {
            for (_, name) in directive.signed_names() {
                add(*index, Name::Cop(name.into()));
            }
        } else {
            for name in directive.raw_names() {
                add(*index, Name::Cop(name.into()));
            }
        }
    }
    let finder = Finder::new(directives, offenses, judge);
    for (cop, ranges) in &directives.ranges {
        finder.check(cop, ranges, &mut add);
    }

    let mut out = Vec::new();
    for (index, names) in by_directive {
        let directive = &directives.directives[index];
        let names: Vec<Name> = names.into_iter().filter(|n| finder.is_known(n)).collect();
        if names.is_empty() {
            continue;
        }
        let count = if directive.is_signed() {
            directive.signed_names().len()
        } else {
            directive.raw_names().len()
        };
        if directive.disables() && directive.is_for_all() || count == names.len() {
            out.push(finder.whole_comment(directive, names));
        } else {
            finder.some_cops(directive, &names, &mut out);
        }
    }
    out
}

struct Finder<'a> {
    directives: &'a Directives,
    /// Where any cop has an offense, and each one.
    offenses: Places,
    by_cop: HashMap<&'a str, Places>,
    judge: &'a Judge<'a>,
    all_are_settled: OnceCell<bool>,
}

/// Lines with offenses.
struct Places(Vec<Place>);

struct Place {
    first: i64,
    /// The last line of it and those before it.
    last: i64,
}

impl Places {
    fn new<'a>(offenses: impl Iterator<Item = &'a Found<'a>>) -> Self {
        let places = offenses.map(|offense| Place {
            first: offense.first_line.into(),
            last: offense.last_line.into(),
        });
        let mut places: Vec<Place> = places.collect();
        places.sort_by_key(|place| place.first);
        let mut last = 0;
        for place in &mut places {
            last = last.max(place.last);
            place.last = last;
        }
        Self(places)
    }

    /// Whether any of them is, in part, on these lines.
    fn reach(&self, first: i64, last: i64) -> bool {
        let before = self.0.partition_point(|place| place.first <= last);
        before > 0 && self.0[before - 1].last >= first
    }
}

impl<'a> Finder<'a> {
    fn new(directives: &'a Directives, offenses: &'a [Found<'a>], judge: &'a Judge<'a>) -> Self {
        let mut by_cop: HashMap<&str, Vec<&Found<'_>>> = HashMap::new();
        for offense in offenses {
            by_cop.entry(offense.cop).or_default().push(offense);
        }
        let by_cop = by_cop.into_iter();
        Self {
            directives,
            offenses: Places::new(offenses.iter()),
            by_cop: by_cop
                .map(|(cop, offenses)| (cop, Places::new(offenses.into_iter())))
                .collect(),
            judge,
            all_are_settled: OnceCell::new(),
        }
    }

    fn check(&self, cop: &str, ranges: &[LineRange], add: &mut impl FnMut(usize, Name)) {
        let cops = self.judge.cops;
        if cops.is_undecided(cop) || cops.is_left_to_preview(cop) || self.is_excepted(cop) {
            return;
        }
        for pair in ranges.windows(2) {
            let range = &pair[1];
            if self.is_ignored(range) || pair[0].last != range.first {
                continue;
            }
            let Some((index, directive)) = self.list_directive(range) else {
                continue;
            };
            if directive.disables() && directive.is_for_all() {
                continue;
            }
            if self.is_by_department(directive, cop) {
                if let Some(name) = self.unused_department(cop, range.first, range.last) {
                    add(index, name);
                }
            } else if self.is_settled(cop) {
                add(index, Name::Cop(cop.into()));
            }
        }
        let ends = LazyCell::new(|| self.through_repeats(cop, ranges));
        for (i, range) in ranges.iter().enumerate() {
            let is_final = range.last == TO_THE_END
                && cops.config.registry().index(cop).is_some()
                && !cops.is_enabled(cop);
            if self.is_ignored(range) || is_final {
                continue;
            }
            let Some((index, directive)) = self.list_directive(range) else {
                continue;
            };
            let unused = if directive.disables() && directive.is_for_all() {
                self.unused_all(range, ranges.get(i + 1))
            } else {
                let last = ends[i];
                if self.is_by_department(directive, cop) {
                    self.unused_department(cop, range.first, last)
                } else {
                    let unused =
                        self.is_settled(cop) && !self.has_offense_of(cop, range.first, last);
                    unused.then(|| Name::Cop(cop.into()))
                }
            };
            if let Some(name) = unused {
                add(index, name);
            }
        }
    }

    fn is_settled(&self, cop: &str) -> bool {
        match self.judge.cops.config.registry().index(cop) {
            Some(_) => (self.judge.is_settled)(cop),
            None => !self.judge.may_have_unknown_cops,
        }
    }

    /// A detached directive is useless whatever its cops do, but a name may
    /// still belong to Ruby code we didn't run.
    fn is_known(&self, name: &Name) -> bool {
        match name {
            Name::Cop(cop) => !self.judge.may_have_unknown_cops || self.is_registered(cop),
            _ => true,
        }
    }

    fn is_registered(&self, name: &str) -> bool {
        let registry = self.judge.cops.config.registry();
        registry.index(name).is_some()
    }

    fn is_excepted(&self, cop: &str) -> bool {
        let except = self.judge.except;
        except
            .iter()
            .any(|name| name == cop || Some(name.as_str()) == department_of(cop))
    }

    /// The directive that made the range, if it is a list of cops to disable.
    fn list_directive(&self, range: &LineRange) -> Option<(usize, &Directive)> {
        let index = range.directive?;
        let directive = &self.directives.directives[index];
        let is_list = !matches!(directive.mode, Mode::Push | Mode::Pop | Mode::Next);
        is_list.then_some((index, directive))
    }

    /// Made by config, or where this very cop is disabled.
    fn is_ignored(&self, range: &LineRange) -> bool {
        range.first == FROM_CONFIG
            || self
                .directives
                .ranges_of(REDUNDANT_DISABLE)
                .iter()
                .any(|off| off.first <= range.first && range.last <= off.last)
    }

    fn is_by_department(&self, directive: &Directive, cop: &str) -> bool {
        let registry = self.judge.cops.config.registry();
        let names = directive.raw_names();
        names
            .iter()
            .any(|name| registry.is_department(name) && cop.starts_with(name))
            && !names.contains(&cop)
    }

    /// For each range, the last line that directives right after each other keep the cop
    /// off.
    fn through_repeats(&self, cop: &str, ranges: &[LineRange]) -> Vec<i64> {
        let mut ends: Vec<i64> = ranges.iter().map(|range| range.last).collect();
        for i in (1..ranges.len()).rev() {
            let repeats = || {
                let directive = self.list_directive(&ranges[i]);
                directive.is_some_and(|(_, directive)| {
                    !(directive.disables() && directive.is_for_all())
                        && !self.is_by_department(directive, cop)
                })
            };
            if ranges[i - 1].last == ranges[i].first && repeats() {
                ends[i - 1] = ends[i];
            }
        }
        ends
    }

    fn unused_all(&self, range: &LineRange, next: Option<&LineRange>) -> Option<Name> {
        let registry = self.judge.cops.config.registry();
        let unused = self.judge.except.is_empty()
            && next.is_none_or(|next| range.last != next.first)
            && !self.offenses.reach(range.first, range.last)
            && !self.judge.may_have_unknown_cops
            && *self
                .all_are_settled
                .get_or_init(|| registry.names().all(self.judge.is_settled));
        unused.then_some(Name::All)
    }

    fn unused_department(&self, cop: &str, first: i64, last: i64) -> Option<Name> {
        let department = cop.split('/').next().unwrap_or(cop);
        let prefix = format!("{department}/");
        let except = self.judge.except;
        let config = &self.judge.cops.config;
        let unused = !except
            .iter()
            .any(|name| name == department || name.starts_with(&prefix))
            && !self.has_offense_in(department, first, last)
            && !self.judge.may_have_unknown_cops
            && config
                .registry()
                .names()
                .filter(|name| name.starts_with(department))
                .all(self.judge.is_settled);
        unused.then(|| Name::Department(department.into()))
    }

    fn has_offense_of(&self, cop: &str, first: i64, last: i64) -> bool {
        let places = self.by_cop.get(cop);
        places.is_some_and(|places| places.reach(first, last))
    }

    fn has_offense_in(&self, department: &str, first: i64, last: i64) -> bool {
        let mut cops = self.by_cop.iter();
        cops.any(|(cop, places)| cop.starts_with(department) && places.reach(first, last))
    }

    fn whole_comment(&self, directive: &Directive, mut names: Vec<Name>) -> Redundant {
        names.sort_by_key(Name::sort_key);
        let described: Vec<String> = names.iter().map(|name| self.describe(name)).collect();
        let verb = if directive.mode == Mode::EnableNext {
            "enabling"
        } else {
            "disabling"
        };
        let is_next = matches!(
            directive.mode,
            Mode::DisableNext | Mode::EnableNext | Mode::Next
        );
        let keep =
            names.iter().any(|name| self.is_unknown(name)) || (is_next && !directive.comment.alone);
        Redundant {
            at: self.span(directive, directive.at),
            message: format!("Unnecessary {verb} of {}.", described.join(", ")),
            fix: (!keep).then(|| self.removal(directive)),
        }
    }

    fn some_cops(&self, directive: &Directive, names: &[Name], out: &mut Vec<Redundant>) {
        let mut found: Vec<(&Name, Span)> = names
            .iter()
            .filter_map(|name| Some((name, self.name_span(directive, name.text())?)))
            .collect();
        found.sort_by_key(|(_, span)| span.start);
        let spans: Vec<Span> = found.iter().map(|(_, span)| *span).collect();
        for (i, (name, span)) in found.iter().enumerate() {
            let fix = (!self.is_unknown(name)).then(|| (self.in_list(*span, &spans[i..]), ""));
            out.push(Redundant {
                at: *span,
                message: format!("Unnecessary disabling of {}.", self.describe(name)),
                fix,
            });
        }
    }

    fn is_unknown(&self, name: &Name) -> bool {
        matches!(name, Name::Cop(cop) if !self.is_registered(cop))
    }

    fn describe(&self, name: &Name) -> String {
        let cop = match name {
            Name::All => return "all cops".into(),
            Name::Department(name) => return format!("`{name}` department"),
            Name::Cop(cop) => cop,
        };
        if self.is_registered(cop) {
            return format!("`{cop}`");
        }
        let registry = self.judge.cops.config.registry();
        let base = format!("/{}", cop.rsplit('/').next().unwrap_or(cop));
        let close = registry.names().find(|name| name.ends_with(&base));
        match close.or_else(|| similar(cop, registry.names()).first().copied()) {
            Some(close) => format!("`{cop}` (did you mean `{close}`?)"),
            None => format!("`{cop}` (unknown cop)"),
        }
    }

    fn span(&self, directive: &Directive, at: (usize, usize)) -> Span {
        let start = directive.comment.span.start;
        Span::new(start + at.0 as u32, start + at.1 as u32)
    }

    /// Where the comment writes `name`, or its last part if the department is
    /// left out.
    fn name_span(&self, directive: &Directive, name: &str) -> Option<Span> {
        let span = directive.comment.span;
        let comment = &self.judge.text[span.start as usize..span.end as usize];
        let find = |needle: &str| {
            let whole = |at: &usize| {
                let next = comment.as_bytes().get(at + needle.len());
                !next.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            };
            let at = comment
                .match_indices(needle)
                .map(|(at, _)| at)
                .find(whole)?;
            Some((at, at + needle.len()))
        };
        let at = find(name).or_else(|| find(name.rsplit('/').next()?))?;
        Some(self.span(directive, at))
    }

    fn removal(&self, directive: &Directive) -> (Span, &'static str) {
        let text = self.judge.text;
        let comment = directive.comment.span;
        let mut at = self.span(directive, directive.at);
        if text[at.end as usize..comment.end as usize]
            .trim_start()
            .starts_with("--")
        {
            at.end = comment.end;
        }
        let edges = Edges(text.as_bytes());
        let (start, end) = (at.start as usize, at.end as usize);
        let range = if directive.comment.alone && directive.leads && self.follows_blank(start) {
            start..edges.right(end, true)
        } else {
            edges.left(start, true)..edges.right(end, start == 0)
        };
        let removed = text[range.clone()].trim();
        let free = text[comment.start as usize..comment.end as usize].replace(removed, "");
        let replacement = if free.is_empty() || free.starts_with('#') {
            ""
        } else {
            " # "
        };
        (Span::new(range.start as u32, range.end as u32), replacement)
    }

    /// Whether the line above is blank. Above the first line, Ruby's index
    /// wraps around to the last one.
    fn follows_blank(&self, at: usize) -> bool {
        let before = &self.judge.text[..at];
        let above = match before.rfind('\n') {
            Some(line_start) => &before[..line_start],
            None => self.judge.text,
        };
        is_blank(&above[above.rfind('\n').map_or(0, |i| i + 1)..])
    }

    /// The range that takes one name off the list. `rest` starts with it.
    fn in_list(&self, span: Span, rest: &[Span]) -> Span {
        let text = self.judge.text;
        let edges = Edges(text.as_bytes());
        let (mut start, mut end) = (span.start as usize, span.end as usize);
        let last = rest.last().map_or(end, |last| last.end as usize);
        let ends_its_line = text[last..].split('\n').next().is_none_or(is_blank);
        let only_commas = rest.windows(2).all(|pair| {
            // `Style` is found in `Style/Alias`, so they may overlap.
            let (a, b) = (pair[0].end as usize, pair[1].start as usize);
            text[a.min(b)..a.max(b)].trim() == ","
        });
        if ends_its_line && only_commas {
            start = edges.left(start, true);
            start = edges.back(start, |b| b == b',');
        }
        end = edges.forward(end, |b| b == b',');
        end = edges.right(end, false);
        Span::new(start as u32, end as u32)
    }
}

/// `RangeHelp#range_with_surrounding_space`
struct Edges<'a>(&'a [u8]);

impl Edges<'_> {
    fn left(&self, at: usize, newlines: bool) -> usize {
        let at = self.back(at, |b| b == b' ' || b == b'\t');
        self.back(at, |b| newlines && b == b'\n')
    }

    fn right(&self, at: usize, newlines: bool) -> usize {
        let at = self.forward(at, |b| b == b' ' || b == b'\t');
        self.forward(at, |b| newlines && b == b'\n')
    }

    fn back(&self, mut at: usize, matches: impl Fn(u8) -> bool) -> usize {
        while at > 0 && matches(self.0[at - 1]) {
            at -= 1;
        }
        at
    }

    fn forward(&self, mut at: usize, matches: impl Fn(u8) -> bool) -> usize {
        while at < self.0.len() && matches(self.0[at]) {
            at += 1;
        }
        at
    }
}
