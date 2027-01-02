//! What a user sees of the RuboCop we start, above all when it fails. RuboCop
//! is played by `fallback/rubocop.sh`. `script/fallback/compare.py` has the
//! comparison with the real one.

use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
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
            .env("GEM_HOME", self.root.join("gems"))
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

    /// What RuboCop was told that it said before, at its last start.
    fn known(&self) -> String {
        std::fs::read_to_string(self.root.join("bin/known")).unwrap()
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
    assert_eq!(project.known(), "");

    let warm = project.lint("", &[]);
    assert_eq!(warm, (1, FOUND.into(), String::new()));
    assert_eq!(project.log(), "");

    project.write("a.rb", "foo(2)\n");
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "start\nshare a.rb\n");
    assert!(project.known().starts_with("version\t1.93.0\nconfig\t"));

    // The project's cop itself, and then a file it might load.
    project.write("cops/house.rb", &format!("{HOUSE_COP}# changed\n"));
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
    assert_eq!(project.known(), "", "it may no longer hold");
    project.write("cops/more.rb", "");
    project.lint("", &[]);
    assert_eq!(project.log(), "start\n");

    project.lint("", &["--cache", "false"]);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
}

#[test]
fn a_cache_is_verified_only_if_it_had_something() {
    let project = Project::new("verify");
    let report = project.run(
        "",
        &[
            "-f",
            "json",
            "--display-suppressed",
            "--cache",
            "false",
            "a.rb",
            "b.rb",
        ],
    );
    std::fs::write(project.root.join("bin/report"), report.stdout).unwrap();
    for cached in [
        "which had nothing for this run",
        "which had results for 2 files",
    ] {
        let output = project.run("", &["--verify", "a.rb", "b.rb"]);
        let out = String::from_utf8(output.stdout).unwrap();
        assert!(out.starts_with("The same as RuboCop.\n"), "{out}");
        assert!(out.contains(cached), "{out}");
    }
}

#[test]
fn verify_tells_if_no_cop_ran_in_rust() {
    let project = on_rubocop(Project::new("verify-older"), "1.92.0");
    let facts = std::fs::read_to_string(project.root.join("bin/facts")).unwrap();
    let facts = facts.replace(".rb\t0", ".rb\t0\tStyle/StringLiterals");
    project.write("bin/facts", &facts);
    let report = project.run("", &["-f", "json", "--cache", "false", "a.rb", "b.rb"]);
    std::fs::write(project.root.join("bin/report"), report.stdout).unwrap();
    let output = project.run("", &["--verify", "a.rb", "b.rb"]);
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.starts_with("The same as RuboCop.\n"), "{out}");
    let why = "a bug in RustyCop:\nthe two disagree on their config: Style/StringLiterals\n";
    assert!(out.contains(why), "{out}");
}

/// As RuboCop decides it. A cop may remember earlier files, so that matters.
#[test]
fn files_go_one_by_one_where_rubocop_would_take_them_so() {
    let project = Project::new("serial");
    project.write(
        "bin/facts",
        "parallel_with\tformatters\tformat\textra_details\n",
    );
    let goes_serially = |args: &[&str]| {
        project.write("b.rb", &format!("HOUSE = '{args:?}'\n"));
        project.write("a.rb", &format!("foo('{args:?}')\n"));
        project.lint("", args);
        let log = project.log();
        assert!(log.contains("share b.rb\n"), "{args:?}: {log}");
        log.contains("start\nserial\nshare a.rb\n")
    };
    for args in [
        &[][..],
        &["--extra-details"],
        &["--profile", "--cache-root", "c1", "--parallel"],
    ] {
        assert!(!goes_serially(args), "{args:?}");
    }
    for args in [
        &["--cache", "false"][..],
        &["--cache-root", "c2"],
        &["--cache", "false", "--no-parallel"],
        &["--parallel", "--cache", "false"],
        &["--parallel", "--fail-fast", "--fail-level", "fatal"],
    ] {
        assert!(goes_serially(args), "{args:?}");
    }
    project.write(
        ".rubocop.yml",
        &CONFIG.replace("AllCops: {", "AllCops: {UseCache: false, "),
    );
    assert!(goes_serially(&[]));
    project.write("a.rb", "foo(1)\n");
    let (_, _, err) = project.lint("", &["--profile"]);
    assert!(err.contains(" files\n  in one process\n"), "{err}");
}

#[test]
fn results_for_a_file_that_changed_meanwhile_are_not_kept() {
    let project = Project::new("late");
    project.lint("late", &[]);
    project.write("a.rb", "foo(1)\n");
    project.write("b.rb", "HOUSE = 1\n");
    project.log();
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
}

