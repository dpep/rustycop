use super::*;

fn said(code: u8, offenses: &[Json]) -> Said {
    let report = json!({ "files": [{ "path": "a.rb", "offenses": offenses }] });
    Said::read(code, &report.to_string(), "").unwrap()
}

fn offense(cop: &str, line: u32, message: &str) -> Json {
    let at = json!({ "start_line": line, "start_column": 1 });
    json!({ "cop_name": cop, "message": message, "location": at })
}

#[test]
fn every_difference_counts_once() {
    let (a, b) = (offense("A/A", 1, "one"), offense("A/B", 2, "two"));
    let theirs = said(1, &[a.clone(), a.clone(), b.clone()]);
    assert_eq!(compare(&theirs, &said(1, &[b, a.clone(), a.clone()])), []);

    let changed = offense("A/B", 2, "other");
    let all = compare(&theirs, &said(0, &[a, changed]));
    let [once, other, code] = &all[..] else {
        panic!("{all:?}");
    };
    assert!(matches!(once, Difference::Offense { ours: None, .. }));
    assert_eq!(other.fields(), ["message"]);
    assert_eq!(*code, Difference::Code { theirs: 1, ours: 0 });
}

#[test]
fn our_options_leave_the_command_line_and_others_stay_before_its_paths() {
    let words = |text: &str| -> Vec<String> { text.split(' ').map(str::to_string).collect() };
    let args = without_ours(&words(
        "--verify --only A/B --verify-report r.json -- --verify",
    ));
    assert_eq!(args, words("--only A/B -- --verify"));
    assert_eq!(with(&args, &["-x"]), words("--only A/B -x -- --verify"));
    assert_eq!(quoted(&["it's".into(), "a.rb".into()]), "'it'\\''s' a.rb");
}

#[test]
fn a_cop_that_differs_by_chance_is_left_out_with_the_exit_code_that_comes_of_it() {
    let (chance, real) = (offense("A/A", 1, "one"), offense("A/B", 2, "two"));
    let theirs = said(1, &[chance.clone(), real.clone()]);
    let varying = compare(&theirs, &said(1, std::slice::from_ref(&real)));
    let left = |ours: &Said| {
        let mut all = compare(&theirs, ours);
        let names = leave_out(&varying, &mut all);
        (all.len(), names.into_iter().collect::<Vec<_>>())
    };
    assert_eq!(left(&said(0, &[real])), (0, vec!["A/A".to_string()]));
    assert_eq!(left(&said(0, &[])), (2, vec!["A/A".to_string()]));
    assert_eq!(left(&said(1, &[chance])), (1, Vec::new()));
}
