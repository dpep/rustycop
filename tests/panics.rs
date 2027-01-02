//! Lints and corrects damaged code with every cop, and looks for nothing but panics.
//! The code is made from the recorded examples, the same each time.
//!
//! ```text
//! SEED=7 FILES=100000 cargo test --release --test panics
//! ```
//!
//! makes other code, and more of it. The files of a run that fails are kept.

// The fields that only the conformance tests read.
#[allow(dead_code)]
#[path = "conformance/fixture.rs"]
mod fixture;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How many files a run has without `FILES`.
const FILES: usize = 4000;

/// Code that once ended a run.
const KNOWN: [&str; 1] = ["x = /(?é)/\n"];

/// Their fixes raise in RuboCop too, for two edits of the same place.
const MAY_FAIL: [&str; 2] = [
    "Layout/EmptyLinesAroundAccessModifier",
    "Layout/EmptyLineBetweenDefs",
];

/// SplitMix64.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % limit as u64) as usize
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn pick<'t>(&mut self, all: &[&'t str]) -> &'t str {
        all[self.below(all.len())]
    }

    /// Where some character of the text starts, or its end.
    fn place(&mut self, text: &str) -> usize {
        text.floor_char_boundary(self.below(text.len() + 1))
    }
}

const LETTERS: [&str; 4] = ["é", "日", "ß", "😀"];

#[rustfmt::skip]
const JUNK: [&str; 30] = [
    "é", "\t", "\r", "\u{a0}", "\u{3000}", "\x0b", "\x0c", "\0", "\"é\"", "'日'", "# é\n", "\\\n",
    " ", "\n\n", "\u{feff}", ";", "(", ")", "#{", "é = 1\n", "__END__\n", "=begin\n", "=end\n",
    "<<~é\n", "%w[", "@", "$", "?", "# rubocop:disable all\n", "# encoding: ascii-8bit\n",
];

fn damage(random: &mut Random, code: &mut String, others: &[(String, String)]) {
    match random.below(9) {
        0 | 1 => {
            for _ in 0..=random.below(3) {
                code.insert_str(random.place(code), random.pick(&JUNK));
            }
        }
        // Where only some letters have a meaning.
        8 => {
            let signs = code.match_indices(['\\', '?', '@', '$', '%', '/', '{', ':']);
            let signs: Vec<usize> = signs.map(|(at, _)| at + 1).collect();
            if !signs.is_empty() {
                code.insert_str(signs[random.below(signs.len())], random.pick(&LETTERS));
            }
        }
        // Letters outside ASCII: in names, or anywhere.
        kind @ (2 | 3) => {
            let mut out = String::new();
            let mut previous = ' ';
            for c in code.chars() {
                let is_in_name = previous.is_alphanumeric() || previous == '_';
                match c.is_ascii_lowercase() && (kind == 3 || is_in_name) && random.one_in(12) {
                    true => out.push_str(random.pick(&LETTERS)),
                    false => out.push(c),
                }
                previous = c;
            }
            *code = out;
        }
        4 => {
            let start = random.place(code);
            let end = code.ceil_char_boundary((start + 1 + random.below(6)).min(code.len()));
            code.replace_range(start..end, "");
        }
        5 => {
            let skipped = random.below(code.lines().count().max(1));
            let lines = code.split_inclusive('\n').enumerate();
            *code = lines
                .filter(|(n, _)| *n != skipped)
                .map(|(_, line)| line)
                .collect();
        }
        6 => match random.below(3) {
            0 => *code = code.trim_end().into(),
            1 => *code = code.replace('\n', "\r\n"),
            _ => *code = code.replacen('\n', "\r\r\n", 1),
        },
        _ => {
            *code = [
                code.trim_end(),
                random.pick(&[" ", "; ", "\n", " # é "]),
                &others[random.below(others.len())].1,
            ]
            .concat();
        }
    }
}

/// The file names and code of all recorded examples.
fn examples() -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    let mut examples = Vec::new();
    for dir in ["rubocop", "ours", "rubocop-rspec", "ours-rubocop-rspec"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(dir);
        for case in fixture::load(&dir)
            .unwrap()
            .into_iter()
            .flat_map(|c| c.cases)
        {
            let name = case.file.filter(|file| !file.starts_with('/'));
            let name = name.unwrap_or_else(|| "a_spec.rb".into());
            if let Ok(code) = String::from_utf8(case.source)
                && seen.insert(code.clone())
            {
                examples.push((name, code));
            }
        }
    }
    examples
}

fn number(variable: &str) -> Option<usize> {
    let text = std::env::var(variable).ok()?;
    Some(text.parse().expect("a number"))
}

/// What the program says of its own failures.
fn panics(root: &Path, args: &[&str]) -> Vec<String> {
    let run = Command::new(env!("CARGO_BIN_EXE_rustycop"))
        .args(["--no-fallback", "--cache", "false", "-f", "quiet"])
        .args(["-f", "json", "-o", "../report.json"])
        .args(args)
        .current_dir(root)
        .env_clear()
        .env(
            "GEM_HOME",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/config/gems"),
        )
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr);
    if !matches!(run.status.code(), Some(0 | 1)) {
        return vec![format!("{args:?} ended with {}:\n{said}", run.status)];
    }
    let mut lines = said.lines();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        let is_expected = || MAY_FAIL.iter().any(|cop| line.contains(cop));
        if line.contains("RustyCop panicked") {
            found.push(line.trim().to_owned());
        } else if line.starts_with("An error occurred while") && !is_expected() {
            found.push(format!("{line} {}", lines.next().unwrap_or_default()));
        }
    }
    found
}

#[test]
fn no_code_makes_it_panic() {
    let examples = examples();
    let seed = number("SEED").unwrap_or(1);
    let mut random = Random(seed as u64);
    let root = PathBuf::from(format!("/tmp/rustycop-panics-{}", std::process::id()));
    let config = "plugins: rubocop-rspec\n\
                  AllCops: {EnabledByDefault: true, SuggestExtensions: false, TargetRubyVersion: 3.4}\n";
    let old = "inherit_from: ../.rubocop.yml\nAllCops: {TargetRubyVersion: 2.7}\n";
    let code = root.join("code");
    std::fs::create_dir_all(code.join("old")).unwrap();
    std::fs::write(code.join(".rubocop.yml"), config).unwrap();
    std::fs::write(code.join("old/.rubocop.yml"), old).unwrap();

    let write = |n: usize, name: &str, text: &str| {
        let dir = if n.is_multiple_of(4) { "old" } else { "new" };
        let path = code.join(dir).join(n.to_string()).join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let count = number("FILES").unwrap_or(FILES);
    for n in 0..count {
        let (name, mut text) = examples[random.below(examples.len())].clone();
        for _ in 0..=random.below(2) {
            damage(&mut random, &mut text, &examples);
        }
        write(n, &name, &text);
    }
    for (n, text) in KNOWN.iter().enumerate() {
        write(count + 2 * n, "known.rb", text);
        write(count + 2 * n + 1, "known.rb", text);
    }

    let mut found = panics(&code, &[]);
    let report = std::fs::read_to_string(root.join("report.json")).unwrap();
    for cop in ["RSpec/", "Style/Copyright", "Bundler/", "Lint/Syntax"] {
        assert!(
            !found.is_empty() || report.contains(cop),
            "{cop} didn't run"
        );
    }
    found.extend(panics(&code, &["-A"]));
    assert!(
        found.is_empty(),
        "{} with SEED={seed}, in {}:\n{}",
        found.len(),
        code.display(),
        found[..found.len().min(20)].join("\n")
    );
    std::fs::remove_dir_all(root).unwrap();
}
