//! Replays RuboCop's own specs against our cops.
//!
//! ```text
//! cargo test --test conformance                        every cop we have
//! cargo test --test conformance -- --cop Style/Not     one cop, which must be ported
//! cargo test --test conformance -- --cop Style         a department's ported cops
//! ```
//!
//! `--failures N` prints more than the first 3 failing examples of each cop.

// `Case::prior` waits for an adapter to `Lint/RedundantCopDisableDirective`.
#![expect(dead_code)]

mod adapter;
mod fixture;
mod offense;
mod runner;

use runner::Known;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match conformance(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("conformance: {error}");
            ExitCode::from(2)
        }
    }
}

fn conformance(args: &[String]) -> Result<bool, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut wanted = Vec::new();
    let mut shown = 3;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--cop" => wanted.push(value()?.clone()),
            "--failures" => shown = value()?.parse().map_err(|_| "--failures needs a number")?,
            cop if cop.contains('/') => return Err(format!("say --cop {cop}")),
            // `cargo test NAME` reaches every test binary: behave as the others do.
            name if !name.starts_with('-') && !"conformance".contains(name) => {
                println!("conformance: nothing run, {name} is a filter for other tests");
                return Ok(true);
            }
            _ => {}
        }
    }

    let load = |set: &str| fixture::load(&root.join("tests/fixtures").join(set));
    let mut cops = load("rubocop")?;
    let mut ours = load("ours")?;
    for gem in rustycop::dev::gems() {
        cops.extend(load(gem)?);
        ours.extend(load(&format!("ours-{gem}"))?);
    }
    for ours in ours {
        let recorded = cops.iter_mut().find(|recorded| recorded.cop == ours.cop);
        let recorded = recorded.ok_or(format!("ours: there is no cop {}", ours.cop))?;
        recorded.cases.extend(ours.cases);
    }
    let known = root.join("tests/fixtures/known-differences.tsv");
    let known = std::fs::read_to_string(&known).map_err(|e| format!("{}: {e}", known.display()))?;
    let known = Known::parse(&known).map_err(|e| format!("known-differences.tsv: {e}"))?;
    if let Some(cop) = runner::unknown_cops(&cops, &known).first() {
        return Err(format!("known-differences.tsv: there is no cop {cop}"));
    }
    let sources = runner::cop_sources(&root.join("src/cops"));
    let missing = runner::without_fixtures(&cops, &sources);
    if !missing.is_empty() {
        let missing = missing.join(", ");
        return Err(format!("no fixtures are loaded for {missing}"));
    }
    for name in &wanted {
        if !cops.iter().any(|c| matches(&c.cop, name)) {
            return Err(format!("there is no cop or department {name}"));
        }
    }
    cops.retain(|c| wanted.is_empty() || wanted.iter().any(|name| matches(&c.cop, name)));

    let reports = runner::run(&adapter::lint, &cops, &known, &sources);

    let (text, ok) = runner::summary(&reports, &wanted, shown);
    print!("{text}");
    Ok(ok)
}

fn matches(cop: &str, name: &str) -> bool {
    cop == name
        || cop
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('/'))
}
