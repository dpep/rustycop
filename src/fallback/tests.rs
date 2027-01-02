//! What needs no RuboCop, real or fake: see `tests/fallback.rs` for that.

use super::cache::{Cache, Digest};
use super::interpret::{read_needed, write_needed};
use super::record::{Part, Record};
use super::wire::{self, Block};
use crate::cli::lint::{Linter, Native, Request, Target};
use crate::config::{Config, CopSet, Env, Selection};
use crate::cop::Severity;
use crate::rubycop::Needed;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const RESULTS: &str = "\
file\t/a\\tb.rb\tinspected
offense\tA/B\twarning\ttrue\tfalse\tfalse\t1\t2\t3\t4\t5\t6\tline\\nbreak \\\\n
edit\t1\t2\t3\t4\t5\t6\t
edit\t1\t2\t3\t4\t5\t6\tx
offense\tC/D\tconvention\tfalse\ttrue\ttrue\t1\t1\t1\t1\t0\t0\tm\tbecause
offense\tC/E\tconvention\tfalse\ttrue\ttrue\t1\t1\t1\t1\t0\t0\tm
allows\tA/B\tlimit\tMax\t12
allows\tC/D\tstyle\tEnforcedStyle\ta\t
allows\tC/E\tnone
end
";

fn block(text: &str) -> Block {
    Block::read(&mut text.lines()).unwrap()
}

fn written(block: &Block) -> String {
    let mut out = String::new();
    block.write(&mut out);
    out
}

fn cops(record: Record) -> Vec<String> {
    let offenses = record.into_block().unwrap().offenses;
    offenses.iter().map(|o| o.cop.to_string()).collect()
}

fn allowing(record: Record) -> Vec<String> {
    let allowed = record.into_block().unwrap().allowed;
    allowed.iter().map(|(cop, _)| cop.to_string()).collect()
}

#[test]
fn results_survive_the_format() {
    let read = block(RESULTS);
    assert_eq!(read.path, "/a\tb.rb");
    assert_eq!(read.offenses[0].message, "line\nbreak \\n");
    assert_eq!(read.offenses[0].correction.as_ref().unwrap().edits.len(), 2);
    assert_eq!(read.offenses[1].suppressed, Some(Some("because".into())));
    assert_eq!(read.offenses[2].suppressed, Some(None));
    assert_eq!(written(&read), RESULTS);
}

#[test]
fn results_that_make_no_sense_are_refused() {
    for broken in [
        RESULTS.replace("end\n", ""),
        RESULTS.replace("inspected", "glanced at"),
        RESULTS.replace("warning", "bad"),
        RESULTS.replace("\t5\t6\tline", "\t5\tline"),
        RESULTS.replace("offense\tC/D", "surprise\tC/D"),
        RESULTS.replace("Max\t12", "Max\tmany"),
    ] {
        assert!(Block::read(&mut broken.lines()).is_none(), "{broken}");
    }
}

#[test]
fn a_cop_with_outside_input_goes_stale_alone() {
    let checksums = |b: &str| BTreeMap::from([("A/B".to_string(), b.to_string())]);
    let mut record = Record::default();
    record.update(&Part::Share, block(RESULTS), &checksums("old"));
    let record = Record::read(&record.write().unwrap()).unwrap();
    assert_eq!(cops(record.clone()), ["C/D", "C/E", "A/B"]);
    assert_eq!(allowing(record.clone()), ["C/D", "C/E", "A/B"]);

    let missing = |checksum| {
        let checksums = checksums(checksum);
        record.missing(&Part::Share, checksums.iter())
    };
    assert_eq!(missing("old"), None);
    let stale = Part::Some(vec!["A/B".into()]);
    assert_eq!(missing("new"), Some(stale.clone()));

    let mut record = record;
    record.update(
        &stale,
        block("file\tx\tinspected\nend\n"),
        &checksums("new"),
    );
    assert_eq!(record.missing(&Part::Share, checksums("new").iter()), None);
    assert_eq!(cops(record.clone()), ["C/D", "C/E"]);
    assert_eq!(allowing(record), ["C/D", "C/E"]);
}

