//! Whole runs: compared with RuboCop's output for the same offenses (see
//! `tests/cli/record.rb`), and with a real cop from the config to the exit code.

use super::lint::{FileReport, Linter, Native, Offense, Request, Target};
use super::{Io, run};
use crate::config::{Env, Map, Registry, Value, without_pointers, yaml};
use crate::cop::{Cop, CopDef, CopMeta, Cx, Interests, Plugin, Severity};
use crate::engine::{Correction, Edit, Location};
use crate::fallback::Summary;
use crate::source::{Source, Span};
use crate::tree::Node;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;

struct Project {
    root: String,
}

impl Project {
    fn new<'a>(name: &str, files: impl IntoIterator<Item = (&'a str, String)>) -> Self {
        let dir = format!("/tmp/rustycop-cli-{}-{name}", std::process::id());
        std::fs::create_dir_all(&dir).unwrap();
        let root = std::fs::canonicalize(dir).unwrap();
        for (i, (path, text)) in files.into_iter().enumerate() {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(i as u64);
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(time).unwrap();
        }
        Self {
            root: root.to_str().unwrap().into(),
        }
    }

    fn run(&self, args: &str, stdin: &str, linter: &dyn Linter) -> (u8, String, String) {
        self.run_with([], args, stdin, linter)
    }

    fn run_with<const N: usize>(
        &self,
        vars: [(String, String); N],
        args: &str,
        stdin: &str,
        linter: &dyn Linter,
    ) -> (u8, String, String) {
        let args = super::args::shell_split(args).ok().unwrap();
        let env = Env {
            cwd: self.root.clone(),
            vars: vars.into(),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut io = Io {
            input: &mut stdin.as_bytes(),
            out: &mut out,
            err: &mut err,
            out_is_terminal: false,
            err_is_terminal: false,
        };
        let status = run(&args, env, &mut io, linter);
        let text = |bytes| String::from_utf8(bytes).unwrap().replace(&self.root, "@");
        (status, text(out), text(err))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Has every cop, and finds what `cases.yml` lists.
struct Listed<'a> {
    root: &'a str,
    offenses: &'a Map,
}

impl Listed<'_> {
    fn file(&self, target: &Target, request: &Request) -> Result<FileReport, String> {
        let path = target.path.strip_prefix(self.root).unwrap();
        let bytes = match &request.stdin {
            Some(source) => source.clone(),
            None => std::fs::read(&target.path)
                .map_err(|_| format!("No such file or directory: {}", target.path))?,
        };
        let source = Source::new(path, bytes).unwrap();
        let listed = self.offenses.get(&path[1..]).map(Value::to_list);
        let listed = listed.unwrap_or_default();
        let offenses = listed.iter().map(|o| offense(&source, o.as_map().unwrap()));
        Ok(FileReport {
            offenses: offenses
                .filter(|offense| target.cops.is_available(&offense.cop))
                .collect(),
            text: source.text().into(),
            ..FileReport::default()
        })
    }
}

impl Linter for Listed<'_> {
    fn has(&self, _cop: &str) -> bool {
        true
    }

    fn lint(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String> {
        for (index, target) in targets.iter().enumerate() {
            if each(index, self.file(target, request)?).is_break() {
                break;
            }
        }
        Ok(())
    }
}

fn offense(source: &Source, listed: &Map) -> Offense {
    let text = |key: &str| listed.get(key).map(Value::to_string);
    let locate = |list: &[Value]| {
        let byte = |i: usize| {
            let Value::Int(position) = list[i] else {
                panic!("not a position")
            };
            let mut chars = source.text().char_indices().map(|(at, _)| at as u32);
            let end = source.text().len() as u32;
            chars.nth(position as usize).unwrap_or(end)
        };
        super::lint::location(source, Span::new(byte(0), byte(1)))
    };
    let whole_file = Location {
        start_line: 1,
        start_column: 1,
        last_line: 1,
        last_column: 1,
        begin_pos: 0,
        end_pos: 0,
    };
    let at = listed.get("at").unwrap().to_list();
    let is_suppressed = listed.contains_key("suppressed");
    let edits = listed.get("fix").map(Value::to_list).unwrap_or_default();
    Offense {
        corrected: None,
        cop: text("cop").unwrap().into(),
        message: text("message").unwrap(),
        severity: Severity::from_name(&text("severity").unwrap()).unwrap(),
        at: if at.is_empty() {
            whole_file
        } else {
            locate(&at)
        },
        suppressed: is_suppressed.then(|| text("reason")),
        correctable: !edits.is_empty(),
        correction: Some(Correction {
            safe: !listed.contains_key("unsafe"),
            edits: edits
                .iter()
                .map(|edit| Edit {
                    at: locate(&edit.to_list()),
                    replacement: edit.to_list()[2].to_string(),
                })
                .collect(),
        }),
    }
}

fn load(text: &str) -> Map {
    match yaml::parse(text).unwrap().root {
        Value::Map(map) => map,
        _ => panic!("not a map"),
    }
}

#[test]
fn prints_what_rubocop_prints() {
    let cases = load(include_str!("../../tests/cli/cases.yml"));
    let expected = load(include_str!("../../tests/cli/expected.yml"));
    let mut differences = String::new();
    for (name, case) in cases.section("projects").unwrap().iter() {
        let case = case.as_map().unwrap();
        let files = case.section("files").unwrap();
        let config = (".rubocop.yml", case.get("config").unwrap().to_string());
        let files = files.iter().map(|(path, text)| (path, text.to_string()));
        let project = Project::new(name, files.chain([config]));
        let linter = Listed {
            root: &project.root,
            offenses: case.section("offenses").unwrap(),
        };
        let stdin = std::fs::read_to_string(Path::new(&project.root).join("lib/many.rb"));
        let stdin = stdin.unwrap_or_default();
        for run in expected.get(name).unwrap().to_list() {
            let run = run.as_map().unwrap();
            let text = |key: &str| run.get(key).unwrap().to_string();
            let (status, out, err) = project.run(&text("args"), &stdin, &linter);
            let version = format!(",\"rustycop_version\":\"{}\"", env!("CARGO_PKG_VERSION"));
            let mut out = out.replace(&version, "");
            if let Some(at) = out.find("Finished in ") {
                out.truncate(at);
                out.push_str("Finished in N seconds\n");
            }
            let out = without_our_sections(&out);
            for (what, ours) in [
                ("status", status.to_string()),
                ("out", out),
                ("err", without_pointers(&err)),
            ] {
                if text(what) != ours {
                    let args = text("args");
                    let theirs = text(what);
                    differences.push_str(&format!(
                        "--- {name}: rubocop {args}: {what}\n{theirs}\n+++ ours\n{ours}\n"
                    ));
                }
            }
        }
    }
    assert!(differences.is_empty(), "\n{differences}");
}

/// RuboCop's part of what `--explain` prints.
fn without_our_sections(out: &str) -> String {
    let mut is_ours = false;
    let mut kept = Vec::new();
    for line in out.split('\n') {
        if line.starts_with("In ") || line == "What to type" {
            if !std::mem::replace(&mut is_ours, true) {
                kept.pop();
            }
        } else if !is_ours {
            kept.push(line);
        } else if !line.is_empty() && !line.starts_with("  ") {
            // Another cop, after an empty line.
            is_ours = false;
            kept.extend(["", line]);
        }
    }
    if is_ours {
        kept.push("");
    }
    kept.join("\n")
}

/// Dislikes calls of `bad`, and panics at `panic!`'s namesake.
struct NoBad;

impl Cop for NoBad {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["bad", "boom"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        assert!(!node.is_method("boom"), "boom");
        cx.offense_with_fix(node, "Use `good`.", |fixer, _| fixer.replace(node, "good"));
    }
}

