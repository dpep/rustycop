//! `--verify`, with a script in place of RuboCop that says what a file has.

use serde_json::{Value as Json, json};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const CONFIG: &str = "\
AllCops: {DisabledByDefault: true, SuggestExtensions: false}
Style/AndOr: {Enabled: true, EnforcedStyle: always}
Style/Not: {Enabled: true}
Lint/EmptyEnsure: {Enabled: true}
";

const RUBOCOP: &str = r#"#!/bin/sh
echo "$@" >> "${0%/*}/log"
[ -e "${0%/*}/touch" ] && { sleep 0.02; echo '# More.' >> secret_file.rb; }
if [ -e "${0%/*}/old" ]; then
  case "$*" in *display-suppressed*) echo "invalid option: --display-suppressed" >&2; exit 2 ;; esac
fi
while [ $# -gt 0 ]; do [ "$1" = --out ] && out=$2; shift; done
cat "${0%/*}/stderr" >&2
cp "${0%/*}/report" "$out"
exit "$(cat "${0%/*}/code")"
"#;

struct Project {
    root: PathBuf,
}

impl Project {
    /// Its RuboCop says what we say.
    fn new(name: &str) -> Self {
        let root = PathBuf::from(format!("/tmp/rustycop-v-{}-{name}", std::process::id()));
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        let project = Self { root };
        project.write(".rubocop.yml", CONFIG);
        project.write(
            "secret_file.rb",
            "a = not(secret)\nb = not(c) # rubocop:disable Style/Not\n",
        );
        let (code, report) = project.run(&["-f", "json", "--display-suppressed"]);
        assert_eq!(code, 1, "{report}");
        project.write("bin/report", &report);
        project.write("bin/code", "1");
        project.write("bin/stderr", "");
        project.write("bin/rubocop", RUBOCOP);
        let program = project.root.join("bin/rubocop");
        std::fs::set_permissions(program, PermissionsExt::from_mode(0o755)).unwrap();
        project
    }

    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.root.join(path), text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    /// Exit status and stdout.
    fn run(&self, args: &[&str]) -> (i32, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_rustycop"))
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", format!("{}/bin:/bin:/usr/bin", self.root.display()))
            .env("TMPDIR", self.root.join("bin"))
            .env("RUBOCOP_CACHE_ROOT", self.root.join("bin/cache"))
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        (output.status.code().unwrap(), text)
    }

    fn change_report(&self, change: impl Fn(&mut Vec<Json>)) {
        let mut report: Json = serde_json::from_str(&self.read("bin/report")).unwrap();
        change(report["files"][0]["offenses"].as_array_mut().unwrap());
        self.write("bin/report", &report.to_string());
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_same_says_what_it_did_not_prove_and_leaves_no_file() {
    let project = Project::new("same");
    let (code, out) = project.run(&["--verify", "--verify-names"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("The same as RuboCop.\n"), "{out}");
    assert!(out.contains("1 file, 2 offenses (1 disabled by directives), exit code 1"));
    assert!(out.contains("Not proven: 3 of 4 cops"), "{out}");
    assert!(out.contains("\n  Lint/EmptyEnsure\n"), "{out}");
    let log = project.read("bin/log");
    assert!(log.starts_with("--cache false --no-server"), "{log}");
    assert_eq!(log.lines().count(), 1);
    let files = std::fs::read_dir(&project.root).unwrap();
    assert_eq!(files.count(), 3);
}

#[test]
fn a_rubocop_that_cannot_list_suppressed_offenses_is_compared_on_the_others() {
    let project = Project::new("old");
    project.write("bin/old", "");
    project.change_report(|offenses| offenses.retain(|offense| offense["suppressed"] != true));
    let (code, out) = project.run(&["--verify"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("that directives disable: not compared"),
        "{out}"
    );
}

#[test]
fn a_difference_is_shown_with_commands_and_reported_without_the_project() {
    let project = Project::new("different");
    project.change_report(|offenses| {
        offenses[0]["message"] = json!("Another secret.");
        offenses.retain(|offense| offense["suppressed"] != true);
        let mut house = offenses[0].clone();
        house["cop_name"] = json!("Secret/Cop");
        offenses.push(house);
    });
    let (code, out) = project.run(&["--verify", "--verify-report", "out.json", "secret_file.rb"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("3 differences from RuboCop.\n"), "{out}");
    for text in [
        "secret_file.rb:1:5: Style/Not: another message\n  RuboCop:  \"Another secret.\"\n",
        "secret_file.rb:2:5: Style/Not: only RustyCop reports it, and a directive disables it\n",
        "secret_file.rb:1:5: Secret/Cop: only RuboCop reports it\n  Another secret.\n",
        "  rustycop --only Style/Not secret_file.rb --cache false\n",
        "  RUSTYCOP_TAKEOVER=off rubocop --only Style/Not secret_file.rb --cache false\n",
    ] {
        assert!(out.contains(text), "{text}\n{out}");
    }
    let report = project.read("out.json");
    assert!(!report.to_lowercase().contains("secret"), "{report}");
    let report: Json = serde_json::from_str(&report).unwrap();
    let all = report["runs"][1]["differences"].as_array().unwrap();
    let cops: Vec<&Json> = all.iter().map(|difference| &difference["cop"]).collect();
    assert_eq!(cops, ["Style/Not", "custom-1", "Style/Not"]);
    assert_eq!(all[0]["fields"], json!(["message"]));
}

#[test]
fn what_cannot_be_compared_is_never_the_same() {
    let project = Project::new("unclear");
    let unclear = |args: &[&str], why: &str| {
        let (code, out) = project.run(&[&["--verify"], args].concat());
        assert_eq!(code, 2, "{out}");
        assert!(out.starts_with("Couldn't compare"), "{out}");
        assert!(out.contains(why), "{out}");
    };
    for (args, why) in [
        (&["-a"][..], "--autocorrect changes files"),
        (&["-f", "json", "-o", "x.json"], "--out writes a file"),
        (&["--stdin", "a.rb"], "--stdin"),
        (
            &["--debug"],
            "`--debug` leaves the whole command to RuboCop",
        ),
    ] {
        unclear(args, why);
    }
    assert!(!project.root.join("bin/log").exists(), "nothing was run");

    project.write(
        "bin/stderr",
        "An error occurred while Style/Not cop was inspecting secret_file.rb:1:0.\n",
    );
    assert_eq!(project.run(&["--verify"]).0, 1, "only RuboCop's cop failed");
    project.write("bin/stderr", "cannot load such file -- acme\n");
    project.write("bin/code", "2");
    unclear(&[], "cannot load such file -- acme");
    project.write("bin/code", "1");
    project.write("bin/touch", "");
    unclear(&[], "secret_file.rb changed meanwhile");
}