#[test]
fn a_failed_cop_is_not_kept() {
    let mut record = Record::default();
    let failed = "file\tx\tinspected\nerror\tAn error occurred\nend\n";
    record.update(&Part::Share, block(failed), &BTreeMap::new());
    assert!(record.write().is_none());
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = format!("/tmp/rustycop-{name}-{}", std::process::id());
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir.into())
    }

    fn cache(&self, yaml: &str) -> Cache {
        let config = Config::from_yaml(yaml).unwrap();
        Cache::new(&config, &Env::default(), None, self.0.to_str())
    }

    fn files(&self) -> Vec<PathBuf> {
        let list = |dir: &Path| {
            let entries = std::fs::read_dir(dir).unwrap();
            entries.map(|e| e.unwrap().path()).collect::<Vec<_>>()
        };
        let dirs = list(&self.0.join("rustycop_cache"));
        dirs.iter().flat_map(|dir| list(dir)).collect()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_damaged_or_foreign_record_is_a_miss_and_gets_replaced() {
    let dir = Dir::new("damage");
    let cache = dir.cache("");
    cache.put("abcd", "one\ntwo\n");
    let [path] = &dir.files()[..] else {
        panic!("one record")
    };
    let whole = std::fs::read_to_string(path).unwrap();
    for broken in [
        String::new(),
        whole[..whole.len() - 2].into(),
        whole.replace("rustycop 2", "rustycop 1"),
    ] {
        std::fs::write(path, broken).unwrap();
        assert_eq!(cache.get("abcd"), None);
    }
    std::fs::write(path, b"\xff\xfe").unwrap();
    assert_eq!(cache.get("abcd"), None);
    cache.put("abcd", "three");
    assert_eq!(cache.get("abcd").as_deref(), Some("three"));
}

#[test]
fn a_run_keeps_the_results_that_it_used_together() {
    let dir = Dir::new("together");
    let run = |used: &[(&str, Option<&str>)]| {
        let mut cache = dir.cache("");
        cache.start_run("run".into());
        for (name, body) in used {
            assert_eq!(cache.get_result(name).as_deref(), *body, "{name}");
        }
        cache
    };
    let cache = run(&[("aaaa", None), ("bbbb", None)]);
    cache.put_result("aaaa", "one\ntwo 3\n");
    cache.put_result("bbbb", "é");
    cache.finish_run();
    run(&[]).put("aaaa", "on its own");
    // Only found together, and then no longer used.
    std::fs::remove_dir_all(dir.0.join("rustycop_cache/bb")).unwrap();
    run(&[("aaaa", Some("one\ntwo 3\n")), ("bbbb", Some("é"))]).finish_run();
    run(&[("bbbb", Some("é"))]).finish_run();
    run(&[("aaaa", Some("on its own")), ("bbbb", Some("é"))]);
}

#[test]
fn readers_and_writers_at_once_see_whole_records() {
    let dir = Dir::new("race");
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let cache = dir.cache("");
            scope.spawn(move || {
                for round in 0..200 {
                    let body = format!("{writer} {round} ").repeat(500);
                    cache.put("abcd", &body);
                    let read = cache.get("abcd").expect("always there once written");
                    let words: Vec<&str> = read.split(' ').collect();
                    assert!(words[..1000].chunks(2).all(|pair| pair == &words[..2]));
                }
            });
        }
    });
    assert_eq!(dir.files().len(), 1, "no temporary file is left");
}

