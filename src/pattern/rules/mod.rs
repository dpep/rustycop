//! Cops written in YAML. `docs/custom-cops.md` describes the format.

mod examples;
mod rule;
mod template;
mod yaml;

pub use examples::RuleFailure;

use crate::config::CopConfig;
use crate::cop::{CopDef, CopMeta};
use examples::Examples;
use rule::{Mistake, Reader, RuleCop, Rules};
use std::sync::Arc;
use yaml::{Document, Place, Yaml};

/// The cops of one rule file, and what is wrong with it.
#[derive(Debug, Default)]
pub struct RuleFile {
    /// Those without a mistake in them.
    pub cops: Vec<RuleDef>,
    /// In the order of the file.
    pub problems: Vec<RuleProblem>,
}

/// A cop written in YAML.
#[derive(Debug)]
pub struct RuleDef {
    name: String,
    at: Place,
    rules: Rules,
    examples: Examples,
}

/// Something wrong with a rule file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleProblem {
    /// From 1, as the column.
    pub line: u32,
    pub column: u32,
    /// `None` when it isn't about one cop.
    pub cop: Option<String>,
    pub message: String,
    /// The cop is left out. Otherwise it works, but probably not as meant, or
    /// slowly.
    pub is_error: bool,
}

/// `12:5: Acme/NoSleep: there is no node type `sned``
impl std::fmt::Display for RuleProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: ", self.line, self.column)?;
        if let Some(cop) = &self.cop {
            write!(f, "{cop}: ")?;
        }
        if !self.is_error {
            f.write_str("warning: ")?;
        }
        f.write_str(&self.message)
    }
}

impl RuleFile {
    /// Reads the text of a rule file. A mistake in one cop leaves the others.
    pub fn read(text: &str) -> Self {
        let mut file = Self::default();
        let document = match Document::parse(text) {
            Ok(document) => document,
            Err((at, message)) => {
                file.problem(at, None, message, true);
                return file;
            }
        };
        for (key, at) in &document.duplicates {
            file.problem(*at, None, format!("`{key}` is here a second time"), true);
        }
        let root = document.root();
        if root.value.as_map().is_none() && *root.value != crate::config::Value::Null {
            let message =
                "a rule file is a mapping of cop names, such as `Acme/NoSleep:`, to rules";
            file.problem(root.place(), None, message.to_owned(), true);
        }
        for (name, at, yaml) in root.entries() {
            file.cop(name, at, yaml);
        }
        file.problems
            .sort_by_key(|problem| (problem.line, problem.column));
        file
    }

    fn problem(&mut self, at: Place, cop: Option<&str>, message: String, is_error: bool) {
        let problem = RuleProblem {
            line: at.line,
            column: at.column,
            cop: cop.map(str::to_owned),
            message,
            is_error,
        };
        // Each of several patterns finds the same mistakes in what they share.
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    fn cop(&mut self, name: &str, at: Place, yaml: Yaml<'_>) {
        if !is_cop_name(name) {
            let message = "a cop is called `Department/Name`, as in `Acme/NoSleep`";
            self.problem(at, Some(name), message.to_owned(), true);
            return;
        }
        let mut mistakes: Vec<Mistake> = Vec::new();
        let mut reader = Reader::new(&mut mistakes);
        let mut rules = Vec::new();
        let mut examples = Examples::default();
        for yaml in yaml.items() {
            rules.extend(reader.rules(at, yaml));
            if let Some(yaml) = yaml.get("examples") {
                examples.read(yaml, &mut reader);
            }
        }
        let is_usable = !mistakes.iter().any(|mistake| mistake.is_error);
        for Mistake {
            at,
            message,
            is_error,
        } in mistakes
        {
            self.problem(at, Some(name), message, is_error);
        }
        if is_usable {
            self.cops.push(RuleDef {
                name: name.to_owned(),
                at,
                rules: rules.into(),
                examples,
            });
        }
    }
}

fn is_cop_name(name: &str) -> bool {
    let is_camel = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_uppercase())
            && part.chars().all(|c| c.is_ascii_alphanumeric())
    };
    name.contains('/') && name.split('/').all(is_camel)
}

impl RuleDef {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The cop, as any other.
    pub fn def(&self) -> CopDef {
        let rules = self.rules.clone();
        CopDef {
            name: self.name.clone().into(),
            meta: CopMeta::default(),
            new: Arc::new(move |config: &CopConfig| {
                let cop = RuleCop::new(rules.clone(), config);
                Ok(Box::new(cop.map_err(crate::config::ConfigError)?))
            }),
        }
    }

    /// Runs the cop on its own examples.
    pub fn test(&self) -> Vec<RuleFailure> {
        self.examples.run(&self.name, self.at, &self.rules)
    }
}
