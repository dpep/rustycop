//! What a crate with its own cops can do through the public API.

mod acme;
mod discourse;

use discourse::{COP, plugin};
use rustycop::testing::{Report, check};

fn report(source: &str) -> Report {
    check(&plugin(), COP, "", source).unwrap()
}

fn service(steps: &str) -> String {
    format!("class Update\n  include Service::Base\n\n{steps}end\n")
}

/// Line, and the lines its fix adds.
fn offenses(source: &str) -> Vec<(u32, Vec<u32>)> {
    let report = report(source);
    let found = report.offenses.iter().map(|offense| {
        let edits = offense.correction.iter().flat_map(|fix| &fix.edits);
        (
            offense.at.start_line,
            edits.map(|edit| edit.at.start_line).collect(),
        )
    });
    found.collect()
}

#[test]
fn a_step_block_needs_empty_lines_around_it() {
    let steps = "  model :a\n  params do\n    attribute :b\n  end\n  step :c\n";
    assert_eq!(offenses(&service(steps)), [(5, vec![5, 7])]);
}

#[test]
fn neighbouring_blocks_share_one_empty_line() {
    let steps = "  params do\n    a\n  end\n  policy do\n    b\n  end\n";
    assert_eq!(offenses(&service(steps)), [(4, vec![6]), (7, vec![])]);
}

#[test]
fn other_code_is_left_alone() {
    let spaced = "  model :a\n\n  params do\n    b\n  end\n\n  step :c\n";
    assert_eq!(offenses(&service(spaced)), []);
    let crowded = "  model :a\n  params do\n    b\n  end\n  step :c\n";
    assert_eq!(offenses(&format!("class A\n{crowded}end\n")), []);
}

fn wrong(cop: &str, config: &str, source: &str) -> String {
    check(&acme::plugin(), cop, config, source)
        .unwrap_err()
        .to_string()
}

#[test]
fn a_test_has_the_projects_options() {
    let lines = |config: &str| {
        let report = check(
            &acme::plugin(),
            "Acme/NoSleep",
            config,
            "sleep 2\nsleep 9\n",
        );
        let offenses = report.unwrap().offenses.into_iter();
        offenses
            .map(|found| found.at.start_line)
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(""), [1, 2]);
    assert_eq!(lines("Acme/NoSleep: {Max: 5}"), [2]);
}

#[test]
fn mistakes_in_a_test_are_errors() {
    assert_eq!(
        wrong("Acme/NoSlep", "", ""),
        "rubocop-acme has no cop Acme/NoSlep; did you mean Acme/NoSleep?"
    );
    let error = wrong("Acme/NoSleep", "Acme/NoSleep: {Maxx: 5}", "");
    assert!(error.contains("does not support Maxx parameter"), "{error}");
    let error = wrong("Acme/NoSleep", "Acme/NoSleep: {Max: many}", "");
    assert_eq!(error, "Acme/NoSleep: Max is not a number");
}

/// It names the line of the cop, and not one in this crate.
#[test]
fn a_panic_is_an_error_with_its_place() {
    for (source, expected) in [
        ("conflict\n", "is replaced with both"),
        ("tokens\n", "say `tokens()` in `interests`"),
        ("captures\n", "captures 1 things, not 2"),
        ("capture\n", "capture 1 is the symbol `capture`, not a Node"),
        (
            "supplied\n",
            "the pattern needs `name`, which was not supplied",
        ),
    ] {
        let error = wrong("Acme/Broken", "", source);
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("acme.rs"), "{error}");
    }
}