fn no_bad(name: &'static str) -> CopDef {
    CopDef {
        name: name.into(),
        meta: CopMeta::default(),
        new: Arc::new(|_| Ok(Box::new(NoBad))),
    }
}

fn native(name: &'static str) -> Native {
    Native::new([no_bad(name)])
}

#[test]
fn a_plugin_brings_its_defaults_and_config_changes_them() {
    let defaults = "House/NoBad: {Enabled: true, Severity: error}\nHouse/Off: {Enabled: false}\n";
    let linter = Native::with_plugins(vec![Plugin {
        name: "rubocop-house".into(),
        version: "1.0".into(),
        default_yml: defaults.into(),
        cops: vec![no_bad("House/NoBad"), no_bad("House/Off")],
    }]);
    let config = "plugins: rubocop-house\nHouse/NoBad: {Exclude: [skipped.rb]}\n";
    let files = [
        (".rubocop.yml", config.to_string()),
        ("a.rb", "bad\n".to_string()),
        ("skipped.rb", "bad\n".to_string()),
    ];
    let project = Project::new("plugin", files);
    let (status, out, err) = project.run("-f e --no-fallback", "", &linter);
    // Built-in cops are on as well.
    let house: Vec<&str> = out.lines().filter(|line| line.contains("House/")).collect();
    assert_eq!(
        house,
        ["@/a.rb:1:1: E: [Correctable] House/NoBad: Use `good`."],
        "{err}"
    );
    assert_eq!(status, 1);

    std::fs::remove_file(format!("{}/.rubocop.yml", project.root)).unwrap();
    let (_, out, _) = project.run("-f e --no-fallback", "", &linter);
    assert_eq!(out.matches("House/NoBad").count(), 2, "{out}");
}

#[test]
fn a_cop_runs_from_config_to_exit_code() {
    let config = "\
AllCops: {TargetRubyVersion: 3.4, DisabledByDefault: true, SuggestExtensions: false}
Lint/RedundantCopDisableDirective: {Enabled: true}
Style/Send: {Enabled: true, Severity: error, Exclude: [skipped.rb]}
Style/Copyright: {Enabled: true, Notice: x}
";
    let directives = "\
bad # rubocop:disable Style/Send -- for now
good # rubocop:disable Style/Send
# rubocop:disable-next Style/Send
foo(<<~A,
  text
A
  bad)
bad
good # rubocop:disable Style/Copyright
";
    let files = [
        (".rubocop.yml", config.to_string()),
        ("a.rb", "x = bad\r\n'\u{e9}'; bad\r\n".to_string()),
        ("directives.rb", directives.to_string()),
        ("skipped.rb", "bad\n".to_string()),
        (
            "sub/.rubocop.yml",
            "inherit_from: ../.rubocop.yml\nStyle/Send: {Enabled: false}\n".into(),
        ),
        (
            "sub/opted_in.rb",
            "bad\n# rubocop:enable-next Style/Send\nbad\n".into(),
        ),
        ("syntax.rb", "x = 1 +\n".to_string()),
    ];
    let project = Project::new("native", files);
    let linter = native("Style/Send");
    let (status, out, err) = project.run("-f emacs --no-fallback", "", &linter);
    assert_eq!(
        out,
        "\
@/a.rb:1:5: E: [Correctable] Style/Send: Use `good`.
@/a.rb:2:6: E: [Correctable] Style/Send: Use `good`.
@/directives.rb:2:6: W: [Correctable] Lint/RedundantCopDisableDirective: Unnecessary disabling of `Style/Send`.
@/directives.rb:8:1: E: [Correctable] Style/Send: Use `good`.
@/sub/opted_in.rb:3:1: E: [Correctable] Style/Send: Use `good`.
@/syntax.rb:1:8: F: Lint/Syntax: unexpected end-of-input; expected an expression after the operator (Using Ruby 3.4 parser; configure using `TargetRubyVersion` parameter, under `AllCops`)
"
    );
    assert_eq!(
        err,
        "\n1 cop was not run, because only RuboCop has it:\n  Style: Copyright\n\
         Leave out --no-fallback to have RuboCop run it.\n"
    );
    assert_eq!(status, 1);

    let (status, out, _) = project.run(
        "--no-fallback -f e --display-suppressed directives.rb",
        "",
        &linter,
    );
    assert!(out.contains(":1:1: E: [Suppressed] Style/Send"), "{out}");
    assert!(out.contains(":7:3: E: [Suppressed] Style/Send"), "{out}");
    assert_eq!(status, 1);

    let (status, out, _) = project.run("-f json --only Style/Send a.rb", "", &linter);
    let fix = "\"correction\":{\"safe\":true,\"edits\":[{\"start_line\":2,\"start_column\":6,\
               \"last_line\":2,\"last_column\":8,\"begin_pos\":13,\"end_pos\":16,\
               \"replacement\":\"good\"}]}";
    assert!(out.contains(fix), "{out}");
    assert_eq!(status, 1);

    let args = "--no-fallback -f e --except Style/Send a.rb skipped.rb";
    let (status, out, _) = project.run(args, "", &linter);
    assert_eq!((status, out.as_str()), (0, ""));
}

#[test]
fn a_failing_cop_and_an_unreadable_file_fail_the_run() {
    let files = [
        (".rubocop.yml", "AllCops: {NewCops: disable}".to_string()),
        ("boom.rb", "x\n  boom\nbad\n".to_string()),
        ("koi8.rb", "# encoding: koi8-r\nx = '\u{e9}'\n".to_string()),
    ];
    let project = Project::new("failures", files);
    let linter = native("Style/Send");
    let (status, out, err) = project.run("-f e --only Style/Send boom.rb", "", &linter);
    assert!(out.contains("boom.rb:3:1"), "{out}");
    let error = "An error occurred while Style/Send cop was inspecting @/boom.rb:2:2.\nboom (";
    assert!(err.contains(error), "{err}");
    assert_eq!(status, 1);

    let (status, out, err) = project.run(
        "--no-fallback -f quiet --only Style/Send koi8.rb",
        "",
        &linter,
    );
    assert_eq!((status, out.as_str()), (1, ""));
    assert!(
        err.contains("could not be inspected without RuboCop:\n  koi8.rb"),
        "{err}"
    );
}

fn explained(project: &Project, args: &str) -> (u8, String, String) {
    project.run(args, "", &native("Style/StringLiterals"))
}

#[test]
fn explain_says_which_line_decides() {
    let files = [
        (
            ".rubocop.yml",
            "inherit_from: [base.yml, todo.yml]\nAllCops: {NewCops: disable}\nStyle/StringLiterals:\n  \
             Exclude: [b.rb]\n  inherit_mode: {merge: [Exclude]}\n",
        ),
        (
            "base.yml",
            "LineLength:\n  Enabled: false\n  Max: 99\nMetrics: {Enabled: false}\n",
        ),
        (
            "todo.yml",
            "Layout/LineLength:\n  Max: 150\nStyle/StringLiterals:\n  Exclude: [a.rb]\n",
        ),
    ];
    let files = files.map(|(path, text)| (path, text.to_string()));
    let project = Project::new("explain", files);
    for (cop, expected) in [
        (
            "LineLength",
            "\
In this project

  Runs:        no, `Enabled: false`, base.yml:2
  Run by:      RuboCop, which RustyCop starts for it
  Settings:    Max: 150 (default: 120), todo.yml:2

What to type

  Try it:      rustycop --only Layout/LineLength
  Switch on:   add to .rubocop.yml:  Layout/LineLength: {Enabled: true}
",
        ),
        (
            "string_literals",
            "\
In this project

  Runs:        yes, RuboCop's default
  Run by:      RustyCop
  Settings:    Exclude: a.rb, b.rb, .rubocop.yml:4 and todo.yml:4

What to type

  Correct:     rustycop -a --only Style/StringLiterals
  Allow once:  # rubocop:disable Style/StringLiterals  (at the end of the line)
  Switch off:  set `Enabled: false` under .rubocop.yml:3
",
        ),
        (
            "Metrics/AbcSize",
            "  Runs:        no, its department is off, with `Metrics: Enabled: false`, base.yml:4\n",
        ),
        (
            "Style/ItAssignment",
            "  Runs:        no, new in 1.70, and `AllCops: NewCops: disable`, .rubocop.yml:2\n",
        ),
        (
            "Lint/Syntax",
            "  Runs:        yes, it can't be switched off\n",
        ),
    ] {
        let (status, out, err) = explained(&project, &format!("--explain {cop}"));
        assert!(out.contains(expected), "{cop}: {out}");
        assert_eq!(status, 0);
        assert!(err.contains("no department given for LineLength"), "{err}");
    }
}