#[test]
fn in_a_large_project_a_changed_file_goes_alone_too() {
    let project = Project::new("large");
    let config = CONFIG.replace(
        "{DisabledByDefault",
        "{Exclude: [cops/*], DisabledByDefault",
    );
    project.write(".rubocop.yml", &config);
    for i in 0..120 {
        project.write(&format!("c{i}.rb"), &format!("foo({i})\n"));
    }
    assert_eq!(project.lint_all(""), FOUND);
    project.log();
    assert_eq!(project.lint_all(""), FOUND);
    assert_eq!(project.log(), "");

    project.write("c7.rb", "HOUSE = 7\n");
    let both = format!("{FOUND}{}", FOUND.replace("b.rb", "c7.rb"));
    assert_eq!(project.lint_all(""), both);
    assert_eq!(project.log(), "start\nshare c7.rb\n");
    assert_eq!(project.lint_all(""), both);
    project.write("c7.rb", "foo(7)\n");
    assert_eq!(project.lint_all(""), FOUND);
    assert_eq!(project.log(), "", "both versions are known");
}

#[test]
fn ruby_inspects_nothing_when_only_our_cops_were_asked_for() {
    let project = Project::new("only");
    project.write(
        "a.rb",
        "# rubocop:enable Style/TrailingCommaInArguments\nfoo(1)\n",
    );
    project.write("bin/enabled", "Lint/Syntax\tStyle/TrailingCommaInArguments");
    let (status, out, err) = project.lint("", &["--only", "Style/TrailingCommaInArguments"]);
    assert_eq!((status, out.as_str()), (0, ""), "{err}");
    assert!(err.contains("RuboCop loaded the project's"), "{err}");
    assert_eq!(project.log(), "start\n");
    // A directive can turn on the rest of a department.
    project.lint("", &["--only", "Style"]);
    assert_eq!(project.log(), "start\nshare a.rb\n");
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

/// Gives the project that RuboCop in its bundle, whose gem has the defaults in
/// `src/config/data`.
fn on_rubocop(project: Project, version: &str) -> Project {
    let lock = format!(
        "GEM\n  remote: https://rubygems.org/\n  specs:\n    rubocop ({version})\n\n\
         DEPENDENCIES\n  rubocop\n"
    );
    project.write("Gemfile", "");
    project.write("Gemfile.lock", &lock);
    project.write("bin/version", version);
    let gem = format!("gems/gems/rubocop-{version}/config");
    std::fs::create_dir_all(project.root.join(&gem)).unwrap();
    for file in ["default.yml", "obsoletion.yml"] {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/config/data");
        let text = std::fs::read_to_string(data.join(file)).unwrap();
        project.write(&format!("{gem}/{file}"), &text);
    }
    let [command, bundle] = ["rubocop", "bundle"].map(|name| project.root.join("bin").join(name));
    std::fs::rename(command, bundle).unwrap();
    // As the shim of another version says it.
    let root = project.root.display();
    let facts = std::fs::read_to_string(project.root.join("bin/facts")).unwrap_or_default();
    let facts = format!(
        "{facts}finder\ntarget\t{root}/a.rb\t0\ntarget\t{root}/b.rb\t0\nnotice\tchatter on stdout\\n\n"
    );
    project.write("bin/facts", &facts);
    project
}

#[test]
fn a_rubocop_with_evidence_gets_a_share_and_its_results_are_kept() {
    let project = on_rubocop(Project::new("claimed"), "1.92.0");
    let json = |args: &[&str]| {
        let output = project.run("", &[args, &["-f", "json", "a.rb", "b.rb"]].concat());
        let err = String::from_utf8(output.stderr).unwrap();
        let out: Value = serde_json::from_slice(&output.stdout).expect(&err);
        (out, err)
    };
    let (cold, err) = json(&[]);
    assert_eq!(cold["metadata"]["rubocop_version"], "1.92.0");
    assert_eq!(cold["files"][1]["offenses"][0]["cop_name"], "House/Rule");
    assert!(err.starts_with("chatter on stdout\n"), "{err}");
    assert_eq!(err.matches("chatter").count(), 1, "{err}");
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
    let (warm, err) = json(&[]);
    assert_eq!((warm, err.as_str()), (cold, "chatter on stdout\n"));
    assert_eq!(project.log(), "");
}

/// It lists them since 1.92.0.
#[test]
fn the_json_has_corrections_and_errors_if_the_project_s_rubocop_lists_them() {
    for (version, lists_them) in [("1.91.0", false), ("1.92.0", true)] {
        let project = on_rubocop(Project::new(&format!("json-{version}")), version);
        let strings = "Style/StringLiterals: {Enabled: true}\n";
        project.write(".rubocop.yml", &format!("{CONFIG}{strings}"));
        project.write(
            "bin/enabled",
            "Lint/Syntax\tHouse/Rule\tStyle/StringLiterals",
        );
        project.write("a.rb", "x = \"a\"\n");
        let run = project.run("cop_error", &["-f", "json", "a.rb", "b.rb"]);
        let out: Value = serde_json::from_slice(&run.stdout).unwrap();
        let file = &out["files"][0];
        let offense = &file["offenses"][0];
        assert_eq!(offense["cop_name"], "Style/StringLiterals", "{out}");
        assert_eq!(offense["correctable"], true);
        assert_eq!(offense.get("correction").is_some(), lists_them);
        assert_eq!(file.get("errors").is_some(), lists_them);
        assert_eq!(out["summary"].get("error_count").is_some(), lists_them);
        let err = String::from_utf8(run.stderr).unwrap();
        assert!(err.contains("An error occurred while House/Rule"), "{err}");
        assert!(project.log().contains("share a.rb\n"));
    }
}

#[test]
fn another_rubocop_runs_what_may_not_be_the_same() {
    let project = on_rubocop(Project::new("unclaimed"), "1.92.0");
    project.write("a.rb", "foo(1, 2,)\n");
    // It changed since, so a trailing comma is for RuboCop to find.
    assert_eq!(project.lint("", &[]).1, FOUND);
    let job = std::fs::read_to_string(project.root.join("bin/job")).unwrap();
    let native = job
        .lines()
        .find(|line| line.starts_with("native\t"))
        .unwrap();
    assert!(
        !native.contains("Style/TrailingCommaInArguments"),
        "{native}"
    );
    assert!(native.contains("Lint/Syntax"), "{native}");
    assert!(
        job.lines().any(|line| line.starts_with("reading\t")),
        "{job}"
    );

    project.log();
    project.write("a.rb", "foo(1) # rubocop:disable Style/StringLiterals\n");
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nwhole a.rb\n");

    let facts = std::fs::read_to_string(project.root.join("bin/facts")).unwrap();
    project.write(
        "bin/facts",
        &facts.replace("b.rb\t0", "b.rb\t0\tStyle/StringLiterals"),
    );
    let (_, _, err) = project.lint("", &["--cache", "false"]);
    assert_eq!(project.log(), "start\nwhole a.rb\nwhole b.rb\n");
    let why = "a bug in RustyCop: the two disagree on their config: Style/StringLiterals\n";
    assert!(err.contains(why), "{err}");

    // Our config agrees: the cop is for a.rb and not for b.rb.
    project.write("a.rb", "foo(1)\n");
    let config = std::fs::read_to_string(project.root.join(".rubocop.yml")).unwrap();
    let excluded = "Style/StringLiterals: {Enabled: true, Exclude: [b.rb]}\n";
    project.write(".rubocop.yml", &format!("{config}{excluded}"));
    project.write("bin/enabled", "Lint/Syntax\tStyle/StringLiterals");
    project.lint("", &["--cache", "false"]);
    assert_eq!(project.log(), "start\nshare a.rb\nshare b.rb\n");
}

/// RuboCop 1.89 reports the element, which our directives would hide.
#[test]
fn a_comment_on_the_last_line_of_an_offense_is_for_rubocop_to_judge() {
    let project = on_rubocop(Project::new("last_line"), "1.89.0");
    project.write(
        "a.rb",
        "a = [1,\n  [2,\n   3]] # rubocop:disable Layout/ArrayAlignment\n",
    );
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nwhole a.rb\nshare b.rb\n");
}

#[test]
fn another_rubocop_gets_the_whole_command_when_in_doubt() {
    let project = on_rubocop(Project::new("doubt"), "1.92.0");
    let is_handed_over = |args: &[&str]| {
        let (status, out, err) = project.lint("", args);
        let args = [&["-f", "emacs"], args, &["a.rb", "b.rb"]]
            .concat()
            .join(" ");
        assert_eq!(
            (status, out),
            (7, format!("args: exec rubocop {args}\n")),
            "{err}"
        );
        assert!(!err.contains("chatter"), "{err}");
        err
    };
    let err = is_handed_over(&["--display-suppressed"]);
    assert!(err.contains("`--display-suppressed`"), "{err}");

    let config = std::fs::read_to_string(project.root.join(".rubocop.yml")).unwrap();
    project.write(
        ".rubocop.yml",
        &format!("{config}Style/NoSuchCop: {{Max: 1}}\nrequire: [1]\n"),
    );
    is_handed_over(&[]);
    project.write(".rubocop.yml", &config);

    let facts = std::fs::read_to_string(project.root.join("bin/facts")).unwrap();
    project.write("bin/facts", &format!("{facts}misread\tLayout/LineLength\n"));
    is_handed_over(&["--cache", "false"]);
    project.write("bin/facts", &facts);

    project.write(
        "Gemfile.lock",
        "GEM\n  remote: https://rubygems.org/\n  specs:\n    rubocop (1.60.0)\n",
    );
    is_handed_over(&[]);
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
    // Nobody can say so without the cop.
    assert_eq!(project.lint("", &["--no-fallback"]).1, "");
    let (status, out, err) = project.lint("", &[]);
    assert_eq!((status, out.as_str()), (1, redundant), "{err}");
    // And then it is known.
    assert_eq!(project.lint("", &["--no-fallback"]).1, redundant);
}

#[test]
fn a_todo_file_is_written_whole_or_not_at_all() {
    let project = Project::new("todo");
    let read = |path: &str| std::fs::read_to_string(project.root.join(path)).ok();
    let generate = |fake: &str, more: &[&str]| {
        let output = project.run(fake, &[&["--auto-gen-config"], more].concat());
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        let status = output.status.code().unwrap();
        (status, text(output.stdout), text(output.stderr))
    };

    // Nothing is left of what was printed, for RuboCop prints it again.
    for (fake, args, reason) in [
        ("unsure", &[][..], "what would allow House/Rule in a.rb"),
        ("", &["--exclude-limit", "010"], "octal"),
    ] {
        let (status, out, err) = generate(fake, args);
        let whole = format!(
            "args: {}\n",
            [&["--auto-gen-config"], args].concat().join(" ")
        );
        assert_eq!((status, out), (7, whole), "{err}");
        assert!(err.contains(reason), "{err}");
        assert_eq!(read(".rubocop.yml").as_deref(), Some(CONFIG));
    }

    // Without all cops it would lack some of their offenses.
    let (status, _, err) = generate("", &["--no-fallback"]);
    assert_eq!(status, 2, "{err}");
    assert!(err.contains("1 enabled cop needs RuboCop"), "{err}");
    assert_eq!(read(".rubocop_todo.yml"), None);

    std::fs::remove_dir_all(project.root.join("cache")).unwrap();
    let (status, _, err) = generate("midway", &[]);
    assert_eq!(status, 2, "{err}");
    assert_eq!(read(".rubocop.yml").as_deref(), Some(CONFIG));

    let (status, _, err) = generate("edit", &[]);
    assert_eq!(status, 2, "{err}");
    assert!(err.contains(".rubocop.yml changed while"), "{err}");
    assert!(read(".rubocop.yml").unwrap().ends_with("# Edited.\n"));
    assert_eq!(read(".rubocop_todo.yml"), None);

    // Results with and without the todo file share a cache.
    project.write(".rubocop.yml", CONFIG);
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(generate("", &[]).0, 0);
    let todo = read(".rubocop_todo.yml").unwrap();
    assert!(
        todo.ends_with("House/Rule:\n  Exclude:\n    - 'b.rb'\n"),
        "{todo}"
    );
    let inherits = format!("inherit_from: .rubocop_todo.yml\n\n{CONFIG}");
    assert_eq!(read(".rubocop.yml"), Some(inherits));
    let (status, out, err) = project.lint("", &[]);
    assert_eq!((status, out.as_str()), (0, ""), "{err}");
    project.log();
    let (status, _, err) = generate("", &[]);
    assert_eq!((status, project.log().as_str()), (0, ""), "{err}");
    let again = read(".rubocop_todo.yml").unwrap();
    assert!(
        again.ends_with("House/Rule:\n  Exclude:\n    - 'b.rb'\n"),
        "{again}"
    );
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

/// What the fake RuboCop finds, as a cop, and a cop that finds nothing.
const INTERPRETED: &str = "\
module RuboCop
  module Cop
    module House
      class Rule < Base
        def on_casgn(node)
          add_offense(node.loc.name, message: 'No houses.') if node.name == :HOUSE
        end
      end
      class Quiet < Base
        def on_casgn(node)
          add_offense(node) if node.name == :TENT
        end
      end
    end
  end
end
";

/// A project with a cop that can be read, and what Ruby says of its class.
fn readable(name: &str, more: &str) -> Project {
    let project = Project::new(name);
    let root = project.root.display();
    std::fs::create_dir_all(project.root.join("gem/lib/rubocop")).unwrap();
    let config = CONFIG.replace(
        "{DisabledByDefault",
        "{Exclude: [cops/*], DisabledByDefault",
    );
    let config = format!("{config}House/Quiet: {{Enabled: true}}\n");
    project.write(".rubocop.yml", &config);
    project.write("cops/house.rb", INTERPRETED);
    for list in ["bin/enabled", "bin/registry"] {
        let names = std::fs::read_to_string(project.root.join(list)).unwrap();
        project.write(list, &format!("{names}\tHouse/Quiet"));
    }
    let facts = format!(
        "source\t{root}/gem\n\
         class\tHouse/Quiet\tRuboCop::Cop::House::Quiet\n\
         module\tRuboCop::Cop::House::Quiet\tRuboCop::Cop::House::Quiet\n\
         method\ton_casgn\t{root}/cops/house.rb\t10\n\
         class\tHouse/Rule\tRuboCop::Cop::House::Rule\n\
         module\tRuboCop::Cop::House\tRuboCop::Cop::House\n\
         extended\tRuboCop::Cop::House\n\
         module\tRuboCop::Cop::House::Rule\tRuboCop::Cop::House::Rule\n\
         extended\tRuboCop::Cop::House::Rule\n\
         method\ton_casgn\t{root}/cops/house.rb\t5\n{more}"
    );
    project.write("bin/facts", &facts);
    project
}

impl Project {
    /// As `lint`, on all of the project.
    fn lint_all(&self, fake: &str) -> String {
        let output = self.run(fake, &["-f", "emacs"]);
        let text = String::from_utf8(output.stdout).unwrap();
        text.replace(self.root.to_str().unwrap(), "@")
    }

    /// What Claude Code gets from its hook.
    fn claude(&self, event: &Value) -> String {
        let mut hook = Command::new(env!("CARGO_BIN_EXE_rustycop"))
            .arg("--claude-hook")
            .current_dir("/")
            .env_clear()
            .env("PATH", format!("{}/bin:/bin:/usr/bin", self.root.display()))
            .env("TMPDIR", self.root.join("bin"))
            .env("HOME", self.root.join("home"))
            .env("GEM_HOME", self.root.join("gems"))
            .env("CLAUDE_PROJECT_DIR", &self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(event.to_string().as_bytes()).unwrap();
        drop(stdin);
        let output = hook.wait_with_output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    fn run_by(&self) -> String {
        let output = self.run("", &["--explain", "House/Rule"]);
        let text = String::from_utf8(output.stdout).unwrap();
        let line = text.lines().find(|line| line.contains("Run by:"));
        let line =
            line.unwrap_or_else(|| panic!("{text}{}", String::from_utf8_lossy(&output.stderr)));
        line.replace(self.root.to_str().unwrap(), "@")
    }
}

#[test]
fn a_cop_that_agreed_with_rubocop_runs_here_and_rubocop_confirms_what_it_finds() {
    let project = readable("interpreted", "");
    // Some of the files are not enough.
    project.lint("", &[]);
    project.write("a.rb", "foo(2)\n");
    project.lint("", &[]);
    assert_eq!(
        project.log(),
        "start\nshare a.rb\nshare b.rb\nstart\nshare a.rb\n"
    );

    assert_eq!(project.lint_all(""), FOUND);
    let line = project.run_by();
    assert!(line.contains("RustyCop, interpreted"), "{line}");
    assert!(line.contains("agreed on 2 files, with 1 offense"), "{line}");
    project.log();

    project.write("a.rb", "foo(3)\n");
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "", "nothing was found in a.rb");
    project.write("a.rb", "HOUSE = 2\n");
    let both = format!("{}{FOUND}", FOUND.replace("b.rb", "a.rb"));
    let (_, out, err) = project.lint("", &["--profile"]);
    assert_eq!(out, both);
    assert_eq!(project.log(), "start\nsome a.rb House/Rule\n");
    let why = "House/Rule needed it for 1 file: to confirm what RustyCop found";
    assert!(err.contains(why), "{err}");
    // A directive may switch on more cops than we know of.
    project.write("a.rb", "foo(1) # rubocop:enable House\n");
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nshare a.rb\n");
}

#[test]
fn without_ruby_the_report_has_what_is_known() {
    let project = readable("known", "");
    let lint = || project.lint("", &["--no-fallback"]);
    let (_, out, err) = lint();
    assert_eq!(out, "");
    assert!(err.contains("2 cops were not run, because only"), "{err}");

    project.lint("", &[]);
    project.log();
    assert_eq!(lint(), (1, FOUND.into(), String::new()));
    project.write("b.rb", "HOUSE = 2\n");
    let (status, out, err) = lint();
    assert_eq!((status, out.as_str()), (0, ""));
    let not_run = "2 cops were not run on 1 file, as that takes RuboCop:\n  House: Quiet, Rule\n";
    assert!(err.contains(not_run), "{err}");

    project.lint_all("");
    project.log();
    project.write("b.rb", "HOUSE = 3\n");
    let (status, out, err) = lint();
    assert_eq!((status, out.as_str()), (1, FOUND));
    assert!(err.contains("Not confirmed by RuboCop") && err.contains("by House/Rule."));
    assert!(!err.contains("not run"), "{err}");
    let json = project.run("", &["--no-fallback", "-f", "json"]);
    let json: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(json["summary"]["cops_not_run"], Value::Null);

    // Whatever else a directive switches on.
    project.write(
        "b.rb",
        "HOUSE = 4 # rubocop:enable Style/Copyright, House/Quiet\n",
    );
    let (_, out, err) = lint();
    assert_eq!(out, FOUND);
    assert!(
        err.contains("not run on 1 file") && err.contains("  Style: Copyright\n"),
        "{err}"
    );

    // The cop may now be another.
    project.write("cops/house.rb", &format!("{INTERPRETED}# changed\n"));
    assert_eq!(lint().1, "");
    assert_eq!(project.log(), "", "no run starts RuboCop");
}

/// A full run from a terminal, with config for a part of the project, and then an
/// edit in an editor with another environment.
#[test]
fn an_edit_is_linted_with_what_a_full_run_has_shown() {
    // For the config in lib.
    let second = "config\tLint/Syntax\tLint/RedundantCopDisableDirective\t\
                  Style/TrailingCommaInArguments\tHouse/Rule\tHouse/Quiet\n";
    let project = readable("edit", second);
    std::fs::create_dir(project.root.join("lib")).unwrap();
    project.write("lib/.rubocop.yml", "inherit_from: ../.rubocop.yml\n");
    project.write("lib/c.rb", "HOUSE = 1\n");
    assert_eq!(project.lint_all("").matches("No houses.").count(), 2);
    project.log();
    for (file, config) in [("b.rb", "the root's"), ("lib/c.rb", "its own")] {
        project.write(file, "HOUSE = 1\nHOUSE = 2\n");
        let output = project.claude(&edit_of(&project, file));
        assert!(
            output.contains("line 2: House/Rule: No houses."),
            "{config}: {output}"
        );
        assert!(!output.contains("line 1:"), "{output}");
    }
    assert_eq!(project.log(), "");
}

fn edit_of(project: &Project, file: &str) -> Value {
    serde_json::json!({
        "hook_event_name": "PostToolUse",
        "session_id": "one",
        "tool_input": {"file_path": project.root.join(file)},
        "tool_response": {"originalFile": "HOUSE = 1\n"},
    })
}

#[test]
fn claude_hears_from_rubocop_when_it_is_done() {
    let project = readable("stop", "");
    project.write("b.rb", "HOUSE = 1\nHOUSE = 2\n");
    project.log();
    // Without a full run, the hook after an edit has only our cops, and says so once.
    let output = project.claude(&edit_of(&project, "b.rb"));
    assert!(output.contains("`rustycop` without arguments"), "{output}");
    assert_eq!(project.claude(&edit_of(&project, "b.rb")), "");
    assert_eq!(project.log(), "");

    let stop = serde_json::json!({"hook_event_name": "Stop", "session_id": "one"});
    let output = project.claude(&stop);
    assert_eq!(project.log(), "start\nshare b.rb\n");
    assert!(output.contains("b.rb:2: House/Rule"), "{output}");
    // Nobody ran this one on the first text, which has the same line.
    assert!(!output.contains("b.rb:1:"), "{output}");
    assert_eq!(project.claude(&stop), "");
    assert_eq!(project.log(), "");
}

/// What the two agree on is how the reference calls a cop.
#[test]
fn nothing_is_interpreted_for_another_rubocop() {
    for (name, callbacks) in [
        ("foreign", ""),
        ("foreign-idle", "callbacks\tHouse/Rule\ton_casgn\ttent\n"),
    ] {
        let project = on_rubocop(readable(name, callbacks), "1.92.0");
        assert_eq!(project.lint_all(""), FOUND);
        project.log();
        project.write("a.rb", "foo(3)\n");
        assert_eq!(project.lint("", &[]).1, FOUND);
        assert_eq!(project.log(), "start\nshare a.rb\n");
    }
}

#[test]
fn a_cop_that_disagrees_with_rubocop_is_left_to_it_from_then_on() {
    let project = readable("disagrees", "");
    assert_eq!(project.lint_all(""), FOUND);
    project.write("a.rb", "foo(2)\n");
    project.lint("", &[]);
    project.log();

    // The fake has every offense on a file's first characters.
    project.write("b.rb", "x = 1\nHOUSE = 1\n");
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nsome b.rb House/Rule\n");
    let line = project.run_by();
    assert!(
        line.contains("another result") && line.contains("@/b.rb:2"),
        "{line}"
    );
    // Nor does what it said before still count.
    project.lint("", &[]);
    assert_eq!(project.log(), "start\nsome a.rb House/Rule\n");
}

#[test]
fn a_cop_is_not_read_where_ruby_has_other_code() {
    for (name, more, reason, left) in [
        (
            "added",
            "method\ton_send\t/project/patch.rb\t7\n",
            "/project/patch.rb:7: `on_send` is added to `RuboCop::Cop::House::Rule`",
            "some a.rb House/Rule\n",
        ),
        (
            "core",
            "added\tArray#first\t/project/core.rb\n",
            "/project/core.rb:1: `Array#first` is changed",
            "share a.rb\n",
        ),
    ] {
        let project = readable(name, more);
        assert_eq!(project.lint_all(""), FOUND);
        let line = project.run_by();
        assert!(line.ends_with(reason), "{line}");
        project.log();
        project.write("a.rb", "foo(3)\n");
        project.lint("", &[]);
        assert_eq!(project.log(), format!("start\n{left}"));
    }
}

#[test]
fn rubocop_is_not_asked_about_cops_that_it_would_not_call() {
    // One that can't be read, whatever it does.
    let project = readable(
        "idle",
        "method\ton_send\t/project/patch.rb\t7\n\
         callbacks\tHouse/Rule\ton_casgn on_send\ttent\n",
    );
    assert_eq!(project.lint_all(""), FOUND);
    for (code, log) in [
        ("foo(3)\n", ""),
        ("foo&.bar { 1 }\n", ""),
        ("TENT = 3\n", "start\nshare a.rb\n"),
        ("foo&.tent\n", "start\nsome a.rb House/Rule\n"),
    ] {
        project.log();
        project.write("a.rb", code);
        project.lint("", &[]);
        assert_eq!(project.log(), log, "{code}");
    }
}

/// Ruby's version and the project's gems have a say in them.
#[test]
fn a_cop_gets_the_constants_that_only_ruby_knows() {
    let table = "constant\tRack::Utils::SYMBOL_TO_STATUS_CODE\thash\t:ok\t200\n";
    let names = "constant\tRuboCop::Cop::House::Rule::NAMES\tset\t:HOUSE\n";
    for (name, facts, is_read) in [
        ("constants", format!("{table}{names}"), true),
        ("constants-less", table.into(), false),
    ] {
        let project = readable(name, &facts);
        let code = INTERPRETED.replace(
            "node.name == :HOUSE\n        end",
            "defined?(::Rack::Utils::SYMBOL_TO_STATUS_CODE) && NAMES.include?(node.name) && \
                 ::Rack::Utils::SYMBOL_TO_STATUS_CODE.key(200) == :ok\n        end; \
                 NAMES = Enumerable.instance_methods.to_set",
        );
        project.write("cops/house.rb", &code);
        assert_eq!(project.lint_all(""), FOUND);
        let line = project.run_by();
        let has_agreed = line.contains("agreed on 2 files, with 1 offense");
        assert_eq!(has_agreed, is_read, "{line}");
    }
}

#[test]
fn a_syntax_error_needs_no_ruby_for_cops_that_only_see_valid_files() {
    let broken = "foo(\n";
    for (name, facts, log) in [
        ("broken", "need_syntax\tHouse/Quiet\tHouse/Rule\n", ""),
        (
            "broken-other",
            "need_syntax\tHouse/Quiet\n",
            "start\nsome a.rb House/Rule\nwhole a.rb\n",
        ),
    ] {
        let project = readable(name, facts);
        let config = std::fs::read_to_string(project.root.join(".rubocop.yml")).unwrap();
        let config = config.replace("{Exclude", "{TargetRubyVersion: 3.4, Exclude");
        project.write(".rubocop.yml", &config);
        assert_eq!(project.lint_all(""), FOUND);
        project.log();
        project.write("a.rb", broken);
        let (_, out, _) = project.lint("", &[]);
        assert_eq!(project.log(), log);
        // The fake parses nothing, so its answer is that there is no error.
        assert_eq!(out.contains("@/a.rb:1:5: F: Lint/Syntax:"), log.is_empty());
    }
}

/// As the cops of rubocop-rails that look at the schema.
#[test]
fn a_verdict_rests_on_what_the_cop_reads_besides_the_file() {
    let project = readable("external", "");
    let facts = std::fs::read_to_string(project.root.join("bin/facts")).unwrap();
    let root = project.root.display();
    let schema = |checksum: &str| {
        project.write("schema.txt", checksum);
        let more = format!("external\tHouse/Rule\t{checksum}\ndepends\tread\t{root}/schema.txt\n");
        project.write("bin/facts", &format!("{facts}{more}"));
    };
    schema("1");
    assert_eq!(project.lint_all(""), FOUND);
    project.log();
    project.write("a.rb", "foo(2)\n");
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "", "it runs here like any other");

    // What either side found before is stale, and for the other cop it isn't.
    schema("2");
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(
        project.log(),
        "start\nsome a.rb House/Rule\nsome b.rb House/Rule\n"
    );
    project.write("a.rb", "foo(3)\n");
    let (_, out, err) = project.lint("", &["--profile"]);
    assert_eq!(out, FOUND);
    assert_eq!(project.log(), "start\nsome a.rb House/Rule\n");
    let why = "House/Rule needed it for 1 file: no full run has compared it yet";
    assert!(err.contains(why), "{err}");

    // The next full run has all of RuboCop's results, and compares them.
    assert_eq!(project.lint_all(""), FOUND);
    assert_eq!(project.log(), "");
    project.write("a.rb", "foo(4)\n");
    assert_eq!(project.lint("", &[]).1, FOUND);
    assert_eq!(project.log(), "");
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
    let projects = recorded.as_array().unwrap().iter();
    let runs: Vec<(&Value, &Value)> = projects
        .flat_map(|project| {
            let runs = project["runs"].as_array().unwrap().iter();
            runs.map(move |run| (project, run))
        })
        .collect();
    // A run mostly waits for the processes it starts.
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((project, run)) = runs.get(next.fetch_add(1, Relaxed)) {
                    replay(project, run);
                }
            });
        }
    });
    assert!(next.into_inner() >= runs.len());
}

