//! What a user sees of the RuboCop we start, above all when it fails. RuboCop
//! is played by `fallback/rubocop.sh`. `script/fallback/compare.py` has the
//! comparison with the real one.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// Every cop off but these: one of ours, one that only RuboCop has, and the
/// one that judges directives.
const CONFIG: &str = "\
require: ./cops/house.rb
AllCops: {DisabledByDefault: true, CacheRootDirectory: cache, SuggestExtensions: false}
Style/TrailingCommaInArguments: {Enabled: true}
House/Rule: {Enabled: true}
Lint/RedundantCopDisableDirective: {Enabled: true}
";

const HOUSE_COP: &str = "\
module RuboCop::Cop::House
  class Rule < Base
  end
end
";

struct Project {
    root: PathBuf,
}

impl Project {
    fn new(name: &str) -> Self {
        let root = Path::new("/tmp").join(format!("rustycop-fb-{}-{name}", std::process::id()));
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("cops")).unwrap();
        let project = Self {
            root: std::fs::canonicalize(root).unwrap(),
        };
        let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fallback/rubocop.sh");
        std::fs::copy(fake, project.root.join("bin/rubocop")).unwrap();
        project.write(".rubocop.yml", CONFIG);
        project.write("cops/house.rb", HOUSE_COP);
        project.write("a.rb", "foo(1)\n");
        project.write("b.rb", "HOUSE = 1\n");
        let verbose = project.run("none", &["--show-cops"]);
        let shown = String::from_utf8(verbose.stdout).unwrap();
        let cops = shown.lines().filter_map(|line| line.strip_suffix(':'));
        let cops = cops.filter(|name| name.contains('/') && !name.starts_with([' ', '#']));
        let cops: Vec<&str> = cops.collect();
        assert!(cops.contains(&"House/Rule"), "{shown}");
        project.write("bin/registry", &cops.join("\t"));
        let enabled = [
            "Lint/Syntax",
            "Lint/RedundantCopDisableDirective",
            "Style/TrailingCommaInArguments",
            "House/Rule",
        ];
        project.write("bin/enabled", &enabled.join("\t"));
        project
    }

    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.root.join(path), text).unwrap();
    }

    fn run(&self, fake: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rustycop"))
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", format!("{}/bin:/bin:/usr/bin", self.root.display()))
            .env("TMPDIR", self.root.join("bin"))
            .env("FAKE", fake)
            .env(
                "RUSTYCOP_RUBOCOP_TIMEOUT",
                if fake == "hang" { "1" } else { "60" },
            )
            .output()
            .unwrap()
    }

    /// Exit status, stdout and stderr of a run over the Ruby files.
    fn lint(&self, fake: &str, args: &[&str]) -> (i32, String, String) {
        let args: Vec<&str> = ["-f", "emacs"].iter().chain(args).copied().collect();
        let output = self.run(fake, &[&args[..], &["a.rb", "b.rb"]].concat());
        let text = |bytes: &[u8]| {
            let text = String::from_utf8_lossy(bytes);
            text.replace(self.root.to_str().unwrap(), "@")
        };
        let status = output.status.code().expect("an exit status");
        (status, text(&output.stdout), text(&output.stderr))
    }

    /// What the fake did since the last call.
    fn log(&self) -> String {
        let log = self.root.join("bin/log");
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(log);
        text
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const FOUND: &str = "@/b.rb:1:1: C: House/Rule: No houses.\n";

#[test]
fn a_second_run_starts_no_ruby_and_a_changed_file_goes_alone() {
    let project = Project::new("warm");
    let (status, out, err) = project.lint("", &[]);
    assert_eq!((status, out.as_str()), (1, FOUND), "{err}");
    assert!(err.contains("RuboCop ran 1 cop on 2 files."), "{err}");
    assert!(err.contains("chatter on stdout"), "{err}");
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");

    let warm = project.lint("", &[]);
    assert_eq!(warm, (1, FOUND.into(), String::new()));
    assert_eq!(project.log(), "");

    project.write("a.rb", "foo(2)\n");
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "start\nshare a.rb\n");

    // The project's cop itself, and then a file it might load.
    project.write("cops/house.rb", &format!("{HOUSE_COP}# changed\n"));
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
    project.write("cops/more.rb", "");
    project.lint("", &[]);
    assert_eq!(project.log(), "start\n");

    project.lint("", &["--cache", "false"]);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
}

