//! The harness must be able to fail. Each test hands it a linter that is wrong
//! in one way, over every recorded cop, and checks that it notices that.

// The fields only an engine reads.
#[allow(dead_code)]
#[path = "conformance/fixture.rs"]
mod fixture;
#[path = "conformance/runner.rs"]
mod runner;

use fixture::{Case, CopCases, Offense};
use runner::{CopReport, Known, Linter, Outcome, Status};
use rustycop::testing::{Allowed, Settings};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn recorded() -> &'static [CopCases] {
    static CASES: OnceLock<Vec<CopCases>> = OnceLock::new();
    CASES.get_or_init(|| fixture::load(&fixtures()).unwrap())
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rubocop")
}

fn one(cop: &str) -> Vec<CopCases> {
    let found = recorded().iter().find(|c| c.cop == cop);
    vec![found.unwrap().clone()]
}

fn run(linter: &dyn Linter, cops: &[CopCases]) -> Vec<CopReport> {
    runner::run(linter, cops, &Known::default(), &BTreeSet::new())
}

fn not(known: &str, linter: &dyn Linter) -> CopReport {
    let known = Known::parse(known).unwrap();
    let mut reports = runner::run(linter, &one("Style/Not"), &known, &BTreeSet::new());
    reports.remove(0)
}

fn rubocop(case: &Case) -> Outcome {
    Outcome::Found(case.expected.clone(), case.allowed.clone())
}

fn exercised(cop: &CopCases) -> bool {
    cop.cases.iter().any(|case| !case.expected.is_empty())
}

#[test]
fn a_cop_without_fixtures_is_noticed() {
    let sources = ["style/not", "performance/detect"].map(String::from).into();
    let missing = runner::without_fixtures(&one("Style/Not"), &sources);
    assert_eq!(missing, ["performance/detect"]);
}

#[test]
fn rubocops_own_answers_pass_where_a_fixture_expects_an_offense() {
    let reports = run(&rubocop, recorded());
    assert_eq!(reports.len(), recorded().len());
    for (report, cop) in reports.iter().zip(recorded()) {
        if exercised(cop) {
            assert_eq!(report.status, Status::Passed, "{}", report.cop);
            assert_eq!(report.cases, cop.cases.len());
            assert!(report.failures.is_empty(), "{}", report.cop);
        } else {
            assert_eq!(report.status, Status::Unexercised, "{}", report.cop);
            assert!(report.failures[0].contains("proves nothing"));
        }
    }
}

#[test]
fn a_cop_that_never_fires_never_passes() {
    for report in run(
        &|_: &Case| Outcome::Found(vec![], Allowed::default()),
        recorded(),
    ) {
        assert_ne!(report.status, Status::Passed, "{}", report.cop);
        assert!(!report.failures.is_empty(), "{}", report.cop);
    }
}