#[test]
fn pruning_drops_the_oldest_and_spares_this_run() {
    let dir = Dir::new("prune");
    let name = |i: usize| Digest::default().add(i.to_string()).text();
    let old = dir.cache("");
    for i in 0..10 {
        old.put(&name(i), "x");
    }
    for (i, path) in dir.files().iter().enumerate() {
        let file = std::fs::File::options().write(true).open(path).unwrap();
        let hour = std::time::Duration::from_secs(3600);
        let time = std::time::SystemTime::now() - hour * (i as u32 + 1);
        file.set_modified(time).unwrap();
    }
    let cache = dir.cache("AllCops: {MaxFilesInCache: 4}");
    for i in 0..3 {
        assert!(cache.get(&name(i)).is_some());
    }
    cache.put(&name(10), "x");
    cache.prune();
    assert_eq!(dir.files().len(), 4);
    for i in [0, 1, 2, 10] {
        assert!(cache.get(&name(i)).is_some(), "{i}");
    }
}

#[test]
fn rubocops_settings_apply_to_the_cache() {
    let dir = Dir::new("settings");
    let config = Config::from_yaml("AllCops: {UseCache: false}").unwrap();
    let cache = |flag| Cache::new(&config, &Env::default(), flag, dir.0.to_str());
    assert!(!cache(None).is_on());
    assert!(cache(Some(true)).is_on());
    std::os::unix::fs::symlink("/tmp", dir.0.join("rustycop_cache")).unwrap();
    assert!(
        !cache(Some(true)).is_on(),
        "someone else may own the target"
    );
}

/// RuboCop's own examples for the cop, with other cops' offenses given.
#[test]
fn redundant_directives_are_judged_as_in_rubocops_specs() {
    let fixture =
        include_str!("../../tests/fixtures/rubocop/Lint/RedundantCopDisableDirective.json");
    let fixture: Json = serde_json::from_str(fixture).unwrap();
    let linter = Native::new([]);
    let mut count = 0;
    let mut sets: BTreeMap<String, Arc<CopSet>> = BTreeMap::new();
    for example in fixture["examples"].as_array().unwrap() {
        let spec = &example["spec"];
        let source: Vec<&str> = list(&example["source"])
            .map(|l| l.as_str().unwrap())
            .collect();
        let ruby = example["ruby"].as_str().unwrap();
        let mut yaml = example
            .get("config")
            .cloned()
            .unwrap_or_else(|| Json::Object(Default::default()));
        yaml["AllCops"]["TargetRubyVersion"] = ruby.parse::<f64>().unwrap().into();
        let cops = sets.entry(yaml.to_string()).or_insert_with_key(|yaml| {
            let config = Config::from_yaml(yaml).unwrap();
            Arc::new(CopSet::new(config, &Selection::default()).unwrap())
        });
        let target = Target {
            text: None,
            path: "/project/example.rb".into(),
            cops: cops.clone(),
        };
        let request = Request {
            stdin: Some(source.join("\n").into_bytes()),
            check_directives: true,
            ..Request::default()
        };
        let mut found = Vec::new();
        let result = linter.lint(&[target], &request, &mut |_, mut report| {
            for prior in list(&example["prior"]) {
                let line = |i: usize| prior[i].as_u64().unwrap();
                let (cop, first, last) = (prior[0].as_str().unwrap(), line(1), line(2));
                let fields = format!(
                    "{cop}\tconvention\tfalse\tfalse\ttrue\t{first}\t1\t{last}\t1\t0\t0\tprior"
                );
                let fields = wire::fields(&fields);
                wire::read_offense("offense", &fields, &mut report.offenses).unwrap();
            }
            report.judge_directives(&|_| true, false);
            let ours = report.offenses.into_iter();
            found.extend(ours.filter(|o| *o.cop == *crate::directive::REDUNDANT_DISABLE));
            ControlFlow::Continue(())
        });
        result.unwrap();
        found.sort_by_key(|offense| (offense.at.start_line, offense.at.start_column));
        let found: Vec<Json> = found
            .iter()
            .map(|o| {
                let edits = o.correction.iter().flat_map(|fix| &fix.edits);
                let edits = edits.map(|e| {
                    serde_json::json!([e.at.begin_pos, e.at.end_pos, e.replacement])
                });
                assert_eq!(o.severity, Severity::Warning);
                serde_json::json!({
                    "at": [o.at.start_line, o.at.start_column, o.at.last_line, o.at.last_column, o.at.length()],
                    "message": o.message,
                    "correctable": o.correctable,
                    "edits": edits.collect::<Vec<_>>(),
                })
            })
            .collect();
        let expected: Vec<Json> = list(&example["offenses"])
            .map(|o| {
                serde_json::json!({
                    "at": o["at"],
                    "message": o["message"],
                    "correctable": o["correctable"],
                    "edits": o.get("edits").cloned().unwrap_or_else(|| Json::Array(Vec::new())),
                })
            })
            .collect();
        assert_eq!(found, expected, "{spec}\n{}", source.join("\n"));
        count += 1;
    }
    assert!(count > 60, "only {count} examples");
}

