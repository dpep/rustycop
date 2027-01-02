//! What only the real program shows: streams, arguments and child processes.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// An empty project whose `rubocop` prints its arguments and exits with 7.
fn project(name: &str) -> PathBuf {
    let root = Path::new("/tmp").join(format!("rustycop-bin-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let fake = root.join("rubocop");
    std::fs::write(&fake, "#!/bin/sh\necho \"args: $*\"\nexit 7\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(root.join(".rubocop.yml"), "AllCops: {NewCops: disable}\n").unwrap();
    root
}

fn rustycop(root: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rustycop"))
        .args(args)
        .current_dir(root)
        .env_clear()
        .env("PATH", format!("{}:/bin:/usr/bin", root.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The program may not read it.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn rubocop_runs_what_rustycop_lacks() {
    let root = project("delegate");
    std::fs::write(root.join(".rubocop"), "--except Style").unwrap();
    let run = rustycop(&root, &["--diff", "--only", "A B", "x.rb"], "");
    assert_eq!(text(&run.stdout), "args: --diff --only A B x.rb\n");
    assert_eq!(
        text(&run.stderr),
        "rustycop: `--diff` needs RuboCop; running `rubocop`.\n"
    );
    assert_eq!(run.status.code(), Some(7));

    let run = rustycop(&root, &["--diff", "--no-fallback"], "");
    assert_eq!((run.status.code(), text(&run.stdout)), (Some(2), ""));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn stdin_is_linted_under_its_path() {
    let root = project("stdin");
    let args = [
        "--no-fallback",
        "--only",
        "Lint/Syntax",
        "-f",
        "emacs",
        "-s",
        "lib/a",
    ];
    let run = rustycop(&root, &args, "x = (\n");
    let out = text(&run.stdout);
    assert!(out.contains("/lib/a:1:6: F: Lint/Syntax: "), "{out}");
    assert_eq!((run.status.code(), text(&run.stderr)), (Some(1), ""));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_unknown_option_is_an_error() {
    let root = project("usage");
    let run = rustycop(&root, &["--nope"], "");
    assert_eq!((run.status.code(), text(&run.stdout)), (Some(2), ""));
    assert!(text(&run.stderr).contains("invalid option: --nope"));
    std::fs::remove_dir_all(root).unwrap();
}

/// Installing the gem builds the crate of the gem's version.
#[test]
fn the_gem_has_the_version_of_the_crate() {
    let ruby = include_str!("../lib/rustycop/version.rb");
    let version = format!("VERSION = \"{}\"\n", env!("CARGO_PKG_VERSION"));
    assert!(ruby.contains(&version), "{ruby}");
}