/// One wrong offense in one case must fail every cop that has such an offense.
#[test]
fn each_field_of_an_offense_is_compared() {
    /// Changes the offenses, or says that it cannot.
    type Mistake = fn(&mut Vec<Offense>) -> bool;
    fn first(offenses: &mut [Offense], change: fn(&mut Offense)) -> bool {
        offenses.first_mut().map(change).is_some()
    }
    fn fixed(offenses: &mut [Offense], change: fn(&mut Offense)) -> bool {
        let fixed = offenses.iter_mut().find(|o| {
            let edits = o.correction.as_ref().map(|c| c.edits.len());
            edits.is_some_and(|n| n > 0)
        });
        fixed.map(change).is_some()
    }
    let mistakes: [(&str, Mistake); 13] = [
        ("start line", |o| first(o, |o| o.start_line += 1)),
        ("start column", |o| first(o, |o| o.start_column += 1)),
        ("last line", |o| first(o, |o| o.last_line += 1)),
        ("last column", |o| first(o, |o| o.last_column += 1)),
        ("length", |o| first(o, |o| o.length += 1)),
        ("severity", |o| first(o, |o| o.severity = "info".into())),
        ("message", |o| first(o, |o| o.message.push('.'))),
        ("correctable", |o| first(o, |o| o.correctable ^= true)),
        ("missing correction", |o| fixed(o, |o| o.correction = None)),
        ("correction safety", |o| {
            fixed(o, |o| o.correction.as_mut().unwrap().safe ^= true)
        }),
        ("edit", |o| {
            fixed(o, |o| {
                let edits = &mut o.correction.as_mut().unwrap().edits;
                edits[0].replacement.push(' ');
            })
        }),
        ("missing offense", |o| o.pop().is_some()),
        // The same offense twice: a set would not see it.
        ("extra offense", |o| {
            let again = o.first().cloned();
            let found = again.is_some();
            o.extend(again);
            found
        }),
    ];
    for (name, mistake) in mistakes {
        let mut tried = 0;
        for cop in recorded() {
            let wrong = |case: &Case| mistake(&mut case.expected.clone());
            let Some(target) = cop.cases.iter().find(|case| wrong(case)) else {
                continue;
            };
            tried += 1;
            let linter = |case: &Case| {
                let mut offenses = case.expected.clone();
                if case.id == target.id {
                    mistake(&mut offenses);
                }
                Outcome::Found(offenses, case.allowed.clone())
            };
            let report = &run(&linter, std::slice::from_ref(cop))[0];
            assert_eq!(report.status, Status::Failed, "{name}: {}", cop.cop);
            assert_eq!(report.failures.len(), 1, "{name}: {}", cop.cop);
            assert!(report.failures[0].starts_with(&target.id), "{name}");
        }
        assert!(tried > 300, "{name} was tried on {tried} cops only");
    }
}

/// Every cop that notes settings for todo files fails if it forgets one, or gets
/// it wrong, in a single file.
#[test]
fn what_would_allow_an_offense_is_compared() {
    type Mistake = fn(Vec<Vec<String>>) -> Vec<Vec<String>>;
    let mistakes: [(&str, Mistake); 3] = [
        ("nothing noted", |_| Vec::new()),
        ("a note missing", |mut notes| {
            notes.pop();
            notes
        }),
        ("another value", |mut notes| {
            let value = notes.last_mut().unwrap().last_mut().unwrap();
            *value = match value.as_str() {
                "none" => return Vec::new(),
                "true" => "false".into(),
                "false" => "true".into(),
                other => format!("{other}1"),
            };
            notes
        }),
    ];
    for (name, mistake) in mistakes {
        let mut tried = 0;
        for cop in recorded() {
            let notes = |case: &Case| case.allowed.lines();
            let Some(target) = cop.cases.iter().find(|case| !notes(case).is_empty()) else {
                continue;
            };
            tried += 1;
            let linter = |case: &Case| {
                let mut allowed = case.allowed.clone();
                if case.id == target.id {
                    allowed = Allowed::default();
                    for note in mistake(notes(case)) {
                        allowed.read(&note).unwrap();
                    }
                }
                Outcome::Found(case.expected.clone(), allowed)
            };
            let report = &run(&linter, std::slice::from_ref(cop))[0];
            assert_eq!(report.status, Status::Failed, "{name}: {}", cop.cop);
            assert!(report.failures[0].contains("for a todo file"), "{name}");
        }
        assert!(tried > 40, "{name} was tried on {tried} cops only");
    }
}

