//! For this repository's examples and scripts. Not part of the API.

pub use crate::scopes::dump as dump_scopes;
pub use crate::source::Source;
pub use crate::tree::{Ast, ParseError, RubyVersion, dump};

use crate::config::{Config, ConfigError};
use crate::cop::{Cop, CopDef};
use crate::engine::{ActiveCop, Plan, Scanner};

/// Parses without building a tree, to measure the parse alone.
pub fn parse_only(source: &Source, version: RubyVersion) -> u32 {
    Ast::parse_only(source, version)
}

/// A scan for each built-in cop alone, with RuboCop's defaults and this YAML.
///
/// # Errors
/// When the config is invalid.
pub fn built_in_scans(yaml: &str) -> Result<Vec<(String, Scan)>, ConfigError> {
    let config = Config::from_yaml(yaml)?;
    let scan = |def: CopDef| {
        let name = def.name.to_string();
        let cop = ActiveCop::new(0, &def, &config.cop(&name))?;
        Ok((name, Scan::of(vec![cop])))
    };
    crate::cops::all().into_iter().map(scan).collect()
}

/// Runs cops over trees that are already built.
pub struct Scan {
    plan: Plan,
    scanner: Scanner,
    calls: Vec<u64>,
}

impl Scan {
    pub fn new<C: Cop + 'static>(cops: impl IntoIterator<Item = (String, C)>) -> Self {
        let cops = cops.into_iter();
        Self::of(
            cops.map(|(name, cop)| ActiveCop::plain(&name, cop))
                .collect(),
        )
    }

    fn of(cops: Vec<ActiveCop>) -> Self {
        Self {
            calls: vec![0; cops.len()],
            plan: Plan::new(cops),
            scanner: Scanner::default(),
        }
    }

    /// Returns the number of offenses.
    pub fn run(&mut self, ast: &Ast) -> usize {
        let report = self
            .scanner
            .scan(ast, &self.plan, &|_| true, &|_, _, _| false);
        for (total, calls) in self.calls.iter_mut().zip(&self.scanner.calls) {
            *total += calls;
        }
        report.offenses.len()
    }

    /// How often each cop was called so far.
    pub fn calls(&self) -> impl Iterator<Item = (&str, u64)> {
        let names = self.plan.cops.iter().map(|cop| &**cop.name());
        names.zip(self.calls.iter().copied())
    }
}
