//! A rule, read from YAML and run as a cop.

use super::template::{Group, Match, Scope, Target, Template};
use super::yaml::{Place, Yaml};
use crate::config::{CopConfig, RubyRegex, Value, glob::PathPattern, relative};
use crate::cop::{Cop, Cx, Interests, Offense, Severity};
use crate::pattern::compile::{Compiled, did_you_mean};
use crate::pattern::run::NO_NAMES;
use crate::pattern::{Arg, Capture, Function, Pattern, PatternError, compile};
use crate::source::Span;
use crate::tree::{Node, NodeId, Slot};
use std::sync::Arc;

const KEYS: [&str; 14] = [
    "message",
    "severity",
    "pattern",
    "at",
    "within",
    "not_within",
    "path",
    "not_path",
    "file_has",
    "file_lacks",
    "source",
    "define",
    "fix",
    "examples",
];

/// A cop's rules. They are tried in order, and a node gets one offense at most.
pub(super) type Rules = Arc<[Rule]>;

#[derive(Debug)]
pub(super) struct Rule {
    pub(super) pattern: Arc<Pattern>,
    at: Target,
    message: Template,
    severity: Option<Severity>,
    sources: Vec<(Target, Vec<Regex>)>,
    /// How many named groups those have.
    groups: usize,
    conditions: Vec<Condition>,
    /// Checked against the configured project, which is not known yet.
    path: Vec<String>,
    not_path: Vec<String>,
    fix: Vec<Edit>,
}

#[derive(Debug)]
struct Regex {
    regex: RubyRegex,
    /// Its named groups, by their number in the rule and in the regexp.
    groups: Vec<(usize, usize)>,
}

#[derive(Debug)]
struct Condition {
    key: &'static str,
    /// Any will do.
    patterns: Vec<Compiled>,
}

#[derive(Debug)]
enum Edit {
    Replace(Target, Template),
    InsertBefore(Target, Template),
    InsertAfter(Target, Template),
    Remove(Target),
}

/// What keeps a match from being an offense.
pub(super) type Refusal = &'static str;

/// Something wrong with a rule file.
pub(super) struct Mistake {
    pub(super) at: Place,
    pub(super) message: String,
    pub(super) is_error: bool,
}

/// Reads one rule, and collects what is wrong with it.
pub(super) struct Reader<'m> {
    pub(super) mistakes: &'m mut Vec<Mistake>,
    functions: Vec<(String, Arc<Pattern>)>,
}

impl<'m> Reader<'m> {
    pub(super) fn new(mistakes: &'m mut Vec<Mistake>) -> Self {
        Self {
            mistakes,
            functions: Vec::new(),
        }
    }

    pub(super) fn error(&mut self, at: Place, message: impl Into<String>) {
        self.mistakes.push(Mistake {
            at,
            message: message.into(),
            is_error: true,
        });
    }

    /// The rules in one entry: one for each of its patterns.
    pub(super) fn rules(&mut self, name: Place, yaml: Yaml<'_>) -> Vec<Rule> {
        if yaml.value.as_map().is_none() {
            self.error(
                name,
                "a rule is a mapping with at least `message` and `pattern`",
            );
            return Vec::new();
        }
        for (key, place, _) in yaml.entries() {
            if !KEYS.contains(&key) {
                let hint = did_you_mean(key, KEYS.into_iter());
                self.error(place, format!("a rule has no `{key}`{hint}"));
            }
        }
        self.functions.clear();
        for (name, _, definition) in yaml.get("define").into_iter().flat_map(Yaml::entries) {
            let name = name.trim_start_matches('#');
            if let Some(compiled) = self.pattern(definition, None) {
                let text = definition.value.to_string();
                self.functions
                    .push((name.to_owned(), Pattern::of(text, compiled).into()));
            }
        }
        for key in ["message", "pattern"] {
            if yaml.get(key).is_none() {
                self.error(name, format!("this rule has no `{key}`"));
            }
        }
        let patterns = yaml.get("pattern").map(Yaml::items).unwrap_or_default();
        patterns
            .into_iter()
            .filter_map(|pattern| self.rule(yaml, pattern))
            .collect()
    }

