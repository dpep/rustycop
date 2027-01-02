//! How often each cop is called on a fixed sample. A cop that asks for more nodes
//! than it needs shows here first: the count is exact, where time is not.
//!
//! ```text
//! UPDATE=1 cargo test --test callbacks
//! ```
//!
//! records the counts. Run it after adding a cop, or after merging branches that
//! did, and read the diff: a count that rose needs a reason.

use rustycop::dev::{Ast, RubyVersion, Source, built_in_scans};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const HEADER: &str = "# Written by: UPDATE=1 cargo test --test callbacks\n";

fn sample(directory: &Path) -> Vec<Ast> {
    let entries = std::fs::read_dir(directory).unwrap();
    let mut files: Vec<PathBuf> = entries.map(|entry| entry.unwrap().path()).collect();
    files.retain(|path| path.extension().is_some_and(|extension| extension == "rb"));
    files.sort();
    let parse = |path: PathBuf| {
        let source = Source::new(path.to_string_lossy(), std::fs::read(&path).unwrap()).unwrap();
        let mut ast = Ast::default();
        ast.parse(source, RubyVersion(3, 4), true).unwrap();
        ast
    };
    files.into_iter().map(parse).collect()
}

fn parse_counts(text: &str) -> BTreeMap<String, u64> {
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    let counts = lines.map(|line| {
        let (cop, count) = line.split_once('\t').expect("a cop, a tab and a count");
        (cop.to_owned(), count.parse().unwrap())
    });
    counts.collect()
}

#[test]
fn cops_are_called_as_often_as_recorded() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/callbacks");
    let trees = sample(&directory);
    let mut counts = BTreeMap::new();
    // RSpec's cops ask for the methods that config names.
    let gems = include_str!("config/gems/gems/rubocop-rspec-3.11.0/config/default.yml");
    for (cop, mut scan) in built_in_scans("", gems).unwrap() {
        for tree in &trees {
            scan.run(tree);
        }
        counts.insert(cop, scan.calls().map(|(_, calls)| calls).sum::<u64>());
    }

    let file = directory.join("counts.tsv");
    if std::env::var_os("UPDATE").is_some() {
        let lines: String = counts.iter().map(|(c, n)| format!("{c}\t{n}\n")).collect();
        std::fs::write(&file, format!("{HEADER}{lines}")).unwrap();
        return;
    }

    let recorded = parse_counts(&std::fs::read_to_string(&file).unwrap());
    let cops = counts.keys().chain(recorded.keys());
    let show = |count: Option<&u64>| count.map_or("none".to_owned(), u64::to_string);
    let mut differences: Vec<String> = cops
        .filter(|cop| counts.get(*cop) != recorded.get(*cop))
        .map(|cop| {
            let (was, is) = (recorded.get(cop), counts.get(cop));
            format!("{cop}: recorded {}, now {}", show(was), show(is))
        })
        .collect();
    differences.dedup();
    assert!(
        differences.is_empty(),
        "callbacks changed:\n{}\n\nA cop called more often costs more: ask for fewer nodes, or \
         record the counts with UPDATE=1 cargo test --test callbacks",
        differences.join("\n")
    );
}