#[test]
fn explain_answers_although_config_takes_ruby_to_read() {
    let erb = (
        ".rubocop.yml",
        "Style/For: {Enabled: <%= 1 %>}\n".to_string(),
    );
    let project = Project::new("explain-erb", [erb]);
    let (status, out, _) = explained(&project, "--explain Style/For");
    assert!(out.starts_with("Style/For\n\n  Checks use of"), "{out}");
    assert!(
        out.contains("Runs:        not known") && out.contains(".rubocop.yml contains ERB"),
        "{out}"
    );
    assert_eq!(status, 0);

    let (status, _, err) = explained(&project, "--explain House/Cop --no-fallback");
    assert!(
        err.contains("House/Cop isn't one of RuboCop's own cops"),
        "{err}"
    );
    assert_eq!(status, 2);
}

#[test]
fn unknown_names_lead_to_known_ones() {
    let project = Project::new("names", [(".rubocop.yml", String::new())]);
    for (name, expected) in [
        ("GuardClose", "Did you mean Style/GuardClause?"),
        ("Style/LineLength", "  --> Layout/LineLength has that name."),
        (
            "Layout/AlignHash",
            "has been renamed to `Layout/HashAlignment`.",
        ),
        (
            "Rails/Present",
            "`Rails/Present` is in the `rubocop-rails` gem. Install it and list it under `plugins`",
        ),
        ("heredocs", "  --> Cops about that: "),
        ("Qqq/Zzz", "`rustycop --show-cops` lists them all."),
    ] {
        for option in ["--explain", "--show-cops"] {
            let (status, _, err) = explained(&project, &format!("{option} {name}"));
            assert!(err.contains(expected), "{option} {name}: {err}");
            assert_eq!(status, 2);
        }
    }
    // `Bundler/GemVersion` and `Gemspec/...` would be a guess.
    let (status, _, err) = explained(&project, "--explain EmptyLines,Layout");
    assert_eq!(status, 2, "{err}");
}

#[test]
fn config_problems_come_with_their_line() {
    for (config, expected) in [
        (
            "Style/StringLiterals:\n  EnforcedStyle: double_quote\n",
            "  --> .rubocop.yml:2, did you mean `double_quotes`?\n",
        ),
        ("Style/For:\n  Enabled: nope\n", "  --> .rubocop.yml:2\n"),
        ("\nStyle/Fro: {}\n", "  --> .rubocop.yml:2\n"),
        (
            "LineLength:\n  AllowURL: true\n",
            "  --> .rubocop.yml:2, did you mean `AllowURI`?\n",
        ),
        ("AllCops:\n  NewCops: yes\n", "  --> .rubocop.yml:2\n"),
        (
            "Style/For: {}\nLayout/AlignHash: {}\n",
            "  --> .rubocop.yml:2\n",
        ),
        (
            "\ninherit_from: gone.yml\n",
            "  --> .rubocop.yml:2 inherits from it\n",
        ),
    ] {
        let project = Project::new("problems", [(".rubocop.yml", config.to_string())]);
        let (_, _, err) = explained(&project, "--list-target-files");
        assert!(err.contains(expected), "{config}{err}");
    }
}

#[test]
fn explain_answers_although_config_is_broken() {
    let config = "Style/For:\n  EnforcedStyle: nope\n".to_string();
    let project = Project::new("explain-broken", [(".rubocop.yml", config)]);
    let (status, out, err) = explained(&project, "--explain GuardClause");
    assert!(out.starts_with("Style/GuardClause\n\n"), "{out}");
    let problem = "In this project

  Runs:        not known; above are RuboCop's defaults
  Because:     invalid EnforcedStyle 'nope' for Style/For found in .rubocop.yml
               Valid choices are: each, for
               .rubocop.yml:2
";
    assert!(out.contains(problem), "{out}");
    assert_eq!((status, err.as_str()), (2, ""));

    let (status, _, err) = explained(&project, "--explain House/Cop");
    assert!(err.contains("Unrecognized cop: House/Cop."), "{err}");
    assert!(err.contains("It may come from config, which can't be read: invalid"));
    assert_eq!(status, 2);

    let (status, out, err) = explained(&project, "--docs Style/For");
    assert!(out.contains("#stylefor") && err.contains("invalid EnforcedStyle"));
    assert_eq!(status, 2);
}

#[test]
fn explain_says_whether_a_file_is_covered() {
    let files = [
        (
            ".rubocop.yml",
            "inherit_from: .rubocop_todo.yml\nAllCops:\n  NewCops: disable\n  Exclude:\n    - vendor/**/*\n\
             Style/Not: {Enabled: false}\nStyle/For: {Include: ['lib/**/*']}\n",
        ),
        (
            ".rubocop_todo.yml",
            "Style/StringLiterals:\n  Exclude:\n    - 'x.rb'\n    - 'app/a.rb'\n",
        ),
        (
            "sub/.rubocop.yml",
            "Style/StringLiterals:\n  Enabled: false\n",
        ),
        ("sub/a.rb", "a\n"),
        ("app/a.rb", "a\n"),
        ("vendor/a.rb", "a\n"),
        ("notes.txt", "a\n"),
        (
            "app/b.rb",
            "# rubocop:enable Style/Not\na # rubocop:disable Style/StringLiterals\n\
             # rubocop:disable all -- old\na\n",
        ),
    ];
    let project = Project::new(
        "explain-file",
        files.map(|(path, text)| (path, text.into())),
    );
    for (args, expected) in [
        (
            "StringLiterals app/a.rb",
            "In app/a.rb\n\n  Applies:     no, `Exclude: app/a.rb`, .rubocop_todo.yml:4\n\nWhat to type\n",
        ),
        (
            "StringLiterals vendor/a.rb",
            "  Applies:     no, `AllCops: Exclude: vendor/**/*`, .rubocop.yml:5\n               \
             (`rustycop vendor/a.rb` still inspects it, as it is named)\n",
        ),
        (
            "StringLiterals notes.txt",
            "  Applies:     no, it doesn't look like Ruby",
        ),
        (
            "StringLiterals sub/a.rb",
            "  Applies:     no, `Enabled: false`, sub/.rubocop.yml:2\n  \
             Config:      sub/.rubocop.yml, which is nearer than the one above\n",
        ),
        (
            "Style/For app/a.rb",
            "  Applies:     no, it isn't in `Include: lib/**/*`, .rubocop.yml:7\n",
        ),
        (
            "StringLiterals app/b.rb",
            "  Applies:     yes, except where a comment switches it off\n  \
             Comments:    `# rubocop:disable Style/StringLiterals` on line 2: off for line 2\n               \
             `# rubocop:disable all` on line 3: off for line 3 to the end\n",
        ),
        (
            "Style/Not app/b.rb",
            "  Applies:     yes, where a comment in it switches the cop on\n",
        ),
        (
            "Style/Not vendor/a.rb",
            "  Applies:     no, `Enabled: false`, .rubocop.yml:6\n",
        ),
        (
            "Style/Not Style/For",
            "there is no such file. To explain both cops: --explain Style/Not,Style/For\n",
        ),
        (
            "Style/Not app",
            "  Applies:     it is a directory. Name a file in it.\n",
        ),
    ] {
        let (status, out, err) = explained(&project, &format!("--explain {args}"));
        assert!(out.contains(expected), "{args}: {out}");
        assert_eq!((status, err.as_str()), (0, ""), "{args}");
    }
}

