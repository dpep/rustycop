//! The hook that Claude Code calls after an edit, as Claude Code calls it.

use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CONFIG: &str = "\
AllCops: {TargetRubyVersion: 3.4, DisabledByDefault: true, UseCache: false, Exclude: [vendor/**/*]}
Naming/MethodName: {Enabled: true}
Metrics/MethodLength: {Enabled: true, Max: 1}
Style/StringLiterals: {Enabled: true}
Lint/UselessAssignment: {Enabled: true}
";

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let root = Path::new("/tmp").join(format!("rustycop-cc-{}-{name}", std::process::id()));
        std::fs::create_dir_all(root.join("vendor")).unwrap();
        let project = Self(std::fs::canonicalize(root).unwrap());
        std::fs::write(project.0.join(".rubocop.yml"), CONFIG).unwrap();
        project
    }

    fn hook(&self, event: &str) -> (Option<i32>, String, String) {
        let mut hook = Command::new(env!("CARGO_BIN_EXE_rustycop"))
            .arg("--claude-hook")
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", "/bin:/usr/bin")
            .env("CLAUDE_PROJECT_DIR", &self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(event.as_bytes()).unwrap();
        drop(stdin);
        let output = hook.wait_with_output().unwrap();
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (
            output.status.code(),
            text(output.stdout),
            text(output.stderr),
        )
    }

    /// What Claude hears of a file that it has edited, or created if there is no `before`.
    fn edit(&self, file: &str, before: Option<&str>, after: &str) -> String {
        let path = self.0.join(file);
        std::fs::write(&path, after).unwrap();
        let event = json!({
            "hook_event_name": "PostToolUse",
            "tool_name": if before.is_some() { "Edit" } else { "Write" },
            "tool_input": {"file_path": path},
            "tool_response": {"originalFile": before},
        });
        let (status, out, err) = self.hook(&event.to_string());
        assert_eq!((status, err.as_str()), (Some(0), ""));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), after);
        if out.is_empty() {
            return out;
        }
        let out: Value = serde_json::from_str(&out).unwrap();
        let out = &out["hookSpecificOutput"];
        assert_eq!(out["hookEventName"], "PostToolUse");
        out["additionalContext"].as_str().unwrap().into()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn claude_hears_of_what_its_edit_brought_in() {
    let project = Project::new("fresh");
    let before = "def oldName = 1\n\ndef long\n  a\n  b\nend\n";
    // The method moves and gets longer, which makes it no new offense.
    let after = format!(
        "def newName = \"x\"\n{}",
        before.replace("  b\n", "  b\n  c\n")
    );
    assert_eq!(
        project.edit("a.rb", Some(before), &after),
        "RuboCop offenses that this edit brought into a.rb:\n  \
         line 1: Naming/MethodName: Use snake_case for method names.\n  \
         `rustycop -a a.rb` can correct these when the edits are done: Style/StringLiterals (1)"
    );
    // All of a new file is new.
    let text = project.edit("b.rb", None, before);
    assert!(text.contains("line 1: Naming/MethodName"), "{text}");
    assert!(text.contains("line 3: Metrics/MethodLength"), "{text}");
}

#[test]
fn a_long_list_is_cut() {
    let project = Project::new("long");
    let methods: String = (0..25).map(|i| format!("def badName{i} = 1\n")).collect();
    let text = project.edit("a.rb", None, &methods);
    assert_eq!(text.matches("Naming/MethodName").count(), 10);
    assert!(text.ends_with("\n  and 15 more"), "{text}");
}

#[test]
fn code_in_the_making_gets_a_word_on_syntax_only() {
    let project = Project::new("half");
    assert_eq!(
        project.edit("a.rb", Some(""), "def a\n  found = 1\nend\n"),
        ""
    );
    let text = project.edit("a.rb", Some(""), "def badName\n  found = 1\n");
    assert!(
        text.contains("Lint/Syntax") && !text.contains("Naming"),
        "{text}"
    );
}

#[test]
fn there_is_silence_without_something_to_say() {
    let project = Project::new("silence");
    let bad = "def badName = 1\n";
    assert_eq!(
        project.edit("a.rb", Some(bad), &format!("{bad}\nfoo\n")),
        ""
    );
    assert_eq!(project.edit("vendor/a.rb", None, bad), "");
    assert_eq!(project.edit("notes.md", None, bad), "");
    std::fs::remove_file(project.0.join(".rubocop.yml")).unwrap();
    assert_eq!(project.edit("a.rb", None, bad), "");
    let silent = (Some(0), String::new(), String::new());
    assert_eq!(project.hook(r#"{"hook_event_name": "Stop"}"#), silent);
}

/// The options there are for `rubocop`, above all those that change files.
#[test]
fn options_of_the_project_change_no_file() {
    let project = Project::new("options");
    std::fs::write(project.0.join(".rubocop"), "-A -f json --out report.json\n").unwrap();
    let text = project.edit("a.rb", None, "a = \"x\"\np a\n");
    assert!(text.contains("Style/StringLiterals (1)"), "{text}");
    assert!(!project.0.join("report.json").exists());
}

/// Claude Code would take an exit status of 2 for a message to Claude.
#[test]
fn trouble_is_for_the_user() {
    let project = Project::new("trouble");
    let (status, out, err) = project.hook("");
    assert_eq!((status, out.as_str()), (Some(1), ""));
    assert!(err.contains("docs/claude-code.md"), "{err}");

    std::fs::write(project.0.join(".rubocop.yml"), "AllCops: [\n").unwrap();
    std::fs::write(project.0.join("a.rb"), "").unwrap();
    let event = json!({
        "hook_event_name": "PostToolUse",
        "tool_input": {"file_path": project.0.join("a.rb")},
    });
    let (status, out, err) = project.hook(&event.to_string());
    assert_eq!((status, out.as_str()), (Some(1), ""));
    assert!(err.starts_with("rustycop: no feedback on edits: "), "{err}");
}