#[test]
fn every_way_to_fail_is_loud() {
    let project = Project::new("drills");
    // What the fake does, whether results come first, and words for stderr.
    let drills = [
        (
            "crash",
            "",
            &["before it got to inspect files", "boom: LoadError"][..],
        ),
        (
            "absent",
            "",
            &[
                "command not found",
                "gem install rubocop -v 1.93.0",
                "--no-fallback",
            ],
        ),
        (
            "hang",
            "",
            &["no progress for 1 seconds", "RUSTYCOP_RUBOCOP_TIMEOUT"],
        ),
        (
            "silent",
            "",
            &["before it got to inspect files", "no offenses here"],
        ),
        ("garbage", "", &["can't read"]),
        ("midway", "", &["before it was done", "boom: midway"]),
    ];
    for (fake, out, words) in drills {
        let started = Instant::now();
        let (status, printed, err) = project.lint(fake, &[]);
        assert_eq!((status, printed.as_str()), (2, out), "{fake}: {err}");
        for word in words {
            assert!(err.contains(word), "{fake}: no {word:?} in {err}");
        }
        assert!(started.elapsed() < Duration::from_secs(30), "{fake}");
    }
    // The file that was done before the crash is not inspected again.
    project.log();
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "start\nshare b.rb\n");
}

#[test]
fn a_bad_exit_after_all_results_changes_nothing() {
    let project = Project::new("nonzero");
    let (status, out, err) = project.lint("nonzero", &[]);
    assert_eq!((status, out.as_str()), (1, FOUND));
    assert!(err.contains("deprecated: something"), "{err}");
}

#[test]
fn a_failed_cop_fails_the_run_and_is_tried_again() {
    let project = Project::new("cop-error");
    project.write("b.rb", "house = 1\n");
    for _ in 0..2 {
        let (status, _, err) = project.lint("cop_error", &[]);
        assert_eq!(status, 1);
        assert!(err.contains("2 errors occurred:"), "{err}");
        assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
    }
}

#[test]
fn without_rubocop_the_run_fails_unless_told_otherwise() {
    let project = Project::new("missing");
    std::fs::remove_file(project.root.join("bin/rubocop")).unwrap();
    let (status, out, err) = project.lint("", &[]);
    assert_eq!((status, out.as_str()), (2, ""));
    for word in [
        "1 enabled cop",
        "`rubocop` was not found",
        "Gemfile",
        "--no-fallback",
    ] {
        assert!(err.contains(word), "no {word:?} in {err}");
    }

    let (status, out, err) = project.lint("", &["--no-fallback"]);
    assert_eq!((status, out.as_str()), (0, ""));
    assert!(err.contains("House: Rule"), "{err}");
    let json = project.run("", &["--no-fallback", "-f", "json"]);
    let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(
        json["summary"]["cops_not_run"],
        serde_json::json!(["House/Rule"])
    );
}

#[test]
fn another_version_of_rubocop_runs_the_whole_command() {
    let project = Project::new("version");
    let (status, out, err) = project.lint("old", &[]);
    assert_eq!((status, out.as_str()), (7, "args: -f emacs a.rb b.rb\n"));
    assert!(err.contains("RuboCop 1.50.0"), "{err}");

    let lock = "GEM\n  remote: https://rubygems.org/\n  specs:\n    rubocop (1.86.1)\n";
    project.write("Gemfile.lock", lock);
    std::fs::rename(
        project.root.join("bin/rubocop"),
        project.root.join("bin/bundle"),
    )
    .unwrap();
    let (status, out, err) = project.lint("", &[]);
    assert_eq!(
        (status, out.as_str()),
        (7, "args: exec rubocop -f emacs a.rb b.rb\n")
    );
    assert!(err.contains("RuboCop 1.86.1"), "{err}");
    let (_, _, err) = project.lint("", &["--no-fallback"]);
    assert!(err.contains("Results may differ"), "{err}");
}