    fn rule(&mut self, yaml: Yaml<'_>, pattern: Yaml<'_>) -> Option<Rule> {
        let compiled = self.pattern(pattern, None)?;
        if let Some(need) = compiled.needs.first() {
            let message =
                format!("a rule has no `%{need}`: write the value, or `{{:a :b}}` for several");
            self.error(pattern.place(), message);
            return None;
        }
        if let Some(complaint) = compiled.roots.complaint() {
            self.mistakes.push(Mistake {
                at: pattern.place(),
                message: complaint.to_owned(),
                is_error: false,
            });
        }

        let mut groups = Vec::new();
        let mut sources = Vec::new();
        for (key, place, regexes) in yaml.get("source").into_iter().flat_map(Yaml::entries) {
            let scope = Scope {
                pattern: &compiled,
                groups: &[],
            };
            let target = match Target::parse(key, &scope) {
                Ok(target) => target,
                Err(err) => {
                    self.error(place, err);
                    continue;
                }
            };
            let regexes = regexes.items().into_iter();
            let regexes = regexes.filter_map(|yaml| self.regex(yaml, &mut groups));
            sources.push((target, regexes.collect()));
        }

        let keys = ["within", "not_within", "file_has", "file_lacks"];
        let conditions = keys.into_iter().filter_map(|key| {
            let patterns = yaml.get(key)?.items().into_iter();
            let patterns = patterns
                .filter_map(|yaml| self.condition(yaml, &compiled))
                .collect();
            Some(Condition { key, patterns })
        });
        let conditions = conditions.collect();

        let scope = Scope {
            pattern: &compiled,
            groups: &groups,
        };
        let severity = yaml.get("severity").and_then(|yaml| {
            let severity = yaml.value.as_str().and_then(Severity::from_name);
            if severity.is_none() {
                let message = "severity is info, refactor, convention, warning, error or fatal";
                self.error(yaml.place(), message);
            }
            severity
        });
        let at = yaml.get("at").and_then(|yaml| self.target(yaml, &scope));
        let message = yaml
            .get("message")
            .and_then(|yaml| self.template(yaml, &scope));
        let fix = yaml
            .get("fix")
            .map_or_else(Vec::new, |yaml| self.fix(yaml, &scope));
        let path = self.texts(yaml.get("path"));
        let not_path = self.texts(yaml.get("not_path"));
        Some(Rule {
            at: at.unwrap_or(Target::NODE),
            message: message?,
            severity,
            sources,
            groups: groups.len(),
            conditions,
            path,
            not_path,
            fix,
            pattern: Pattern::of(pattern.value.to_string(), compiled).into(),
        })
    }

