//! Runs the tests of `script/corpus.py`, so that the gate covers them.

use std::process::Command;

#[test]
fn the_corpus_comparison_can_fail() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/script/corpus_test.py");
    let run = Command::new("python3").arg(script).output().unwrap();
    let report = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{report}");
    assert!(
        report.contains("Ran ") && !report.contains("Ran 0"),
        "{report}"
    );
}