#[test]
fn a_terminal_gets_a_hint_about_the_most_frequent_cop() {
    let files = [
        ("a.rb", "bad\n".to_string()),
        (".rubocop.yml", String::new()),
    ];
    let project = Project::new("hint", files);
    let hint = "rustycop --explain Style/StringLiterals\n";
    let run_with = |args: &str, err_is_terminal: bool, ci: bool| {
        let args = super::args::shell_split(args).ok().unwrap();
        let vars = ci.then(|| ("CI".to_string(), "true".to_string()));
        let env = Env {
            cwd: project.root.clone(),
            vars: vars.into_iter().collect(),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut io = Io {
            input: &mut &b""[..],
            out: &mut out,
            err: &mut err,
            out_is_terminal: false,
            err_is_terminal,
        };
        run(&args, env, &mut io, &native("Style/StringLiterals"));
        assert!(!String::from_utf8(out).unwrap().contains("--explain"));
        String::from_utf8(err).unwrap().matches(hint).count()
    };
    let args = "--no-fallback --only Style/StringLiterals";
    assert_eq!(run_with(args, true, false), 1);
    assert_eq!(run_with(args, false, false), 0);
    assert_eq!(run_with(args, true, true), 0);
    assert_eq!(run_with(&format!("{args} -f quiet"), true, false), 0);
}

#[test]
fn docs_takes_the_names_that_explain_takes() {
    let project = Project::new("docs", [(".rubocop.yml", String::new())]);
    let url = "https://docs.rubocop.org/rubocop/cops_style.html#styleguardclause\n";
    for (args, expected) in [
        ("--docs", (0, "https://docs.rubocop.org/rubocop\n", "")),
        ("--docs GuardClause", (0, url, "")),
        (
            "--docs GuardClose",
            (2, "", "Did you mean Style/GuardClause?"),
        ),
        ("--docs heredoc", (2, "", "Cops about that: ")),
        (
            "--show-docs-url GuardClause",
            (2, "\n", "Style/GuardClause has that name."),
        ),
    ] {
        let (status, out, err) = explained(&project, args);
        assert_eq!((status, out.as_str()), (expected.0, expected.1), "{args}");
        assert!(err.contains(expected.2), "{args}: {err}");
    }
}

/// Leaves calls of `unsure` to RuboCop, after an offense that then doesn't count.
struct Unsure;

impl Cop for Unsure {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["unsure", "bad"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        cx.offense(node, "Ours.");
        if node.is_method("unsure") {
            cx.hand_over("who knows");
        }
    }
}

#[test]
fn only_changed_files_are_linted() {
    let config = "AllCops: {DisabledByDefault: true}\nStyle/Not: {Enabled: true}\n";
    let bad = || "bad\n".to_string();
    let files = [
        (".rubocop.yml", config.into()),
        (".gitignore", "ignored.rb".into()),
    ];
    let files = files.into_iter().chain(
        [
            "lib/old.rb",
            "lib/é b.rb",
            "new.rb",
            "gone.rb",
            "ignored.rb",
        ]
        .map(|file| (file, bad())),
    );
    let project = Project::new("changed", files);
    let git = |args: &[&str]| {
        let who = ["-c", "user.name=example", "-c", "user.email=example"];
        let mut git = std::process::Command::new("git");
        git.current_dir(&project.root).args(who).args(args);
        // A hook that runs the tests has these set.
        git.env_remove("GIT_DIR").env_remove("GIT_INDEX_FILE");
        assert!(git.output().unwrap().status.success(), "git {args:?}");
    };
    let linter = Native::new([no_bad("Style/Not")]);
    let path = || ("PATH".to_string(), std::env::var("PATH").unwrap());
    let files = |args: &str| {
        let args = format!("-f files {args}");
        let (status, out, err) = project.run_with([path()], &args, "", &linter);
        let out = out.replace("@/", "");
        (status, out.lines().collect::<Vec<_>>().join(", "), err)
    };
    let (status, _, err) = files("--changed");
    assert_eq!(status, 2);
    assert!(
        err.starts_with("Error: --changed could not ask git"),
        "{err}"
    );

    git(&["init", "--quiet"]);
    git(&["add", "lib"]);
    git(&["config", "diff.relative", "true"]);
    let all = "gone.rb, lib/old.rb, lib/é b.rb, new.rb";
    assert_eq!(files("--changed"), (1, all.into(), String::new()));
    git(&["add", "gone.rb"]);
    git(&["commit", "--quiet", "--no-verify", "-m", "One"]);
    std::fs::remove_file(format!("{}/gone.rb", project.root)).unwrap();
    std::fs::write(format!("{}/lib/é b.rb", project.root), "bad\nbad\n").unwrap();
    assert_eq!(files("--changed").1, "lib/é b.rb, new.rb");
    assert_eq!(files("--changed lib").1, "lib/é b.rb");
    git(&["commit", "--quiet", "--no-verify", "-am", "Two"]);
    assert_eq!(files("--changed=HEAD~1 lib").1, "lib/é b.rb");
    assert_eq!(files("--changed lib"), (0, String::new(), String::new()));

    git(&["branch", "lib"]);
    let (status, _, err) = files("--changed lib");
    assert_eq!(status, 2);
    assert!(err.contains("both a path and a git revision"), "{err}");
}

/// What RuboCop 1.93.0 says of the same project, with a cop that finds the same.
#[test]
fn unused_todo_entries_are_listed() {
    let config = "inherit_from: .rubocop_todo.yml
AllCops: {NewCops: disable, DisabledByDefault: true, Exclude: [vendor/**/*]}
Style/Not: {Enabled: true}
Style/For: {Enabled: false}
";
    let todo = "Style/Not:
  Exclude:
    - 'bad.rb'
    - 'fixed.rb'
    - 'gone.rb'
    - 'allowed.rb'
    - 'lib/**/*'
    - 'app/*.rb'
    - 'vendor/**/*'
Style/For:
  Exclude:
    - 'bad.rb'
Metrics/MethodLength:
  Enabled: false
  Max: 20
";
    let bad = "bad\n";
    let files = [
        (".rubocop.yml", config),
        (".rubocop_todo.yml", todo),
        ("bad.rb", bad),
        ("fixed.rb", "good\n"),
        ("allowed.rb", "bad # rubocop:disable Style/Not\n"),
        ("lib/deep/bad.rb", bad),
        ("app/fixed.rb", "good\n"),
        ("vendor/bad.rb", bad),
    ];
    let project = Project::new("audit", files.map(|(path, text)| (path, text.to_string())));
    let linter = Native::new([no_bad("Style/Not"), no_bad("Style/For")]);
    let audit = |args: &str| {
        let args = format!("--report-unused-todo-entries -f quiet {args}");
        project.run(&args, "", &linter)
    };
    let unused = "
6 unused todo entries found in `.rubocop_todo.yml`:
  Style/Not: fixed.rb
  Style/Not: gone.rb
  Style/Not: allowed.rb
  Style/Not: app/*.rb
  Style/Not: vendor/**/*
  Style/For: bad.rb
";
    assert_eq!(audit(""), (1, String::new(), unused.into()));
    // The files and cops of the run don't matter.
    assert_eq!(
        audit("--only Style/For app"),
        (1, String::new(), unused.into())
    );
    let (_, _, err) = audit("--ignore-disable-comments");
    assert!(err.starts_with("\n5 unused"), "{err}");

    let write = |text: &str| std::fs::write(format!("{}/.rubocop_todo.yml", project.root), text);
    write("Style/Not: {Exclude: [bad.rb, lib/**/*]}").unwrap();
    assert_eq!(audit("app"), (0, String::new(), String::new()));
}

#[test]
fn rubocop_answers_for_files_that_a_native_cop_leaves_to_it() {
    let linter = || {
        Native::new([
            CopDef {
                name: "Style/Send".into(),
                meta: CopMeta::default(),
                new: Arc::new(|_| Ok(Box::new(Unsure))),
            },
            no_bad("Style/StringLiterals"),
        ])
    };
    // It finds `HOUSE`.
    let fake = include_str!("../../tests/fallback/rubocop.sh").replace("House/Rule", "Style/Send");
    let core = Registry::core();
    let names: Vec<&str> = core.names().collect();
    let config = "AllCops: {DisabledByDefault: true, SuggestExtensions: false}\n\
                  Style/Send: {Enabled: true}\n";
    let files = |config: String, enabled: &str| {
        [
            (".rubocop.yml", config),
            ("a.rb", "bad\n".into()),
            ("b.rb", "unsure\nHOUSE = 1\n".into()),
            ("bin/rubocop", fake.clone()),
            ("bin/registry", names.join("\t")),
            ("bin/enabled", enabled.into()),
        ]
    };
    let found = "@/a.rb:1:1: C: Style/Send: Ours.\n@/b.rb:2:1: C: Style/Send: No houses.\n";
    // With nothing else to ask RuboCop for, and with a cop that we lack.
    for (name, more, enabled, asked) in [
        ("left", "", "Lint/Syntax\tStyle/Send", "start\nwhole b.rb\n"),
        (
            "left-and-lacking",
            "Style/Copyright: {Enabled: true, Notice: x}\n",
            "Lint/Syntax\tStyle/Send\tStyle/Copyright",
            "start\nshare a.rb\nshare b.rb\nwhole b.rb\n",
        ),
    ] {
        let project = Project::new(name, files(format!("{config}{more}"), enabled));
        let run = |args: &str| {
            let rubocop = format!("sh {}/bin/rubocop", project.root);
            let vars = [("RUSTYCOP_RUBOCOP".into(), rubocop)];
            let args = format!("-f e --cache-root {}/cache {args} a.rb b.rb", project.root);
            let result = project.run_with(vars, &args, "", &linter());
            let log = format!("{}/bin/log", project.root);
            let text = std::fs::read_to_string(&log).unwrap_or_default();
            let _ = std::fs::remove_file(log);
            (result, text)
        };
        let ((_, out, err), log) = run("--no-fallback");
        assert_eq!((&*out, &*log), ("@/a.rb:1:1: C: Style/Send: Ours.\n", ""));
        let notice = "\n1 file was not checked by Style/Send, which needs RuboCop there:\n  \
                      b.rb: who knows\nLeave out --no-fallback to have RuboCop inspect them.\n";
        assert!(err.contains(notice), "{err}");

        let ((status, out, err), log) = run("");
        assert_eq!((status, &*out, &*log), (1, found, asked), "{name}: {err}");
        if more.is_empty() {
            assert!(err.contains("RuboCop inspected 1 file."), "{err}");
        }
        let ((status, out, err), log) = run("");
        assert_eq!(
            (status, &*out, &*log),
            (1, found, ""),
            "{name}, again: {err}"
        );

        // What it said of b.rb is known by now.
        let ((_, out, err), log) = run("--no-fallback");
        assert_eq!((&*out, &*err, &*log), (found, "", ""), "{name}");
    }
}

/// RuboCop can't run a cop that exists only in Rust, so a file that is RuboCop's alone
/// keeps what the cop found, and the run fails if the cop couldn't say.
#[test]
fn a_cop_that_rubocop_lacks_is_heard_on_files_that_are_rubocops_alone() {
    let unsure = |name: &'static str| CopDef::new(name, |_| Ok(Unsure));
    let defaults = "Acme/NoBad: {Enabled: true}\nAcme/Unsure: {Enabled: false}\n";
    let plugin = Plugin::new("rubocop-acme", "1.0", defaults)
        .cop(no_bad("Acme/NoBad"))
        .cop(unsure("Acme/Unsure"))
        .cop(unsure("Style/Send"));
    let linter = Native::with_plugins(vec![plugin]);
    let core = Registry::core();
    let names: Vec<&str> = core.names().collect();
    let too_deep = format!("{}1{}\nbad\n", "[".repeat(2_000), "]".repeat(2_000));
    let boom = "An error occurred while Acme/NoBad cop was inspecting @/a.rb:1:0.\nboom";
    let patched = "patched\tRuboCop::Cop::Base\t/cops/base.rb\n";
    let bad = "@/a.rb:1:1: C: [Correctable] Acme/NoBad: Use `good`.\n";
    let left = "RuboCop lacks the cop, which left the file to it: who knows";
    let unread = "Acme/NoBad cop was inspecting @/a.rb.\nonly RuboCop can read it: ";
    for (name, on, source, out, err) in [
        ("left", "Style/Send", "bad; unsure\n", bad, ""),
        ("patched", "Style/Copyright", "bad\n", bad, ""),
        (
            "disabled",
            "Style/Send",
            "bad # rubocop:disable all\nunsure\n",
            "",
            "",
        ),
        ("crashed", "Style/Send", "boom; unsure\n", "", boom),
        ("unread", "Style/Send", &*too_deep, "", unread),
        ("unsure", "Acme/Unsure", "unsure\n", "", left),
    ] {
        let facts = if name == "patched" { patched } else { "" };
        let (enabled, asked) = match name {
            "unsure" => ("Lint/Syntax".to_string(), ""),
            _ => (format!("Lint/Syntax\t{on}"), "whole a.rb\n"),
        };
        let config = format!(
            "AllCops: {{DisabledByDefault: true, SuggestExtensions: false}}\n\
             Acme/NoBad: {{Enabled: true}}\n{on}: {{Enabled: true}}\n"
        );
        let files = [
            (".rubocop.yml", config),
            ("a.rb", source.to_string()),
            (
                "bin/rubocop",
                include_str!("../../tests/fallback/rubocop.sh").into(),
            ),
            ("bin/registry", names.join("\t")),
            ("bin/enabled", enabled),
            ("bin/facts", facts.into()),
        ];
        let project = Project::new(&format!("only-rust-{name}"), files);
        let rubocop = format!("sh {}/bin/rubocop", project.root);
        let vars = [("RUSTYCOP_RUBOCOP".into(), rubocop)];
        let args = format!("-f e --cache-root {}/cache a.rb", project.root);
        let (status, found, said) = project.run_with(vars, &args, "", &linter);
        let log = std::fs::read_to_string(format!("{}/bin/log", project.root));
        let log = log.unwrap_or_default().replace("start\n", "");
        assert_eq!((&*found, &*log), (out, asked), "{name}: {said}");
        assert!(said.contains(err), "{name}: {said}");
        assert_eq!(status, u8::from(name != "disabled"), "{name}: {said}");
    }
}

/// What `lib/rustycop/takeover.rb` relies on.
#[test]
fn a_run_that_rubocop_hands_over_is_not_handed_back() {
    let config = "require: rustycop/takeover\n".to_string();
    let project = Project::new(
        "takeover",
        [(".rubocop.yml", config), ("a.rb", "bad\n".into())],
    );
    let vars = [
        (
            "RUBOCOP_OPTS".into(),
            "-r rustycop/takeover --disable-pending-cops --only Style/Send".into(),
        ),
        (
            "RUSTYCOP_TAKEN_OVER".into(),
            "1.93.0\nruby\nno such rubocop\nruby_engine=ruby\nruby_version=3.4.1".into(),
        ),
    ];
    let (status, out, err) = project.run_with(vars, "-f json", "", &native("Style/Send"));
    assert_eq!((status, &*err), (1, ""));
    let metadata = "{\"metadata\":{\"rubocop_version\":\"1.93.0\",\"ruby_engine\":\"ruby\",\
                    \"ruby_version\":\"3.4.1\",\"rustycop_version\"";
    assert!(out.starts_with(metadata), "{out}");
}

/// What `lib/rustycop/cop.rb` relies on.
#[test]
fn a_rubocop_that_asks_hears_everything_and_nothing_of_its_own() {
    let defaults = "Acme/NoBad: {Enabled: pending, Details: More.}\nAcme/Unsure: {Enabled: true}\n";
    let plugin = Plugin::new("rubocop-acme", "1.0", defaults)
        .cop(no_bad("Acme/NoBad"))
        .cop(CopDef::new("Acme/Unsure", |_| Ok(Unsure)));
    let linter = Native::with_plugins(vec![plugin]);
    let files = [(
        ".rubocop",
        "-a --extra-details --display-cop-names\n".to_string(),
    )];
    let project = Project::new("for-rubocop", files);
    let ask = |cops: &str, source: &str| {
        let args = format!("--for-rubocop --only {cops} --stdin a.rb");
        project.run_with([], &args, source, &linter)
    };

    let (status, out, err) = ask("Acme/NoBad", "bad # rubocop:disable all\n");
    assert_eq!((status, &*err), (1, ""));
    assert!(out.contains(r#""message":"Use `good`.""#), "{out}");

    let (_, out, _) = ask("Acme/NoBad,Acme/Unsure", "unsure\nbad\n");
    assert!(out.contains(r#""cop_name":"Acme/NoBad""#), "{out}");
    let error = "An error occurred while Acme/Unsure cop was inspecting";
    assert!(out.contains(error) && out.contains("who knows"), "{out}");
}

/// The gem has the same cop in Ruby, and settings that differ.
#[test]
fn a_gems_defaults_beat_those_of_the_plugin_of_its_name() {
    let defaults = "AllCops: {StyleGuideBaseURL: https://here}\n\
                    Acme/NoBad: {Enabled: true, Severity: error, StyleGuide: '#x'}\n\
                    Acme/Off: {Enabled: false}\n";
    let plugin = Plugin::new("rubocop-acme", "1.0", defaults)
        .cop(no_bad("Acme/NoBad"))
        .cop(no_bad("Acme/Off"));
    let linter = Native::with_plugins(vec![plugin]);
    let missing = "rubocop-acme: this program has Acme/Off, and the gem 2.0 doesn't";
    let class = "module RuboCop\n  module Cop\n    module Acme\n      class NAME < Base\n      \
                 end\n    end\n  end\nend\n";
    for (name, theirs, offense, warning) in [
        ("none", None, "E: [Correctable] Acme/NoBad", ""),
        ("unset", Some(""), "E: [Correctable] Acme/NoBad", missing),
        (
            "gem",
            Some("Acme/NoBad: {Enabled: true}\n"),
            "C: [Correctable] Acme/NoBad",
            missing,
        ),
        (
            "both",
            Some("Acme/NoBad: {Enabled: false}\nAcme/Off: {Enabled: true, Severity: fatal}\n"),
            "F: [Correctable] Acme/Off",
            "",
        ),
    ] {
        let mut files = vec![
            (".rubocop.yml", "plugins: rubocop-acme\n".to_string()),
            ("a.rb", "bad\n".into()),
        ];
        if let Some(yaml) = theirs {
            let spec = "s.metadata = { 'default_lint_roller_plugin' => 'Acme::Plugin' }\n";
            files.push(("home/specifications/rubocop-acme-2.0.gemspec", spec.into()));
            for cop in ["NoBad", "RubyOnly"] {
                let path = match cop {
                    "NoBad" => "home/gems/rubocop-acme-2.0/lib/rubocop/cop/acme/no_bad.rb",
                    _ => "home/gems/rubocop-acme-2.0/lib/rubocop/cop/acme/ruby_only.rb",
                };
                files.push((path, class.replace("NAME", cop)));
            }
            if !yaml.is_empty() {
                let path = "home/gems/rubocop-acme-2.0/config/default.yml";
                files.push((path, yaml.into()));
            }
        }
        let project = Project::new(&format!("twins-{name}"), files);
        let vars = [("GEM_HOME".into(), format!("{}/home", project.root))];
        let (_, out, err) = project.run_with(vars, "-f e --no-fallback a.rb", "", &linter);
        let acme: Vec<&str> = out.lines().filter(|line| line.contains("Acme/")).collect();
        let offense = format!("@/a.rb:1:1: {offense}: Use `good`.");
        assert_eq!(acme, [offense], "{name}: {err}");
        assert_eq!(warning.is_empty(), !err.contains(missing), "{name}: {err}");
        // A cop that only Ruby has is missed.
        assert_eq!(theirs.is_some(), err.contains("RubyOnly"), "{name}: {err}");
    }
}

#[test]
fn a_command_that_rubocop_would_run_without_cops_of_ours_is_refused() {
    let defaults = "Acme/NoBad: {Enabled: true}\nAcme/Off: {Enabled: false}\n";
    let plugin = Plugin::new("rubocop-acme", "1.0", defaults)
        .cop(no_bad("Acme/NoBad"))
        .cop(no_bad("Acme/Off"))
        .cop(no_bad("Style/Send"));
    let linter = Native::with_plugins(vec![plugin]);
    let ruby = "module RuboCop\n  module Cop\n    module Acme\n      class NoBad < Base\n      \
                end\n    end\n  end\nend\n";
    let (on, off) = ("Acme/NoBad", "Acme/NoBad: {Enabled: false}");
    for (name, config, args, lost) in [
        ("on", "", "-a --disable-uncorrectable", on),
        ("diff", "", "--diff", on),
        ("unread", "<%= 1 %>", "", "Acme/NoBad, Acme/Off"),
        ("nested", off, "--diff", on),
        ("off", off, "--diff a.rb", ""),
        (
            "excluded",
            "Acme/NoBad: {Exclude: [a.rb]}",
            "--diff a.rb",
            "",
        ),
        ("other", "", "--diff --only Style/Send", ""),
        ("layout", "", "-x --diff", ""),
        ("in-ruby", "require: ./no_bad.rb", "--diff", ""),
        ("listing", "require: ./other.rb", "-L", ""),
        ("format", "", "-f junit", on),
        ("format-off", off, "-f junit a.rb", ""),
        ("formatter", off, "-f simple -f My::Formatter a.rb", ""),
        ("server", "", "--server-status", ""),
    ] {
        let files = [
            (".rubocop.yml", config),
            ("a.rb", "bad\n"),
            ("sub/.rubocop.yml", "Acme/NoBad: {Enabled: true}\n"),
            ("sub/b.rb", "bad\n"),
            ("no_bad.rb", ruby),
            ("other.rb", ""),
            (
                "bin/rubocop",
                include_str!("../../tests/fallback/rubocop.sh"),
            ),
        ];
        let project = Project::new(
            &format!("lost-{name}"),
            files.map(|(path, text)| (path, text.into())),
        );
        let rubocop = format!("sh {}/bin/rubocop", project.root);
        let vars = || [("RUSTYCOP_RUBOCOP".into(), rubocop.clone())];
        let (status, _, err) = project.run_with(vars(), args, "", &linter);
        let has_run = std::path::Path::new(&format!("{}/bin/log", project.root)).exists();
        let is_refused = !lost.is_empty();
        assert_eq!(has_run, !is_refused, "{name}: {err}");
        assert_eq!(status, if is_refused { 2 } else { 7 }, "{name}: {err}");
        assert!(
            !is_refused || err.contains(&format!(": {lost}.\n")),
            "{name}: {err}"
        );
    }
}

#[test]
fn a_file_is_corrected_once_it_is_known_to_be_ours_alone() {
    let config = "AllCops: {DisabledByDefault: true, SuggestExtensions: false}\n\
                  Style/StringLiterals: {Enabled: true}\nLayout/ExtraSpacing: {Enabled: true}\n\
                  Style/Semicolon: {Enabled: true}\n";
    let linter = Native::with_plugins(Vec::new());
    let code = "x =  \"a\"\n";
    let files = [
        (".rubocop.yml", config),
        ("a.rb", code),
        ("b.rb", "y = 1\n"),
    ];
    let project = Project::new("corrects", files.map(|(path, text)| (path, text.into())));
    let (status, out, err) = project.run("-a -f clang", "", &linter);
    let expected = "a.rb:1:4: C: [Corrected] Layout/ExtraSpacing: Unnecessary spacing detected.\n\
                    x =  \"a\"\n   ^\n\
                    a.rb:1:6: C: [Corrected] Style/StringLiterals: Prefer single-quoted strings when \
                    you don't need string interpolation or special symbols.\nx =  \"a\"\n     ^^^\n\n\
                    2 files inspected, 2 offenses detected, 2 offenses corrected\n";
    assert_eq!((status, &*out, &*err), (0, expected, ""));
    let read = |path| std::fs::read_to_string(format!("{}/{path}", project.root)).unwrap();
    assert_eq!(read("a.rb"), "x = 'a'\n");
    assert_eq!(read("b.rb"), "y = 1\n");

    let (status, out, _) = project.run("-a -f quiet --stdin a.rb", code, &linter);
    assert_eq!(status, 0);
    assert!(
        out.ends_with("2 offenses corrected\n====================\nx = 'a'\n"),
        "{out}"
    );

    // Left as it was, and said so.
    let code = "# rubocop:enable Style/Alias\nx = \"a\"\n";
    std::fs::write(format!("{}/a.rb", project.root), code).unwrap();
    let (status, _, err) = project.run("-a --no-fallback a.rb", "", &linter);
    assert_eq!((status, &*read("a.rb")), (1, code));
    let why = "1 file not corrected, or not entirely:\n  a.rb: a directive switches cops on\n";
    assert!(err.contains(why), "{err}");
}

/// Expected is what RuboCop makes of it.
#[test]
fn redundant_directives_go_once_all_else_is_corrected() {
    let config = "AllCops: {DisabledByDefault: true, SuggestExtensions: false}\n\
                  Layout/SpaceInsideParens: {Enabled: true}\nStyle/StringLiterals: {Enabled: true}\n\
                  Lint/RedundantCopDisableDirective: {Enabled: true}\n\
                  Lint/RedundantCopEnableDirective: {Enabled: true}\n";
    let code = "x = (\"a\" ) # rubocop:disable Style/StringLiterals, Style/Alias -- why\n\n\
                # rubocop:disable Style/StringLiterals\ny = 1\n# rubocop:enable Style/StringLiterals\n";
    let files = [(".rubocop.yml", config), ("a.rb", code)];
    let project = Project::new("redundant", files.map(|(path, text)| (path, text.into())));
    let linter = Native::with_plugins(Vec::new());
    let (status, out, err) = project.run("-a -f emacs", "", &linter);
    assert_eq!((status, &*err), (0, ""));
    let found: Vec<&str> = out
        .lines()
        .map(|line| line.split_once("a.rb:").unwrap().1)
        .collect();
    let redundant = "W: [Corrected] Lint/RedundantCopDisableDirective: Unnecessary disabling of";
    let expected = [
        "1:9: C: [Corrected] Layout/SpaceInsideParens: Space inside parentheses detected.",
        &format!("1:51: {redundant} `Style/Alias`."),
        &format!("3:1: {redundant} `Style/StringLiterals`."),
        "4:18: W: [Corrected] Lint/RedundantCopEnableDirective: Unnecessary enabling of \
         Style/StringLiterals.",
    ];
    assert_eq!(found, expected);
    let left = std::fs::read_to_string(format!("{}/a.rb", project.root)).unwrap();
    let corrected = "x = (\"a\") # rubocop:disable Style/StringLiterals, -- why\n\ny = 1\n";
    assert_eq!(left, corrected);
}

#[test]
fn a_cop_that_only_a_directive_switches_on_is_not_forgotten() {
    let config = "AllCops: {DisabledByDefault: true, SuggestExtensions: false}\n\
                  Lint/Debugger: {Enabled: true}\nStyle/Dir: {Enabled: false, Exclude: [a.rb]}\n";
    // Ours, theirs, and one that is off for the file.
    let linter = Native::new(
        crate::cops::all()
            .into_iter()
            .filter(|cop| !["Style/Not", "Style/Dir"].contains(&&*cop.name)),
    );
    let code =
        "# rubocop:enable Style/Not, Style/Dir, Lint/Debugger, Style/Nonsense\nx = (not b)\n";
    let files = [
        (".rubocop.yml", config),
        ("a.rb", code),
        ("b.rb", "x = 1\n"),
    ];
    let project = Project::new("switched-on", files.map(|(path, text)| (path, text.into())));
    let (status, _, err) = project.run("--no-fallback", "", &linter);
    assert_eq!(status, 0);
    let note = "1 file was not checked by Style/Not, which needs RuboCop there:\n  \
                a.rb: a directive switches it on\n";
    assert!(err.contains(note), "{err}");

    let no_rubocop = [("RUSTYCOP_RUBOCOP".into(), "./gone".into())];
    let (status, _, err) = project.run_with(no_rubocop, "", "", &linter);
    assert_eq!(status, 2, "{err}");
    assert!(err.contains("Style/Not needs RuboCop for a.rb"), "{err}");
    let (status, _, err) = project.run("b.rb", "", &linter);
    assert_eq!((status, &*err), (0, ""));
}

/// Expected is what RuboCop says of it.
#[test]
fn a_directive_for_an_offense_that_is_dropped_is_redundant() {
    let config = "AllCops: {DisabledByDefault: true, SuggestExtensions: false}\n\
                  Style/RescueModifier: {Enabled: true}\n\
                  Lint/RedundantCopDisableDirective: {Enabled: true}\n";
    let code = "a rescue 1 rescue\\\n2 # rubocop:disable Style/RescueModifier\n";
    let files = [(".rubocop.yml", config), ("a.rb", code)];
    let project = Project::new(
        "same-offense",
        files.map(|(path, text)| (path, text.into())),
    );
    let linter = Native::with_plugins(Vec::new());
    let (_, out, _) = project.run("-f e", "", &linter);
    let places: Vec<&str> = out
        .lines()
        .map(|line| line.split_once("a.rb:").unwrap().1)
        .collect();
    let expected = [
        "1:1: C: [Correctable] Style/RescueModifier: Avoid using `rescue` in its modifier form.",
        "2:3: W: [Correctable] Lint/RedundantCopDisableDirective: Unnecessary disabling of \
         `Style/RescueModifier`.",
    ];
    assert_eq!(places, expected);
}

#[test]
fn directives_don_t_count_in_a_file_that_doesn_t_parse() {
    let config = "AllCops: {SuggestExtensions: false, TargetRubyVersion: 3.4}\n";
    let code = "# rubocop:disable Metrics/AbcSize, Lint/Syntax\nx = (1\n";
    let files = [(".rubocop.yml", config), ("a.rb", code)];
    let project = Project::new("broken", files.map(|(path, text)| (path, text.into())));
    let linter = Native::with_plugins(Vec::new());
    let (status, out, _) = project.run("--no-fallback -f emacs", "", &linter);
    assert_eq!(status, 1);
    assert!(
        !out.is_empty() && out.lines().all(|line| line.contains(" F: Lint/Syntax: ")),
        "{out}"
    );
}

#[test]
fn the_project_s_code_may_define_only_what_it_names() {
    let linter = Native::with_plugins(Vec::new());
    let code = |name: &str| format!("begin\n  a\nrescue StandardError, {name}::Error\n  b\nend\n");
    let handed_over = |required: &str, name: &str| {
        let config = "{require: ./cop.rb, AllCops: {SuggestExtensions: false}}\n";
        let files = [
            (".rubocop.yml", config.into()),
            ("cop.rb", required.to_string()),
            ("other.rb", "class Found; end\n".into()),
            ("a.rb", code(name)),
        ];
        let project = Project::new("constants", files);
        let args = "--no-fallback --only Lint/ShadowedException a.rb";
        let (_, _, err) = project.run(args, "", &linter);
        err.contains("not checked by Lint/ShadowedException")
    };
    let cop = "module RuboCop\n  # load Lost\n  class Mine; end\nend\n";
    assert!(!handed_over(cop, "Lost"));
    assert!(handed_over(cop, "Mine"));
    assert!(handed_over("require_relative 'other'\n", "Found"));
    assert!(!handed_over("require_relative 'other'\n", "Lost"));
    for dynamic in [
        "require 'x'",
        "Object.const_set(a, b)",
        "x.send(a)",
        "require_relative a",
    ] {
        assert!(handed_over(dynamic, "Lost"), "{dynamic}");
    }
}

/// A cop that can't even be made, so that a file where a directive switches it on
/// ends in a panic that no cop's callback is to blame for.
fn unmade() -> CopDef {
    CopDef {
        new: Arc::new(|_| panic!("a bug\nof ours")),
        ..no_bad("Style/Not")
    }
}

#[test]
fn a_panic_that_rubocop_makes_up_for_is_told_once() {
    let env = Env {
        cwd: "/project".into(),
        ..Env::default()
    };
    let panicked = ["/project/a.rb", "/project/b.rb"];
    let summary = Summary {
        panicked: panicked
            .map(|path| (path.into(), "RustyCop panicked: a bug (src/x.rs:1)".into()))
            .into(),
        ..Summary::default()
    };
    let told = |tells| {
        let mut err = Vec::new();
        super::notices::fallback(&summary, &env, &[], tells, false, &mut err).unwrap();
        String::from_utf8(err).unwrap()
    };
    let line = "rustycop: 2 files went to RuboCop because of a bug in RustyCop. In a.rb: RustyCop \
                panicked: a bug (src/x.rs:1)\nPlease report it to https://";
    assert!(told(true).starts_with(line), "{}", told(true));
    assert_eq!(told(false), "");
}

#[test]
fn a_panic_costs_one_file_and_is_told() {
    let config = "AllCops: {DisabledByDefault: true, SuggestExtensions: false}\n\
                  Style/Send: {Enabled: true}\n";
    let unlucky = "# rubocop:enable Style/Not\nbad\n";
    let files = [
        (".rubocop.yml", config),
        ("a.rb", "bad\n"),
        ("b.rb", unlucky),
        ("c.rb", "bad\n"),
    ];
    let project = Project::new("panic", files.map(|(path, text)| (path, text.into())));
    let linter = Native::new([no_bad("Style/Send"), unmade()]);
    let told = "1 file could not be inspected without RuboCop:\n  \
                b.rb: RustyCop panicked: a bug of ours (src/cli/tests.rs:";
    let read = |path: &str| std::fs::read_to_string(format!("{}/{path}", project.root)).unwrap();

    let (status, out, err) = project.run("--no-fallback -f e", "", &linter);
    let paths: Vec<&str> = out.lines().map(|line| &line[..6]).collect();
    assert_eq!(
        (status, &paths[..]),
        (1, &["@/a.rb", "@/c.rb"][..]),
        "{err}"
    );
    assert!(err.contains(told) && err.contains("/issues"), "{err}");

    let (status, out, err) = project.run("--no-fallback -s b.rb", unlucky, &linter);
    assert!(out.contains("no offenses"), "{out}");
    assert!(status == 1 && err.contains(told), "{err}");

    let (status, _, err) = project.run("--no-fallback --auto-gen-config", "", &linter);
    assert!(
        status != 0 && err.contains("b.rb: RustyCop panicked"),
        "{err}"
    );

    let no_rubocop = [("RUSTYCOP_RUBOCOP".into(), "./gone".into())];
    let (status, _, err) = project.run_with(no_rubocop, "", "", &linter);
    assert_eq!(status, 2, "{err}");
    assert!(err.contains("only RuboCop can read b.rb"), "{err}");

    let (status, _, err) = project.run("--no-fallback -a", "", &linter);
    assert!(status == 1 && err.contains(told), "{err}");
    let texts = ["a.rb", "b.rb", "c.rb"].map(read);
    assert_eq!(texts, ["good\n", unlucky, "good\n"]);
}

/// Reports one offense in each file, at a place that isn't there in the second.
struct Misplaced;

impl Linter for Misplaced {
    fn has(&self, _cop: &str) -> bool {
        true
    }

    fn lint(
        &self,
        targets: &[Target],
        _request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String> {
        let listed = load("{cop: Style/Send, message: No., severity: warning, at: [0, 1]}");
        let source = Source::new("a.rb", "x\n".into()).unwrap();
        for index in 0..targets.len() {
            let mut offense = offense(&source, &listed);
            if index == 1 {
                offense.at.start_column = 0;
                offense.at.begin_pos = 9;
            }
            let report = FileReport {
                offenses: vec![offense],
                text: "x\n".into(),
                ..FileReport::default()
            };
            if each(index, report).is_break() {
                break;
            }
        }
        Ok(())
    }
}

#[test]
fn a_file_that_cannot_be_printed_leaves_the_others() {
    let files = ["a.rb", "b.rb", "c.rb"].map(|path| (path, "x\n".to_string()));
    let project = Project::new("unprintable", files);
    for format in ["progress", "clang", "json"] {
        let (status, out, err) = project.run(&format!("-f {format}"), "", &Misplaced);
        assert!(out.contains("a.rb") && out.contains("c.rb"), "{out}");
        assert!(!out.contains("b.rb"), "{out}");
        let error = "An error occurred while RustyCop was reporting @/b.rb.\n";
        assert!(status == 1 && err.contains(error), "{err}");
        if format == "json" {
            serde_json::from_str::<serde_json::Value>(&out).unwrap();
        }
    }
}

#[test]
fn a_panic_over_directives_is_an_error_of_their_cop() {
    let code = "x = 1 # rubocop:disable Style/Send\n";
    let config = "AllCops: {DisabledByDefault: true}\nStyle/Send: {Enabled: true}\n\
                  Lint/RedundantCopDisableDirective: {Enabled: true}\n";
    let config = crate::config::Config::of_plugin(
        Plugin::new("rubocop-none", "1.0", "Acme/None: {Enabled: false}").config(),
        config,
    );
    let selection = crate::config::Selection::default();
    let cops = crate::config::CopSet::new(config.unwrap(), &selection);
    let target = Target {
        path: "/a.rb".into(),
        cops: Arc::new(cops.unwrap()),
        text: Some(code.into()),
    };
    let request = Request {
        check_directives: true,
        ..Request::default()
    };
    let linter = native("Style/Send");
    let lint = linter.lint(&[target], &request, &mut |_, mut report| {
        report.judge_directives(&|_| panic!("a bug"), false);
        let error = "An error occurred while Lint/RedundantCopDisableDirective cop was \
                     inspecting /a.rb.\nRustyCop panicked: a bug (src/cli/tests.rs:";
        assert!(report.errors[0].starts_with(error), "{:?}", report.errors);
        ControlFlow::Continue(())
    });
    lint.unwrap();
}