    pub(super) fn text<'d>(&mut self, yaml: Yaml<'d>) -> Option<&'d str> {
        let text = yaml.value.as_str();
        if text.is_none() {
            let message = match yaml.value {
                Value::Map(_) | Value::List(_) => {
                    "this has to be text; quote it if it starts with `{` or `[`"
                }
                Value::Null => {
                    "this has to be text, and is empty; quote it if it starts with `#` or `!`"
                }
                _ => "this has to be text; put quotes around it",
            };
            self.error(yaml.place(), message);
        }
        text
    }

    fn texts(&mut self, yaml: Option<Yaml<'_>>) -> Vec<String> {
        let items = yaml.map(Yaml::items).unwrap_or_default().into_iter();
        items
            .filter_map(|yaml| self.text(yaml).map(str::to_owned))
            .collect()
    }

    fn pattern(&mut self, yaml: Yaml<'_>, earlier: Option<&Compiled>) -> Option<Compiled> {
        let text = self.text(yaml)?;
        let functions = &self.functions;
        let find = |name: &str| {
            let function = functions.iter().find(|(known, _)| known == name);
            function.map(|(_, pattern)| Function::Shared(pattern.clone()))
        };
        let compiled =
            compile(text, earlier, &find).and_then(|compiled| {
                match called_but_unknown(text, &compiled) {
                    Some(err) => Err(err),
                    None => Ok(compiled),
                }
            });
        match compiled {
            Ok(compiled) => {
                for warning in &compiled.warnings {
                    self.mistakes.push(Mistake {
                        at: yaml.place_in(text, warning.at.start),
                        message: warning.message.clone(),
                        is_error: false,
                    });
                }
                Some(compiled)
            }
            Err(err) => {
                let mut message = err.to_string();
                if yaml.lost_a_comment() {
                    message += "\nYAML takes ` #` for a comment: quote the pattern";
                }
                self.error(yaml.place_in(text, err.at.start), message);
                None
            }
        }
    }

    /// A pattern that may use the names and, as `%1`, the captures of another.
    fn condition(&mut self, yaml: Yaml<'_>, main: &Compiled) -> Option<Compiled> {
        let compiled = self.pattern(yaml, Some(main))?;
        for need in &compiled.needs {
            let number = need.parse::<usize>();
            if !number.is_ok_and(|number| (1..=main.captures.min(9)).contains(&number)) {
                let message = format!("`%{need}` has to be the number of a capture of `pattern`");
                self.error(yaml.place(), message);
                return None;
            }
        }
        Some(compiled)
    }

    fn regex(&mut self, yaml: Yaml<'_>, groups: &mut Vec<String>) -> Option<Regex> {
        let parsed = match yaml.value {
            Value::Regexp(literal) => RubyRegex::from_literal(literal),
            _ => {
                let text = self.text(yaml)?;
                if text.starts_with('/') {
                    RubyRegex::from_literal(text)
                } else {
                    Err("a regexp is written between slashes, as in `/^foo/i`".to_owned())
                }
            }
        };
        let regex = match parsed {
            Ok(regex) => regex,
            Err(err) => {
                self.error(yaml.place(), err);
                return None;
            }
        };
        let mut numbers = Vec::new();
        for (name, in_regex) in regex.names() {
            let number = groups.iter().position(|known| *known == name);
            let number = number.unwrap_or_else(|| {
                groups.push(name);
                groups.len() - 1
            });
            if numbers.iter().all(|(known, _)| *known != number) {
                numbers.push((number, in_regex));
            }
        }
        Some(Regex {
            regex,
            groups: numbers,
        })
    }

    fn target(&mut self, yaml: Yaml<'_>, scope: &Scope<'_>) -> Option<Target> {
        let text = match yaml.value {
            Value::Int(number) => number.to_string(),
            _ => self.text(yaml)?.to_owned(),
        };
        let target = Target::parse(text.trim_matches(['{', '}']), scope);
        target.map_err(|err| self.error(yaml.place(), err)).ok()
    }

    fn template(&mut self, yaml: Yaml<'_>, scope: &Scope<'_>) -> Option<Template> {
        let text = self.text(yaml)?;
        let template = Template::parse(text, scope);
        let template = template.map_err(|(offset, err)| {
            self.error(yaml.place_in(text, offset), err);
        });
        template.ok()
    }

    fn fix(&mut self, yaml: Yaml<'_>, scope: &Scope<'_>) -> Vec<Edit> {
        if yaml.value.as_str().is_some() {
            let template = self.template(yaml, scope);
            return template
                .map(|text| Edit::Replace(Target::NODE, text))
                .into_iter()
                .collect();
        }
        let edits = yaml.items().into_iter();
        edits.filter_map(|yaml| self.edit(yaml, scope)).collect()
    }

    fn edit(&mut self, yaml: Yaml<'_>, scope: &Scope<'_>) -> Option<Edit> {
        let keys: Vec<&str> = yaml.entries().map(|(key, ..)| key).collect();
        let has = |wanted: &[&str]| {
            keys.len() == wanted.len() && wanted.iter().all(|key| keys.contains(key))
        };
        let value = |key: &str| yaml.get(key).expect("has it");
        if has(&["replace", "with"]) {
            let target = self.target(value("replace"), scope)?;
            Some(Edit::Replace(target, self.template(value("with"), scope)?))
        } else if has(&["insert", "before"]) {
            let target = self.target(value("before"), scope)?;
            Some(Edit::InsertBefore(
                target,
                self.template(value("insert"), scope)?,
            ))
        } else if has(&["insert", "after"]) {
            let target = self.target(value("after"), scope)?;
            Some(Edit::InsertAfter(
                target,
                self.template(value("insert"), scope)?,
            ))
        } else if has(&["remove"]) {
            Some(Edit::Remove(self.target(value("remove"), scope)?))
        } else {
            let message = "a fix is text that replaces the node, or has the keys `replace` and \
                           `with`, `insert` and `before` or `after`, or `remove`";
            self.error(yaml.place(), message);
            None
        }
    }
}

