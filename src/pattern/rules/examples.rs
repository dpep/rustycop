//! A rule's examples: code that breaks it and code that doesn't.

use super::rule::{Reader, RuleCop, Rules};
use super::yaml::{Place, Yaml};
use crate::config::{CopConfig, Map};
use crate::cop::{Cop, CopDef, CopMeta, Cx, Interests};
use crate::testing::{Edit, LintError, Report, lint};
use crate::tree::{Literal, Node, Slot};
use std::sync::{Arc, Mutex};

#[derive(Debug, Default)]
pub(super) struct Examples {
    bad: Vec<Example>,
    good: Vec<Example>,
}

#[derive(Debug)]
struct Example {
    place: Place,
    code: String,
    /// Without one, the rule's paths are not looked at.
    path: Option<String>,
    at: Option<String>,
    message: Option<String>,
    fixed: Option<String>,
}

/// An example that a rule doesn't live up to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleFailure {
    /// From 1, as the column.
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl std::fmt::Display for RuleFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl Examples {
    pub(super) fn read(&mut self, yaml: Yaml<'_>, reader: &mut Reader<'_>) {
        for (key, place, examples) in yaml.entries() {
            let (list, keys): (_, &[&str]) = match key {
                "bad" => (&mut self.bad, &["code", "path", "at", "message", "fixed"]),
                "good" => (&mut self.good, &["code", "path"]),
                _ => {
                    reader.error(place, "examples are `bad` or `good`");
                    continue;
                }
            };
            for yaml in examples.items() {
                list.extend(example(yaml, keys, reader));
            }
        }
        if yaml.value.as_map().is_none() {
            reader.error(yaml.place(), "examples are a mapping with `bad` and `good`");
        }
    }

    pub(super) fn run(&self, name: &str, at: Place, rules: &Rules) -> Vec<RuleFailure> {
        let mut failures = Vec::new();
        let mut fail = |at: Place, message: String| {
            failures.push(RuleFailure {
                line: at.line,
                column: at.column,
                message,
            });
        };
        if self.bad.is_empty() {
            let message = format!("{name} has no `bad` example to show that it finds anything");
            fail(at, message);
        }
        for example in &self.bad {
            if let Err(message) = example.is_bad(name, rules) {
                fail(example.place, message);
            }
        }
        for example in &self.good {
            if let Err(message) = example.is_good(name, rules) {
                fail(example.place, message);
            }
        }
        failures
    }
}

fn example(yaml: Yaml<'_>, keys: &[&str], reader: &mut Reader<'_>) -> Option<Example> {
    let mut example = Example {
        place: yaml.place(),
        code: String::new(),
        path: None,
        at: None,
        message: None,
        fixed: None,
    };
    if yaml.value.as_map().is_none() {
        example.code = reader.text(yaml)?.to_owned();
        return Some(example);
    }
    for (key, place, value) in yaml.entries() {
        if !keys.contains(&key) {
            let message = format!(
                "such an example has no `{key}`; its keys are {}",
                keys.join(", ")
            );
            reader.error(place, message);
            continue;
        }
        let text = reader.text(value)?.to_owned();
        match key {
            "code" => example.code = text,
            "path" => example.path = Some(text),
            "at" => example.at = Some(text),
            "message" => example.message = Some(text),
            _ => example.fixed = Some(text),
        }
    }
    if yaml.get("code").is_none() {
        reader.error(yaml.place(), "this example has no `code`");
    }
    Some(example)
}

/// Why the rules let a node go that their pattern matched.
type Refusals = Arc<Mutex<Vec<&'static str>>>;

struct Watched {
    cop: RuleCop,
    refusals: Refusals,
}

impl Cop for Watched {
    fn interests(&self) -> Interests {
        self.cop.interests()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut refusals = self.refusals.lock().expect("one thread");
        self.cop.check(node, cx, &mut |_, why| refusals.push(why));
        drop(refusals);
        self.cop.on_node(node, cx);
    }
}

impl Example {
    fn lint(&self, name: &str, rules: &Rules) -> Result<(Report, Vec<&'static str>), String> {
        let refusals = Refusals::default();
        let (rules, watching) = (rules.clone(), refusals.clone());
        let has_path = self.path.is_some();
        let def = CopDef {
            name: name.to_owned().into(),
            meta: CopMeta::default(),
            new: Arc::new(move |config: &CopConfig| {
                let cop = if has_path {
                    RuleCop::new(rules.clone(), config).map_err(crate::config::ConfigError)?
                } else {
                    RuleCop::of_any_path(rules.clone())
                };
                let refusals = watching.clone();
                Ok(Box::new(Watched { cop, refusals }))
            }),
        };
        let config = CopConfig::from_sections(name, Map::new());
        let path = self.path.as_deref();
        let report = lint(&def, &config, path, self.code.as_str()).map_err(|err| match err {
            LintError::Config(err) => err.to_string(),
            LintError::Source(_) => format!("this example is not valid Ruby: {err}"),
        })?;
        if let Some(error) = report.errors.first() {
            return Err(format!("the rule failed: {}", error.message));
        }
        let refusals = std::mem::take(&mut *refusals.lock().expect("one thread"));
        Ok((report, refusals))
    }