fn list(json: &Json) -> impl Iterator<Item = &Json> {
    json.as_array().into_iter().flatten()
}

/// The messages are RuboCop's for these directives.
#[test]
fn directives_may_name_cops_that_rubocop_lacks() {
    let said = |cop: &str, at: &str, message: &str| {
        format!("offense\t{cop}\twarning\tfalse\tfalse\ttrue\t1\t1\t1\t1\t{at}\t{message}\n")
    };
    let redundant = |cops: &str| {
        let message = format!("Unnecessary disabling of {cops}.");
        said("Lint/RedundantCopDisableDirective", "0\t1", &message)
    };
    let unknown = |cop: &str| {
        let message = format!("Unknown cop name {cop}.");
        said("Lint/CopDirectiveSyntax", "0\t1", &message)
    };
    let missing = |at: &str| {
        let message = "Department name is missing.";
        said("Migration/DepartmentName", at, message)
    };
    let judged = |offenses: &[String], found: &str| {
        let source = "source\t# \u{e9} rubocop:disable Acme, Send\n";
        let text = format!("file\ta.rb\tinspected\n{}{source}end\n", offenses.concat());
        let mut block = block(&text);
        let cops = ["Acme/NoBad".into(), "Acme/Off".into(), "Style/Ours".into()];
        let found = Block::read(&mut format!("file\ta.rb\tinspected\n{found}end\n").lines());
        super::accept_directives(&mut block, &cops, &found.unwrap().offenses);
        written(&block)
    };
    let after = |offenses: &[String]| judged(offenses, "");
    let ours = [
        unknown("`Acme/NoBad`"),
        unknown("`Acme/Off` (did you mean `Style/Not`?)"),
        unknown("`Acme`"),
        redundant("`Acme/NoBad` (unknown cop)"),
        redundant("`Acme/Off` (did you mean `Style/Not`?), `Acme` (unknown cop)"),
        missing("20\t24"),
    ];
    assert_eq!(after(&ours), after(&[]));
    let others = [
        unknown("`Acme/Bad` (did you mean `Acme/NoBad`?)"),
        redundant("`Style/Not`, `Acme/Bad` (unknown cop)"),
        redundant("all cops"),
        redundant("`Style` department"),
        missing("26\t30"),
    ];
    let text = after(&others);
    assert!(others.iter().all(|other| text.contains(&**other)), "{text}");
    let mixed = redundant("`Acme/NoBad` (unknown cop), `Style/Not`");
    assert_eq!(after(&[mixed]), after(&[redundant("`Style/Not`")]));
    let covered = "offense\tStyle/Ours\twarning\tfalse\ttrue\ttrue\t1\t1\t1\t1\t0\t1\tm\n";
    let wide = [redundant("all cops"), redundant("`Style` department")];
    assert_eq!(judged(&wide, covered), after(&[]));
}

/// Nobody would notice if this failed: all of the code would be read each time.
#[test]
fn what_cops_needed_of_the_code_can_be_kept() {
    let needed = Needed {
        cops: ["A/B".to_string(), "A/C".to_string()].into(),
        files: vec!["/a\tb.rb".into(), "/c.rb".into()],
        defined: Vec::new(),
        set_by_config: vec!["max".into()],
    };
    assert_eq!(read_needed(&write_needed(&needed)), Some(needed));
    assert_eq!(read_needed("A/B\n"), None);
}