/// A function that nobody defined is not something a caller could supply here.
fn called_but_unknown(text: &str, compiled: &Compiled) -> Option<PatternError> {
    let calls = |name: &&String| text.contains(&format!("#{name}"));
    let name = compiled.needs.iter().find(calls)?;
    let start = text.find(&format!("#{name}"))?;
    let message = format!(
        "nothing is called `{name}`: give it a pattern under `define`, or write the cop in Rust"
    );
    Some(PatternError::new(
        text,
        start..start + 1 + name.len(),
        message,
    ))
}

impl Rule {
    /// A match, unless a condition refuses it.
    fn check(&self, found: &mut Match<'_>, file: &mut Facts) -> Result<(), Refusal> {
        for (target, regexes) in &self.sources {
            if !found.matches(target, regexes) {
                return Err("source");
            }
        }
        if self.conditions.is_empty() {
            return Ok(());
        }
        let node = found.node;
        let supplied = found.supplies();
        for (i, condition) in self.conditions.iter().enumerate() {
            let accepts = |node| condition.accepts(node, found, &supplied);
            let holds = match condition.key {
                "within" | "not_within" => node.ancestors().any(accepts),
                _ => file.has(i, condition, node, accepts),
            };
            if holds != matches!(condition.key, "within" | "file_has") {
                return Err(condition.key);
            }
        }
        Ok(())
    }
}

impl<'a> Match<'a> {
    /// The captures, as the conditions' `%1` and so on.
    fn supplies(&self) -> Vec<(&'static str, Arg<'_, 'a>)> {
        const NUMBERS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
        let captures = self.captures.iter().map(|capture| match capture {
            Capture::One(slot) => Arg::Slot(*slot),
            // Ruby compares an array with a child, which is never equal.
            Capture::Many(_) => Arg::Names(&[]),
        });
        NUMBERS.into_iter().zip(captures).collect()
    }

    fn matches(&mut self, target: &Target, regexes: &[Regex]) -> bool {
        let Some((text, at)) = target.read(self) else {
            return false;
        };
        for Regex { regex, groups } in regexes {
            let Some(places) = regex.captures(&text) else {
                continue;
            };
            for (number, in_regex) in groups {
                let place = places.get(*in_regex).copied().flatten();
                self.groups[*number] = place.map_or_else(Group::default, |(start, end)| Group {
                    text: text[start..end].to_owned(),
                    at: at.map(|at| Span::new(at.start + start as u32, at.start + end as u32)),
                });
            }
            return true;
        }
        false
    }
}

impl Condition {
    /// Whether it uses the names or captures of the main pattern.
    fn depends_on_match(&self) -> bool {
        let depends = |pattern: &Compiled| pattern.uses_known || !pattern.needs.is_empty();
        self.patterns.iter().any(depends)
    }

    /// Whether a node may match, whatever the main pattern matched.
    fn admits(&self, node: Node<'_>) -> bool {
        self.patterns.iter().any(|p| p.admits(Slot::Node(node)))
    }