#[test]
fn config_that_takes_ruby_goes_to_rubocop() {
    for (name, yaml, reason) in [
        (
            "erb",
            "AllCops: {NewCops: <%= :enable %>}\n",
            "contains ERB",
        ),
        (
            "remote",
            "inherit_from: https://example.com/a.yml\n",
            "https://example.com/a.yml",
        ),
        (
            "lost",
            "plugins: nowhere_to_be_found\n",
            "nowhere_to_be_found",
        ),
    ] {
        let project = Project::new(name);
        project.write(".rubocop.yml", yaml);
        let (status, out, err) = project.lint("", &[]);
        assert_eq!((status, out.as_str()), (7, "args: -f emacs a.rb b.rb\n"));
        assert!(err.contains(reason), "{err}");
        let (status, _, err) = project.lint("", &["--no-fallback"]);
        assert!(status == 2 && err.contains(reason), "{err}");
    }
}

#[test]
fn directives_are_judged_on_both_sides_work() {
    let project = Project::new("directives");
    let text = "HOUSE = 1 # rubocop:disable House/Rule\nx = 1 # rubocop:disable House/Rule\n";
    project.write("b.rb", text);
    let redundant = "@/b.rb:2:7: W: [Correctable] Lint/RedundantCopDisableDirective: Unnecessary \
                     disabling of `House/Rule`.\n";
    let (status, out, err) = project.lint("", &[]);
    assert_eq!((status, out.as_str()), (1, redundant), "{err}");
    // Nobody can say so without the cop.
    assert_eq!(project.lint("", &["--no-fallback"]).1, "");
}

#[test]
fn code_that_changes_rubocop_takes_files_or_cops_off_our_hands() {
    let project = Project::new("patched");
    project.write("a.rb", "foo(1,)\n");
    let comma = "@/a.rb:1:6: C: [Correctable] Style/TrailingCommaInArguments: Avoid comma after \
                 the last parameter of a method call.\n";
    assert_eq!(project.lint("", &[]).1, format!("{comma}{FOUND}"));

    // The project's version of a built-in cop, which finds nothing here.
    let change = "changed\tStyle/TrailingCommaInArguments\t/project/patch.rb\n";
    project.write("bin/facts", change);
    project.write("cops/house.rb", &format!("{HOUSE_COP}# 1\n"));
    project.log();
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");

    // A change to all cops, such as how Include is matched.
    project.write(
        "bin/facts",
        "patched\tRuboCop::Cop::Base\t/project/patch.rb\n",
    );
    project.write("cops/house.rb", &format!("{HOUSE_COP}# 2\n"));
    let (_, out, _) = project.lint("", &[]);
    assert_eq!(out, FOUND);
    assert_eq!(project.log(), "start\nwhole a.rb\nwhole b.rb\n");

    // A plugin that adds a kind of file.
    let extra = format!("finder\ntarget\t{}/x.md\n", project.root.display());
    project.write("bin/facts", &extra);
    project.write("cops/house.rb", &format!("{HOUSE_COP}# 3\n"));
    project.write("x.md", "HOUSE\n");
    let (_, out, _) = project.lint("", &[]);
    assert_eq!(out, FOUND.replace("b.rb", "x.md"));
    assert_eq!(project.log(), "start\nwhole x.md\n");
}

