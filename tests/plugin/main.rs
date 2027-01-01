//! What a crate with its own cops can do through the public API.

mod discourse;

use discourse::{COP, plugin};
use rustycop::testing::{Report, default_config, lint};

fn report(source: &str) -> Report {
    let plugin = plugin();
    let config = default_config(&plugin, COP).unwrap();
    lint(&plugin.cops[0], &config, None, source).unwrap()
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
