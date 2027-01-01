//! Whole runs: compared with RuboCop's output for the same offenses (see
//! `tests/cli/record.rb`), and with a real cop from the config to the exit code.

use super::lint::{FileReport, Linter, Native, Offense, Request, Target};
use super::{Io, run};
use crate::config::{Env, Map, Value, without_pointers, yaml};
use crate::cop::{Cop, CopDef, CopMeta, Cx, Interests, Plugin, Severity};
use crate::engine::{Correction, Edit, Location};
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
        let args = super::args::shell_split(args).ok().unwrap();
        let env = Env {
            cwd: self.root.clone(),
            ..Env::default()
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
    assert_eq!(
        out, "@/a.rb:1:1: E: [Correctable] House/NoBad: Use `good`.\n",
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
        "\n1 cop was not run, because rustycop lacks them:\n  Style: Copyright\n"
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

    let (status, out, err) = project.run("-f quiet --only Style/Send koi8.rb", "", &linter);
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