/// In a directory of its own, and so with an empty cache, as it was recorded.
fn replay(project: &Value, run: &Value) {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let name = project["name"].as_str().unwrap();
    let id = format!("{}-{}", std::process::id(), COUNT.fetch_add(1, Relaxed));
    let root = std::env::temp_dir().join(format!("rustycop-rec-{id}-{name}"));
    std::fs::create_dir_all(&root).unwrap();
    let root = Dir(std::fs::canonicalize(root).unwrap());
    let (dir, fake) = (root.0.join("project"), root.0.join("fake"));
    let at = dir.to_str().unwrap();
    std::fs::create_dir_all(&fake).unwrap();
    let script = here.join("tests/fallback/replay.sh");
    std::fs::copy(script, fake.join("rubocop")).unwrap();
    write_all(&dir, &project["files"]);
    let all = files_in(&dir);
    write_all(&dir, &run["edit"]);
    for (i, start) in run["starts"].as_array().unwrap().iter().enumerate() {
        let fake = fake.join((i + 1).to_string());
        let _ = std::fs::remove_dir_all(&fake);
        std::fs::create_dir(&fake).unwrap();
        let hello = [&start["hello"], &project["registry"]];
        let hello = hello.map(|text| text.as_str().unwrap()).concat();
        let hello = hello.replace("\t@", &format!("\t{at}"));
        std::fs::write(fake.join("hello"), hello).unwrap();
        for (key, block) in start["blocks"].as_object().unwrap() {
            let block = block.as_str().unwrap().replace("\t@/", &format!("\t{at}/"));
            let name = key.replace("@/", "").replace('/', "%");
            std::fs::write(fake.join(name), block).unwrap();
        }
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
        let out = String::from_utf8_lossy(&output.stdout);
        let expected = run["out"].as_str().unwrap();
        if expected.starts_with('{') {
            let [ours, theirs]: [Value; 2] = [&*out, expected].map(|text| {
                serde_json::from_str(text)
                    .unwrap_or_else(|error| panic!("{case}: {error}\n{errors}"))
            });
            assert_eq!(ours["files"], theirs["files"], "{case}\n{errors}");
            assert_eq!(ours["summary"], theirs["summary"], "{case}");
        } else {
            assert_eq!(out, expected, "{case}\n{errors}");
        }
        assert_eq!(
            output.status.code(),
            run["status"].as_i64().map(|n| n as i32),
            "{case}"
        );
        let has_started = std::fs::remove_file(fake.join("log")).is_ok();
        let corrects = |arg: &Value| ["-a", "-A", "-x"].iter().any(|flag| arg == flag);
        let may_start = start == "cold" || args.iter().any(corrects);
        assert!(may_start || !has_started, "{case}");

        for (path, text) in run["after"].as_object().unwrap() {
            let ours = std::fs::read_to_string(dir.join(path)).unwrap_or_default();
            let (ours, theirs) = (timeless(&ours), text.as_str().unwrap());
            assert_eq!(ours, theirs, "{case}: {path}\n{errors}");
            std::fs::remove_file(dir.join(path)).unwrap();
        }
        write_all(&dir, &project["files"]);
        assert_eq!(files_in(&dir), all, "{case}");
        write_all(&dir, &run["edit"]);
    }
}

