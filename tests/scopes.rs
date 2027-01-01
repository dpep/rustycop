//! Our scopes against what RuboCop's `VariableForce` finds, for the snippets in
//! `tests/scopes`. `script/scopes/record.sh` writes the `.scopes` files;
//! `script/scopes/compare.sh` compares whole projects.

use rustycop::dev::{Ast, RubyVersion, Source, dump_scopes};
use std::path::Path;

#[test]
fn scopes_match_rubocop() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scopes");
    let mut wrong = Vec::new();
    let mut ast = Ast::default();
    let mut seen = 0;
    for entry in dir.read_dir().unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "rb") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let source = Source::new(name, std::fs::read(&path).unwrap()).unwrap();
        ast.parse(source, RubyVersion(4, 0), false).unwrap();
        let ours = dump_scopes(&ast);
        let theirs = std::fs::read_to_string(path.with_extension("scopes")).unwrap();
        for (i, (ours, theirs)) in ours.lines().zip(theirs.lines()).enumerate() {
            if ours != theirs {
                let line = i + 1;
                wrong.push(format!(
                    "{name}:{line}\n  ours    {ours}\n  RuboCop {theirs}"
                ));
            }
        }
        assert_eq!(ours.lines().count(), theirs.lines().count(), "{name}");
        seen += 1;
    }
    assert!(seen > 5);
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Every level of nesting calls the walk again, so the deepest tree we accept must fit
/// a test thread's stack.
#[test]
fn deep_nesting_fits_the_stack() {
    let mut ast = Ast::default();
    let shapes = [
        ("foo { a = ", "1", " }"),
        ("a = ", "1", ""),
        ("begin; ", "a", "; rescue; retry; end"),
        ("while a; ", "a = 1", "; end"),
        ("foo(", "a = 1", ")"),
    ];
    for (open, middle, close) in shapes {
        let accepted = |n: &usize| {
            let code = [&open.repeat(*n), middle, &close.repeat(*n)].concat();
            let source = Source::new("t.rb", code.into_bytes()).unwrap();
            ast.parse(source, RubyVersion(4, 0), false).is_ok()
        };
        // The limit is lower without optimizations.
        let too_deep = if cfg!(debug_assertions) { 600 } else { 1_200 };
        let deepest = (1..=too_deep).rev().step_by(10).find(accepted);
        assert!(deepest.is_some_and(|n| n < too_deep), "{open}");
        assert!(dump_scopes(&ast).starts_with("scope "), "{open}");
    }
}
