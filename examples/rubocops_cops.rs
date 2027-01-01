//! Runs an installed RuboCop's own cops, read from their source, over the
//! recorded examples of `tests/fixtures/rubocop`.
//!
//!     cargo run --release --example rubocops_cops -- GEM/lib/rubocop/cop [COP...]
//!
//! For each cop: `equal`, `wrong` or `refused`, and how many of its examples
//! went to Ruby. Naming cops shows what differs, and why others go to Ruby.

#[allow(dead_code)]
#[path = "../tests/conformance/fixture.rs"]
mod fixture;
#[path = "../tests/conformance/offense.rs"]
mod offense;
#[allow(dead_code)]
#[path = "../tests/conformance/runner.rs"]
mod runner;

use fixture::Case;
use runner::{Known, Outcome, Status};
use rustycop::plugin::{CopConfig, CopDef};
use rustycop::testing::{self, LintError};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn ruby_files(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            ruby_files(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rb") {
            into.push(path);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, wanted) = args.split_first().expect("the directory of RuboCop's cops");
    let mut paths = Vec::new();
    ruby_files(Path::new(dir), &mut paths);
    paths.sort();
    let files: Vec<(String, String)> = paths
        .iter()
        .map(|path| {
            let short = path.strip_prefix(dir).unwrap().to_str().unwrap().to_owned();
            (short, std::fs::read_to_string(path).unwrap())
        })
        .collect();
    const DEPARTMENTS: [&str; 9] = [
        "bundler",
        "gemspec",
        "layout",
        "lint",
        "metrics",
        "migration",
        "naming",
        "security",
        "style",
    ];
    const SHARED: [&str; 4] = ["mixin", "correctors", "utils", "variable_force"];
    let (mut cops, mut others) = (Vec::new(), Vec::new());
    for (path, code) in &files {
        let parts: Vec<&str> = path.split('/').collect();
        match parts[..] {
            [department, _] if DEPARTMENTS.contains(&department) => cops.push((&**path, &**code)),
            [shared, ..] if SHARED.contains(&shared) || DEPARTMENTS.contains(&shared) => {
                others.push((&**path, &**code));
            }
            ["util.rb" | "exclude_limit.rb" | "base.rb"] => others.push((&**path, &**code)),
            _ => {}
        }
    }
    let mut defs: HashMap<String, CopDef> = HashMap::new();
    let mut refused = BTreeMap::new();
    for found in rustycop::rubycop::read_rubocops_own(&cops, &others) {
        match found.cop {
            Ok(cop) => drop(defs.insert(found.name, cop.def())),
            Err(why) => drop(refused.insert(found.name, why)),
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let parser = std::fs::read_to_string(root.join("tests/rubycop/parser.tsv")).unwrap();
    let is_listed = |cop: &str, id: &str| parser.contains(&format!("{cop}\t{id}\t"));
    let handed: Mutex<BTreeMap<String, Vec<String>>> = Mutex::default();
    let lint = |case: &Case| {
        let Some(cop) = defs.get(&case.cop) else {
            return Outcome::NotPorted;
        };
        let config = case.config.iter().map(|(k, v)| (k, v.clone()));
        let config = CopConfig::from_sections(&case.cop, config.collect());
        match testing::lint(cop, &config, case.file.as_deref(), case.source.clone()) {
            Ok(report) if !report.handed_over.is_empty() => {
                let reason = report.handed_over[0].reason.clone();
                let mut handed = handed.lock().unwrap();
                handed.entry(case.cop.clone()).or_default().push(reason);
                Outcome::Found(case.expected.clone(), case.allowed.clone())
            }
            Ok(report) => offense::outcome(report),
            Err(LintError::Source(None)) => {
                let mut handed = handed.lock().unwrap();
                let reasons = handed.entry(case.cop.clone()).or_default();
                reasons.push("a file that isn't UTF-8".into());
                Outcome::Found(case.expected.clone(), case.allowed.clone())
            }
            // `tests/rubycop/parser.tsv` lists these.
            Err(LintError::Source(Some(_))) => {
                if !case.expected.is_empty() && !is_listed(&case.cop, &case.id) {
                    return Outcome::Error("Prism rejects it".into());
                }
                Outcome::Found(case.expected.clone(), case.allowed.clone())
            }
            Err(error) => Outcome::Error(error.to_string()),
        }
    };
    let mut cases = fixture::load(&root.join("tests/fixtures/rubocop")).unwrap();
    cases.retain(|cop| wanted.is_empty() || wanted.contains(&cop.cop));
    let reports = runner::run(&lint, &cases, &Known::default(), &BTreeSet::new());
    let handed = handed.into_inner().unwrap();
    for report in &reports {
        let ruby = handed.get(&report.cop).map_or(0, Vec::len);
        let result = match report.status {
            Status::NotPorted => "refused",
            Status::Failed => "wrong",
            _ => "equal",
        };
        println!("{result}\t{}\t{}\t{ruby}", report.cop, report.cases);
        for why in refused.get(&report.cop).into_iter().flatten() {
            println!("\tfor {why}");
        }
        let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
        for reason in handed.get(&report.cop).into_iter().flatten() {
            *reasons.entry(reason).or_default() += 1;
        }
        for (reason, count) in reasons {
            println!("\t{count} at {reason}");
        }
        if !wanted.is_empty() || std::env::var_os("FAILURES").is_some() {
            for failure in report.failures.iter().take(4) {
                println!("{failure}");
            }
        }
    }
}