/// `todo.json` has what RuboCop itself made of a few examples in a row.
#[test]
fn notes_on_several_files_add_up_as_in_rubocop() {
    type Pairs<T> = Vec<(String, T)>;
    let path = fixtures().with_file_name("todo.json");
    let runs = std::fs::read(path).unwrap();
    let runs: serde_json::Value = serde_json::from_slice(&runs).unwrap();
    let mut cops = BTreeSet::new();
    for run in runs.as_array().unwrap() {
        let [cop, files, options, limits] = &run.as_array().unwrap()[..] else {
            panic!("{run}")
        };
        let cop = cop.as_str().unwrap();
        let cases = &one(cop)[0].cases;
        let examples = cases.iter().filter(|case| !case.id.ends_with("/corrected"));
        let examples: Vec<&Case> = examples.collect();
        let mut settings = Settings::default();
        for file in files.as_array().unwrap() {
            settings.add(&examples[file.as_u64().unwrap() as usize].allowed);
        }
        let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
        let pairs = |list: &serde_json::Value| -> Pairs<serde_json::Value> {
            let pairs = list.as_array().unwrap().iter();
            pairs
                .map(|pair| (text(&pair[0]), pair[1].clone()))
                .collect()
        };
        let mut ours: Pairs<serde_json::Value> = Vec::new();
        if settings.is_none {
            ours.push(("Enabled".into(), "false".into()));
        }
        ours.extend(settings.options.into_iter().map(|(k, v)| (k, v.into())));
        assert_eq!(ours, pairs(options), "{cop} {files}");
        let mut ours: Pairs<serde_json::Value> = settings
            .limits
            .into_iter()
            .map(|(k, v)| (k, v.into()))
            .collect();
        ours.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(ours, pairs(limits), "{cop} {files}");
        cops.insert(cop.to_string());
    }
    assert!(cops.len() > 40, "{} cops", cops.len());
}

#[test]
fn the_run_fails_when_a_cop_does_or_a_wanted_one_is_not_ported() {
    let summary = |linter: &dyn Linter, wanted: &[&str]| {
        let wanted: Vec<String> = wanted.iter().map(|cop| cop.to_string()).collect();
        runner::summary(&run(linter, &one("Style/Not")), &wanted, 2)
    };
    let (text, ok) = summary(&rubocop, &["Style/Not"]);
    assert!(ok && text.contains("1 passed, 0 failed"), "{text}");
    let (text, ok) = summary(&|_: &Case| Outcome::Found(vec![], Allowed::default()), &[]);
    assert!(!ok && text.contains("0 passed, 1 failed"), "{text}");
    let (text, ok) = summary(&|_: &Case| Outcome::NotPorted, &["Style/Not"]);
    assert!(!ok && text.contains("not ported   Style/Not"), "{text}");
    let (text, ok) = summary(&|_: &Case| Outcome::NotPorted, &[]);
    assert!(
        ok && text.contains("0 passed, 0 failed, 0 unexercised, 1 not ported"),
        "{text}"
    );
}

#[test]
fn a_failure_shows_both_sides() {
    let linter = |case: &Case| {
        let mut offenses = case.expected.clone();
        offenses.iter_mut().for_each(|o| o.start_column += 1);
        Outcome::Found(offenses, case.allowed.clone())
    };
    let failure = &not("", &linter).failures[0];
    assert!(failure.contains("| not test"), "{failure}");
    assert!(failure.contains("rubocop  1:1-1:3"), "{failure}");
    assert!(failure.contains("rustycop 1:2-1:3"), "{failure}");
}

#[test]
fn errors_and_panics_fail_even_where_nothing_is_expected() {
    let quiet = |case: &Case| case.expected.is_empty();
    let error = |case: &Case| match quiet(case) {
        true => Outcome::Error("no parse".into()),
        false => rubocop(case),
    };
    assert!(not("", &error).failures[0].contains("error: no parse"));

    let panic = |case: &Case| match quiet(case) {
        true => panic!("index out of bounds"),
        false => rubocop(case),
    };
    assert!(not("", &panic).failures[0].contains("panicked: index out of bounds"));
}

#[test]
fn a_cop_we_do_not_have_is_reported_as_such() {
    let linter = |_: &Case| Outcome::NotPorted;
    for report in run(&linter, recorded()) {
        assert_eq!(report.status, Status::NotPorted);
    }

    // Its source file is there: it was forgotten in the registry.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cops");
    std::fs::create_dir_all(dir.join("style")).unwrap();
    std::fs::write(dir.join("style/nil_lambda.rs"), "").unwrap();
    let sources = runner::cop_sources(&dir);
    let reports = runner::run(
        &linter,
        &one("Style/NilLambda"),
        &Known::default(),
        &sources,
    );
    assert_eq!(reports[0].status, Status::Failed);
    assert!(reports[0].failures[0].contains("not registered"));
}

