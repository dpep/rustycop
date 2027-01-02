//! Corrections without RuboCop: what `-A` makes of sources that many cops
//! correct, in turns, is what RuboCop's did, as `script/correct/rounds.py` recorded it.

use std::process::Command;

#[test]
fn files_are_corrected_as_rubocop_does() {
    let recorded = include_str!("correct/rounds.jsonl");
    let (cops, cases) = recorded.split_once('\n').unwrap();
    let cops: Vec<String> = serde_json::from_str(cops).unwrap();
    let cases: Vec<[String; 2]> = cases
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(cases.len() > 100);

    let dir = std::env::temp_dir().join(format!("rustycop-rounds-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = "AllCops: {SuggestExtensions: false, NewCops: enable, TargetRubyVersion: 3.4}\n";
    std::fs::write(dir.join(".rubocop.yml"), config).unwrap();
    let path = |i: usize| dir.join(format!("a{i}.rb"));
    for (i, [before, _]) in cases.iter().enumerate() {
        std::fs::write(path(i), before).unwrap();
    }
    let run = Command::new(env!("CARGO_BIN_EXE_rustycop"))
        .args(["-A", "-f", "files", "--only", &cops.join(",")])
        .current_dir(&dir)
        .env_clear()
        .output()
        .unwrap();
    // Without a PATH, a file that is left to RuboCop ends the run.
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(matches!(run.status.code(), Some(0 | 1)), "{said}");
    for (i, [before, after]) in cases.iter().enumerate() {
        let ours = std::fs::read_to_string(path(i)).unwrap();
        assert_eq!(ours, *after, "{before}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
