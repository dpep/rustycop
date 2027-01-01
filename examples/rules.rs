//! Runs the cops of a YAML rule file, each on its own examples or all on files.
//!
//!     cargo run --release --example rules -- RULES.yml
//!     cargo run --release --example rules -- RULES.yml DIRECTORY < paths
//!
//! The second prints each offense as a line of JSON. Paths are relative to the
//! directory, which is what `path` in a rule sees.

use rustycop::plugin::{CopConfig, Map, RuleFile};
use rustycop::testing::lint;
use std::io::BufRead;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = RuleFile::read(&std::fs::read_to_string(&args[0]).unwrap());
    for problem in &file.problems {
        eprintln!("{}:{problem}", args[0]);
    }
    let Some(root) = args.get(1) else {
        let failures = file.cops.iter().flat_map(|cop| cop.test());
        let count = failures
            .map(|failure| eprintln!("{}:{failure}", args[0]))
            .count();
        eprintln!("{} cops, {count} failures", file.cops.len());
        std::process::exit(i32::from(count > 0 || !file.problems.is_empty()));
    };
    let cops: Vec<_> = file.cops.iter().map(|cop| cop.def()).collect();
    for path in std::io::stdin().lock().lines().map(Result::unwrap) {
        let source = std::fs::read(format!("{root}/{path}")).unwrap();
        for cop in &cops {
            let config = CopConfig::from_sections(&cop.name, Map::new());
            let Ok(report) = lint(cop, &config, Some(&path), source.clone()) else {
                eprintln!("{path} is not valid");
                break;
            };
            for error in &report.errors {
                eprintln!("{path}: {error:?}");
            }
            for offense in &report.offenses {
                let at = &offense.at;
                let place = [at.start_line, at.start_column, at.last_line, at.last_column];
                let (length, message) = (at.length(), &offense.message);
                let fixable = offense.correction.is_some();
                let line = serde_json::json!([path, cop.name, place, length, message, fixable]);
                println!("{line}");
            }
        }
    }
}