#[test]
fn a_cop_cannot_skip_the_cases_it_finds_hard() {
    let linter = |case: &Case| match case.expected.len() {
        0 => rubocop(case),
        _ => Outcome::NotPorted,
    };
    let report = not("", &linter);
    assert_eq!(report.status, Status::Failed);
    assert!(report.failures[0].contains("ported for some cases"));
}

#[test]
fn a_known_difference_excuses_its_own_case_only() {
    let wrong_on = |ids: &'static [&str]| {
        move |case: &Case| match ids.contains(&case.id.as_str()) {
            true => Outcome::Found(vec![], Allowed::default()),
            false => rubocop(case),
        }
    };
    let known = "Style/Not\tstyle/not_spec.rb:4\ta reason\n";

    let report = not(known, &wrong_on(&["style/not_spec.rb:4"]));
    assert_eq!((report.status, report.known), (Status::Passed, 1));

    let both = wrong_on(&["style/not_spec.rb:4", "style/not_spec.rb:19"]);
    let report = not(known, &both);
    assert_eq!(report.status, Status::Failed);
    assert_eq!(report.failures.len(), 1);
    assert!(report.failures[0].starts_with("style/not_spec.rb:19"));
}

#[test]
fn stale_known_differences_fail() {
    for (known, linter, why) in [
        (
            "Style/Not\tstyle/not_spec.rb:4\tr",
            &rubocop as &dyn Linter,
            "we match RuboCop",
        ),
        (
            "Style/Not\tstyle/not_spec.rb:9999\tr",
            &rubocop,
            "there is no such case",
        ),
        ("Style/Not\t*\tr", &rubocop, "fixtures exercise this cop"),
        (
            "Style/Not\tstyle/not_spec.rb:4\tr",
            &|_: &Case| Outcome::NotPorted,
            "not ported",
        ),
    ] {
        let report = not(known, linter);
        assert_eq!(report.status, Status::Failed, "{why}");
        assert!(report.failures[0].contains(why), "{:?}", report.failures);
    }
    let known = Known::parse("Style/Knot\tx\tr").unwrap();
    assert_eq!(runner::unknown_cops(recorded(), &known), ["Style/Knot"]);
}

#[test]
fn a_known_difference_needs_a_reason() {
    for (text, error) in [
        ("Style/Not\tx\t ", "has no reason"),
        ("Style/Not\tx", "tab-separated"),
        ("Style/Not\tx\tr\nStyle/Not\tx\tr", "listed twice"),
    ] {
        assert!(Known::parse(text).unwrap_err().contains(error), "{text:?}");
    }
}

#[test]
fn missing_or_edited_fixtures_are_an_error() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fixtures");
    std::fs::create_dir_all(dir.join("Style")).unwrap();
    let text = std::fs::read_to_string(fixtures().join("Style/Not.json")).unwrap();
    let index = std::fs::read_to_string(fixtures().join("index.tsv")).unwrap();
    let row = index
        .lines()
        .find(|l| l.starts_with("Style/Not\t"))
        .unwrap();
    let load = |index: &str, fixture: &str| {
        std::fs::write(dir.join("index.tsv"), index).unwrap();
        std::fs::write(dir.join("Style/Not.json"), fixture).unwrap();
        fixture::load(&dir)
    };

    assert_eq!(load(row, &text).unwrap().len(), 1);
    assert!(load("", &text).unwrap_err().contains("no fixtures"));
    let edited = text.replacen("Use `!`", "Use `?`", 1);
    assert!(load(row, &edited).unwrap_err().contains("script/record.sh"));
    let other = row.replace("Style/Not", "Style/Missing");
    assert!(
        load(&other, &text)
            .unwrap_err()
            .contains("Style/Missing.json")
    );
}
