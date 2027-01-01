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
        let all = files_in(&dir);

        for run in project["runs"].as_array().unwrap() {
            // Each was recorded with an empty cache.
            let _ = std::fs::remove_dir_all(root.0.join("cache"));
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
                assert!(start == "cold" || !has_started, "{case}");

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
            for path in run["edit"].as_object().unwrap().keys() {
                std::fs::remove_file(dir.join(path)).unwrap();
            }
            write_all(&dir, &project["files"]);
        }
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