    fn accepts<'a>(
        &self,
        node: Node<'a>,
        found: &Match<'a>,
        supplied: &[(&str, Arg<'_, 'a>)],
    ) -> bool {
        self.patterns.iter().any(|pattern| {
            let slot = Slot::Node(node);
            pattern.admits(slot) && pattern.is_match_past_gate(slot, supplied, &mut { found.names })
        })
    }
}

pub(super) struct RuleCop {
    pub(super) rules: Rules,
    /// By rule. `None` while testing a rule on code that has no path.
    paths: Option<Vec<Paths>>,
    base_dir: String,
    /// The configured severity beats the rules' own.
    has_severity: bool,
}

struct Paths {
    include: Vec<PathPattern>,
    exclude: Vec<PathPattern>,
}

impl RuleCop {
    pub(super) fn new(rules: Rules, config: &CopConfig) -> Result<Self, String> {
        let (base_dir, env) = config.project();
        let compile = |globs: &[String]| {
            let globs = globs.iter();
            let globs = globs.map(|glob| PathPattern::new(&Value::Str(glob.clone()), env));
            globs.collect::<Result<Vec<_>, _>>()
        };
        let paths = rules.iter().map(|rule| {
            Ok(Paths {
                include: compile(&rule.path)?,
                exclude: compile(&rule.not_path)?,
            })
        });
        Ok(Self {
            paths: Some(paths.collect::<Result<_, String>>()?),
            base_dir: base_dir.to_owned(),
            has_severity: config.get("Severity").is_some(),
            rules,
        })
    }

    pub(super) fn of_any_path(rules: Rules) -> Self {
        Self {
            rules,
            paths: None,
            base_dir: String::new(),
            has_severity: false,
        }
    }
}

/// What is found out about a file once.
#[derive(Default)]
struct File {
    /// By rule: whether its paths cover the file.
    covered: Option<Vec<bool>>,
    /// By rule.
    facts: Vec<Facts>,
}

/// What `file_has` and `file_lacks` found for a rule, with each condition's
/// number.
#[derive(Default)]
struct Facts {
    /// Those that hold or not whatever the match is.
    holds: Vec<(usize, bool)>,
    /// For the others, the nodes worth a look, so that not every match goes
    /// through the whole file.
    candidates: Vec<(usize, Vec<NodeId>)>,
}

impl Facts {
    /// Whether some node in the file of `node` is accepted.
    fn has<'a>(
        &mut self,
        number: usize,
        condition: &Condition,
        node: Node<'a>,
        accepts: impl Fn(Node<'a>) -> bool,
    ) -> bool {
        let root = || node.ancestors().last().unwrap_or(node);
        if !condition.depends_on_match() {
            if let Some((_, holds)) = self.holds.iter().find(|(known, _)| *known == number) {
                return *holds;
            }
            let holds = root().each_node().any(accepts);
            self.holds.push((number, holds));
            return holds;
        }
        let known = self.candidates.iter().position(|(n, _)| *n == number);
        let known = known.unwrap_or_else(|| {
            let nodes = root().each_node().filter(|node| condition.admits(*node));
            self.candidates
                .push((number, nodes.map(Node::id).collect()));
            self.candidates.len() - 1
        });
        let mut nodes = self.candidates[known].1.iter();
        nodes.any(|id| accepts(node.other(*id)))
    }
}

impl RuleCop {
    /// As `Include` and `Exclude`: relative to the config, and also as they are
    /// where the pattern is absolute.
    fn covered(&self, path: &str) -> Vec<bool> {
        let Some(paths) = &self.paths else {
            return vec![true; self.rules.len()];
        };
        let inside = if path.starts_with('/') {
            relative(path, &self.base_dir)
        } else {
            path.to_owned()
        };
        let any = |patterns: &[PathPattern]| {
            let mut patterns = patterns.iter();
            patterns.any(|pattern| {
                pattern.matches(&inside) || pattern.is_anchored() && pattern.matches(path)
            })
        };
        let covers = |paths: &Paths| {
            (paths.include.is_empty() || any(&paths.include)) && !any(&paths.exclude)
        };
        paths.iter().map(covers).collect()
    }

