//! Replays RuboCop's own specs against our cops.
//!
//! ```text
//! cargo test --test conformance                        every cop we have
//! cargo test --test conformance -- --cop Style/Not     one cop, which must be ported
//! cargo test --test conformance -- --cop Style         a department's ported cops
//! ```
//!
//! `--failures N` prints more than the first 3 failing examples of each cop.

// The stub adapter reads nothing of a case. Remove with the stub.
#![expect(dead_code)]

mod adapter;
mod fixture;
mod runner;

use runner::{Known, Status};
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
            // `cargo test NAME` reaches every test binary: behave as the others do.
            name if !name.starts_with('-') && !"conformance".contains(name) => return Ok(true),
            _ => {}
        }
    }

    let mut cops = fixture::load(&root.join("tests/fixtures/rubocop"))?;
    let known = root.join("tests/fixtures/known-differences.tsv");
    let known = std::fs::read_to_string(&known).map_err(|e| format!("{}: {e}", known.display()))?;
    let known = Known::parse(&known).map_err(|e| format!("known-differences.tsv: {e}"))?;
    if let Some(cop) = runner::unknown_cops(&cops, &known).first() {
        return Err(format!("known-differences.tsv: there is no cop {cop}"));
    }
    for name in &wanted {
        if !cops.iter().any(|c| matches(&c.cop, name)) {
            return Err(format!("there is no cop or department {name}"));
        }
    }
    cops.retain(|c| wanted.is_empty() || wanted.iter().any(|name| matches(&c.cop, name)));

    let sources = runner::cop_sources(&root.join("src/cops"));
    let reports = runner::run(&adapter::lint, &cops, &known, &sources);

    let mut ok = true;
    for report in &reports {
        let asked = wanted.contains(&report.cop);
        if report.status == Status::NotPorted {
            if asked {
                println!("not ported   {}", report.cop);
                ok = false;
            }
            continue;
        }
        let label = match report.status {
            Status::Passed => "passed",
            Status::Failed => "FAILED",
            Status::Unexercised => "unexercised",
            Status::NotPorted => unreachable!(),
        };
        let known = match report.known {
            0 => String::new(),
            n => format!(", {n} known differences"),
        };
        println!("{label:<12} {} ({} cases{known})", report.cop, report.cases);
        for failure in report.failures.iter().take(shown) {
            println!("{failure}");
        }
        if report.failures.len() > shown {
            println!("  and {} more\n", report.failures.len() - shown);
        }
        ok &= report.failures.is_empty();
    }

    let count = |status| reports.iter().filter(|r| r.status == status).count();
    println!(
        "conformance: {} passed, {} failed, {} unexercised, {} not ported",
        count(Status::Passed),
        count(Status::Failed),
        count(Status::Unexercised),
        count(Status::NotPorted)
    );
    Ok(ok)
}

fn matches(cop: &str, name: &str) -> bool {
    cop == name
        || cop
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('/'))
}