/// Ruby must not outlive us, whatever ends us.
#[test]
fn nothing_is_left_behind() {
    let project = Project::new("leftovers");
    project.lint("hang", &[]);
    let root = project.root.to_str().unwrap();
    let ps = Command::new("ps")
        .args(["-axo", "command"])
        .output()
        .unwrap();
    let ps = String::from_utf8_lossy(&ps.stdout).into_owned();
    assert!(!ps.contains(root), "{ps}");
    let dirs = std::fs::read_dir(project.root.join("bin")).unwrap();
    let names = dirs.map(|e| e.unwrap().file_name().into_string().unwrap());
    let left: Vec<String> = names.filter(|name| name.starts_with("rustycop-")).collect();
    assert!(left.is_empty(), "{left:?}");
}

/// Todo files, cops and config from gems, and directives: the report is what
/// RuboCop's was, with and without a cache.
#[test]
fn recorded_projects_get_rubocops_report() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let recorded = std::fs::read_to_string(here.join("tests/fallback/recorded.json")).unwrap();
    let recorded: Value = serde_json::from_str(&recorded).unwrap();
    for project in recorded.as_array().unwrap() {
        let name = project["name"].as_str().unwrap();
        let root = std::env::temp_dir().join(format!("rustycop-rec-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = Dir(std::fs::canonicalize(root).unwrap());
        let (dir, fake) = (root.0.join("project"), root.0.join("fake"));
        let at = dir.to_str().unwrap();
        std::fs::create_dir_all(&fake).unwrap();
        let script = here.join("tests/fallback/replay.sh");
        std::fs::copy(script, fake.join("rubocop")).unwrap();
        write_all(&dir, &project["files"]);

        for run in project["runs"].as_array().unwrap() {
            write_all(&dir, &run["edit"]);
            let hello = [&run["hello"], &project["registry"]].map(|text| text.as_str().unwrap());
            std::fs::write(
                fake.join("hello"),
                hello.concat().replace("\t@", &format!("\t{at}")),
            )
            .unwrap();
            let blocks = run["blocks"].as_object().unwrap();
            for (key, block) in blocks {
                let block = block.as_str().unwrap().replace("\t@/", &format!("\t{at}/"));
                std::fs::write(fake.join(key.replace("@/", "").replace('/', "%")), block).unwrap();
            }
            let args = run["args"].as_array().unwrap();
            for start in ["cold", "warm"] {
                let output = Command::new(env!("CARGO_BIN_EXE_rustycop"))
                    .args(args.iter().map(|arg| arg.as_str().unwrap()))
                    .current_dir(&dir)
                    .env_clear()
                    .env("PATH", "/bin:/usr/bin")
                    .env("RUSTYCOP_RUBOCOP", fake.join("rubocop"))
                    .env("RUBOCOP_CACHE_ROOT", root.0.join("cache"))
                    .env("GEM_HOME", here.join("tests/config/gems"))
                    .output()
                    .unwrap();
                let case = format!("{name} {args:?} {} {start}", run["edit"]);
                let errors = String::from_utf8_lossy(&output.stderr);
                let report: Value = serde_json::from_slice(&output.stdout)
                    .unwrap_or_else(|error| panic!("{case}: {error}\n{errors}"));
                assert_eq!(report["files"], run["report"]["files"], "{case}\n{errors}");
                assert_eq!(report["summary"], run["report"]["summary"], "{case}");
                assert_eq!(
                    output.status.code(),
                    run["status"].as_i64().map(|n| n as i32),
                    "{case}"
                );
                let has_started = std::fs::remove_file(fake.join("log")).is_ok();
                assert!(start == "cold" || !has_started, "{case}");
            }
            write_all(&dir, &project["files"]);
            for (key, _) in blocks {
                let _ = std::fs::remove_file(fake.join(key.replace("@/", "").replace('/', "%")));
            }
        }
    }
}

fn write_all(dir: &Path, files: &Value) {
    for (path, text) in files.as_object().unwrap() {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text.as_str().unwrap()).unwrap();
    }
}

/// Goes away with its contents.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