    /// The first rule that `node` breaks. `refused` is told of each that matched
    /// it, and why it didn't count.
    pub(super) fn check<'a>(
        &self,
        node: Node<'a>,
        cx: &mut Cx<'a>,
        refused: Option<Refused<'_>>,
    ) -> Option<(&Rule, Match<'a>)> {
        for (i, rule) in self.rules.iter().enumerate() {
            if rule.pattern.compiled().admits(Slot::Node(node))
                && let Some(found) = self.check_rule(i, node, cx, refused)
            {
                return Some((rule, found));
            }
        }
        None
    }

    /// Apart from `check`, where most nodes are refused.
    #[inline(never)]
    fn check_rule<'a>(
        &self,
        number: usize,
        node: Node<'a>,
        cx: &mut Cx<'a>,
        refused: Option<Refused<'_>>,
    ) -> Option<Match<'a>> {
        let rule = &self.rules[number];
        let refuse = |why| {
            if let Some(refused) = refused {
                refused(number, why);
            }
        };
        let (path, source) = (cx.path(), cx.source());
        let file = cx.state::<File>();
        let covered = file.covered.get_or_insert_with(|| self.covered(path));
        let is_covered = covered[number];
        // The path is known for the whole file, and a match is not.
        if !is_covered && refused.is_none() {
            return None;
        }
        let mut names = NO_NAMES;
        let compiled = rule.pattern.compiled();
        let captures = compiled.capture_past_gate(Slot::Node(node), &[], &mut names)?;
        if !is_covered {
            refuse("path");
            return None;
        }
        file.facts.resize_with(self.rules.len(), Facts::default);
        let mut found = Match {
            node,
            captures,
            names,
            source,
            groups: vec![Group::default(); rule.groups],
        };
        if let Err(why) = rule.check(&mut found, &mut file.facts[number]) {
            refuse(why);
            return None;
        }
        Some(found)
    }
}

type Refused<'r> = &'r dyn Fn(usize, Refusal);

impl Cop for RuleCop {
    fn interests(&self) -> Interests {
        let patterns: Vec<&Pattern> = self.rules.iter().map(|rule| &*rule.pattern).collect();
        Interests::patterns(&patterns)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some((rule, found)) = self.check(node, cx, None) {
            self.report(rule, found, node, cx);
        }
    }
}

impl RuleCop {
    #[inline(never)]
    fn report<'a>(&self, rule: &Rule, found: Match<'a>, node: Node<'a>, cx: &mut Cx<'a>) {
        let place = |target: &Target| target.read(&found).and_then(|(_, at)| at);
        let offense = Offense {
            at: place(&rule.at).unwrap_or(node.span()),
            message: rule.message.fill(&found).into(),
            severity: rule.severity.filter(|_| !self.has_severity),
        };
        cx.report(offense, |fixer, _| {
            let target = |edit: &Edit| match edit {
                Edit::Replace(at, _)
                | Edit::InsertBefore(at, _)
                | Edit::InsertAfter(at, _)
                | Edit::Remove(at) => place(at),
            };
            // Half a fix is none.
            let Some(places) = rule.fix.iter().map(target).collect::<Option<Vec<_>>>() else {
                return;
            };
            for (edit, at) in rule.fix.iter().zip(places) {
                match edit {
                    Edit::Replace(_, text) => fixer.replace(at, text.fill(&found)),
                    Edit::InsertBefore(_, text) => fixer.insert_before(at, text.fill(&found)),
                    Edit::InsertAfter(_, text) => fixer.insert_after(at, text.fill(&found)),
                    Edit::Remove(_) => fixer.remove(at),
                }
            }
        });
    }
}