/// Without the time of day that a todo file has.
fn timeless(text: &str) -> String {
    let lines = text.split_inclusive('\n').map(|line| {
        let rest = line.strip_prefix("# on ");
        match rest.and_then(|rest| rest.split_once(" UTC using")) {
            Some((_, rest)) => format!("# on TIME using{rest}"),
            None => line.into(),
        }
    });
    lines.collect()
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap();
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| match path.is_dir() {
            true => files_in(&path),
            false => vec![path],
        })
        .collect();
    files.sort();
    files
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

#[test]
fn bundler_under_the_wrong_ruby_is_explained() {
    let project = Project::new("wrong-ruby");
    project.write(".ruby-version", "4.1.9\n");
    project.write("Gemfile.lock", "GEM\n  specs:\n    rubocop (1.93.0)\n");
    let bundle = "#!/bin/sh\necho \"Could not find 'bundler' (4.0.11)\" >&2\necho 'from x.rb:1' >&2\nexit 1\n";
    project.write("bin/bundle", bundle);
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(project.root.join("bin/bundle"), mode).unwrap();
    let (status, _, err) = project.lint("", &[]);
    assert_eq!(status, 2);
    for word in [
        "`bundle exec rubocop` stopped before it got to inspect files",
        "  --> This is probably the wrong Ruby: ",
        ".ruby-version asks for 4.1.9",
        "  --> It printed: Could not find 'bundler' (4.0.11)\n",
    ] {
        assert!(err.contains(word), "no {word:?} in {err}");
    }
    assert!(!err.contains("from x.rb:1"), "{err}");
}