    fn is_good(&self, name: &str, rules: &Rules) -> Result<(), String> {
        let (report, _) = self.lint(name, rules)?;
        match report.offenses.first() {
            None => Ok(()),
            Some(offense) => {
                let source = self.slice(offense.at.begin_pos, offense.at.end_pos);
                Err(format!(
                    "no offense expected, but there is one at `{source}`: {}",
                    offense.message
                ))
            }
        }
    }

    fn is_bad(&self, name: &str, rules: &Rules) -> Result<(), String> {
        let (report, refusals) = self.lint(name, rules)?;
        let Some(offense) = report.offenses.first() else {
            return Err(self.explain(rules, &refusals));
        };
        let source = self.slice(offense.at.begin_pos, offense.at.end_pos);
        if let Some(at) = self.at.as_ref().filter(|at| **at != source) {
            return Err(format!("the offense is at `{source}`, not `{at}`"));
        }
        let message = self.message.as_ref();
        if let Some(message) = message.filter(|message| **message != offense.message) {
            let found = &offense.message;
            return Err(format!("the message is\n  {found}\nnot\n  {message}"));
        }
        let Some(expected) = &self.fixed else {
            return Ok(());
        };
        let fixed = self.fix(&report);
        match fixed {
            None => {
                Err("there is no fix: the rule has none, or what it names is absent here".into())
            }
            Some(fixed) if fixed.trim_end() != expected.trim_end() => {
                let indent = |text: &str| text.trim_end().replace('\n', "\n  ");
                let (fixed, expected) = (indent(&fixed), indent(expected));
                Err(format!("it is fixed to\n  {fixed}\nnot\n  {expected}"))
            }
            Some(_) => Ok(()),
        }
    }

    fn slice(&self, begin: u32, end: u32) -> String {
        let chars = self.code.chars().skip(begin as usize);
        chars.take((end - begin) as usize).collect()
    }

    /// The code with every fix made, but for those that touch an earlier one.
    fn fix(&self, report: &Report) -> Option<String> {
        let mut edits: Vec<&Edit> = Vec::new();
        for correction in report.offenses.iter().filter_map(|o| o.correction.as_ref()) {
            let touches = |edit: &Edit| {
                let (begin, end) = (edit.at.begin_pos, edit.at.end_pos);
                edits
                    .iter()
                    .any(|other| begin < other.at.end_pos && other.at.begin_pos < end)
            };
            if !correction.edits.iter().any(touches) {
                edits.extend(&correction.edits);
            }
        }
        edits.first()?;
        edits.sort_by_key(|edit| (edit.at.begin_pos, edit.at.end_pos));
        let (mut out, mut done) = (String::new(), 0);
        for edit in edits {
            out += &self.slice(done, edit.at.begin_pos);
            out += &edit.replacement;
            done = edit.at.end_pos;
        }
        Some(out + &self.slice(done, self.code.chars().count() as u32))
    }

    fn explain(&self, rules: &Rules, refusals: &[&'static str]) -> String {
        if let Some(why) = refusals.first() {
            return format!("no offense: `pattern` matches, but `{why}` rules it out");
        }
        let mut message = "no offense: `pattern` matches nothing in this code, which is".to_owned();
        let ruby = CopConfig::from_sections("", Map::new()).target_ruby();
        let version = crate::tree::RubyVersion(ruby.0, ruby.1);
        if let Ok(ast) = crate::tree::Ast::of("example.rb", self.code.clone(), version)
            && let Some(root) = ast.root()
        {
            message += "\n  ";
            sexp(root, 1, &mut message);
        }
        let writes_nil = |text: &str| {
            text.match_indices("nil").any(|(i, _)| {
                let before = text[..i].chars().next_back();
                let after = text[i + 3..].chars().next();
                before.is_none_or(|c| " ({|".contains(c))
                    && after.is_none_or(|c| " )}|".contains(c))
            })
        };
        if rules.iter().any(|rule| writes_nil(rule.pattern.text())) {
            message += "\n`nil` in a pattern is the value `nil`; an absent child is `nil?`";
        }
        message
    }
}

/// A node as `ruby-parse` prints it, and as patterns are written.
fn sexp(node: Node<'_>, depth: usize, out: &mut String) {
    out.push('(');
    out.push_str(node.kind().name());
    for slot in node.slots() {
        match slot {
            Slot::Node(child) => {
                out.push('\n');
                out.push_str(&"  ".repeat(depth + 1));
                sexp(child, depth + 1, out);
            }
            Slot::Nil => out.push_str(" nil"),
            Slot::Name(name) => *out += &format!(" :{name}"),
            Slot::Value(value) => match value {
                Literal::Str(text) => *out += &format!(" {text:?}"),
                Literal::Bytes(bytes) => *out += &format!(" {:?}", String::from_utf8_lossy(bytes)),
                Literal::Int(number) => *out += &format!(" {number}"),
                Literal::Float(number) => *out += &format!(" {number:?}"),
                Literal::BigInt(text) | Literal::Rational(text) | Literal::Complex(text) => {
                    *out += &format!(" {text}");
                }
            },
        }
    }
    out.push(')');
}
