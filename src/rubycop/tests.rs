//! The interpreter's pieces. What whole cops do is in `tests/rubycop.rs`.

use super::ir::{Call, Expr, Name, Place, Program};
use super::lower::named;
use super::run::Run;
use super::settings::Settings;
use super::state::FileState;
use super::value::Value;
use crate::config::{ConfigStore, Env, LoadOptions};
use crate::source::{Source, Span};
use crate::testing::lint;
use crate::tree::{Ast, Kind, Node, RubyVersion};
use std::collections::BTreeMap;
use std::fmt::Write;

/// As `script/rubycop/probe.rb` writes it. `None` for what it has no text for.
fn text(source: &Source, value: &Value<'_>) -> Option<String> {
    let range = |span: Span| {
        let (start, end) = (source.char_offset(span.start), source.char_offset(span.end));
        format!("[{start}-{end}]")
    };
    let list = |values: Vec<Value<'_>>| {
        let texts = values.iter().map(|value| text(source, value));
        Some(format!(
            "[{}]",
            texts.collect::<Option<Vec<_>>>()?.join(",")
        ))
    };
    Some(match value {
        Value::Nil => "nil".into(),
        Value::Bool(value) | Value::Truth(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Float(value) => format!("{value:?}"),
        Value::Sym(name) => format!(":{}", &**name),
        Value::Str(text) => format!("\"{}\"", &**text),
        Value::Node(node) => {
            let at = node.has_span().then(|| range(node.span()));
            format!("{}{}", node.kind().name(), at.as_deref().unwrap_or("nil"))
        }
        Value::Range(span) => range(*span),
        Value::Location(_) => "loc".into(),
        Value::Array(values) => list(values.to_vec())?,
        Value::Each(values) => format!("each{}", list(values.to_vec())?),
        _ => return None,
    })
}

fn call(name: Name) -> Call {
    Call {
        receiver: Expr::Nil,
        name,
        args: Vec::new(),
        keywords: Vec::new(),
        given: None,
        safe: false,
        at: Place { file: 0, line: 1 },
    }
}

/// What a cop gets from `node.a.b`, or `None` if that is left to Ruby.
fn answer(ast: &Ast, calls: &[Call], node: Node<'_>) -> Option<String> {
    let program = Program {
        files: vec!["cop.rb".into()],
        ..Program::default()
    };
    let settings = Settings::default();
    let run = Run::new(&program, &settings, Some(ast), None, FileState::default());
    let mut value = Value::Node(node);
    for call in calls {
        value = run.invoke(value, call, &[], &[], 0).ok()?;
    }
    text(ast.source(), &value)
}

fn hash(text: &str) -> u32 {
    let fold = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    text.bytes().fold(0xcbf2_9ce4_8422_2325, fold) as u32
}

/// Compares every answer with RuboCop's, and returns how many kinds of node each
/// method was left to Ruby for, though RuboCop has an answer.
fn probe(paths: &[String], recorded: &str) -> BTreeMap<String, Vec<&'static str>> {
    let files: Vec<Ast> = paths
        .iter()
        .map(|path| {
            let source = Source::new(path, std::fs::read(path).unwrap()).unwrap();
            let mut ast = Ast::default();
            ast.parse(source, RubyVersion(4, 0), false).unwrap();
            ast
        })
        .collect();
    let mut nodes: BTreeMap<&str, Vec<(&Ast, Node<'_>)>> = BTreeMap::new();
    for ast in &files {
        for node in ast.root().into_iter().flat_map(Node::each_node) {
            let list = nodes.entry(node.kind().name()).or_default();
            list.push((ast, node));
        }
    }
    let mut left = BTreeMap::new();
    let mut wrong = String::new();
    for line in recorded.lines() {
        let mut fields = line.split(' ');
        let name = fields.next().unwrap();
        let hashes: BTreeMap<&str, &str> =
            fields.map(|field| field.split_once(':').unwrap()).collect();
        let calls: Option<Vec<Call>> = name
            .split('.')
            .map(|name| Some(call(named(name, true)?)))
            .collect();
        let Some(calls) = calls else { continue };
        for (kind, nodes) in &nodes {
            let answers: Vec<Option<String>> = nodes
                .iter()
                .map(|(ast, node)| {
                    let answer = answer(ast, &calls, *node)?;
                    Some(match (&*answer, name.ends_with('?')) {
                        ("nil" | "false", true) => "no".into(),
                        (_, true) => "yes".into(),
                        _ => answer,
                    })
                })
                .collect();
            let is_left = answers.iter().any(Option::is_none);
            let texts: Vec<&str> = answers
                .iter()
                .map(|answer| answer.as_deref().unwrap_or("raises"))
                .collect();
            let expected = hashes.get(kind).copied();
            let actual = format!("{:08x}", hash(&texts.join("\n")));
            if texts.iter().all(|text| *text == "raises") && expected.is_none()
                || expected == Some(&actual)
            {
                continue;
            }
            if is_left {
                let kind = Kind::from_name(kind).unwrap().name();
                left.entry(name.to_owned())
                    .or_insert_with(Vec::new)
                    .push(kind);
            } else {
                writeln!(
                    wrong,
                    "{name} of {kind}: {}",
                    texts[..texts.len().min(6)].join(" ")
                )
                .unwrap();
            }
        }
    }
    assert!(wrong.is_empty(), "other answers than RuboCop's:\n{wrong}");
    left
}

#[test]
fn nodes_answer_as_rubocops_do() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/");
    let entries = std::fs::read_dir(format!("{dir}tree")).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path().to_str().unwrap().to_owned());
    let mut paths: Vec<String> = paths.filter(|path| path.ends_with(".rb")).collect();
    paths.sort();
    let recorded = std::fs::read_to_string(format!("{dir}rubycop/probe.txt")).unwrap();
    let left = probe(&paths, &recorded);
    let mut lines = String::new();
    for (method, mut kinds) in left {
        // The one without a `loc` stands in for all the others.
        kinds.retain(|kind| *kind != "const" || method.starts_with("loc."));
        if !kinds.is_empty() {
            writeln!(lines, "{method}: {}", kinds.join(" ")).unwrap();
        }
    }
    assert_eq!(lines, LEFT_TO_RUBY);
}

/// Where RuboCop has an answer for some node of a kind, and a cop that asks needs
/// Ruby. More is no mistake, but it makes cops slower.
const LEFT_TO_RUBY: &str = "\
body: case case_match ensure kwbegin
children: complex int rational str
conditions: and or
each_key: hash
each_pair: hash
each_value: array hash
loc.begin: and_asgn op_asgn or_asgn
loc.dot: and_asgn op_asgn or_asgn
loc.double_colon: and_asgn const op_asgn or_asgn
loc.end: and_asgn op_asgn or_asgn
loc.operator: const int
str_content: str
to_a: complex int rational str
value: complex dstr int rational str
values: masgn
";

/// The same on any files: `PROBE` names a list of them, and `RECORDED` what
/// `script/rubycop/probe.rb` says of them.
#[test]
#[ignore = "needs files and RuboCop's answers"]
fn nodes_of_other_files_answer_as_rubocops_do() {
    let read = |name: &str| std::fs::read_to_string(std::env::var(name).unwrap()).unwrap();
    let paths: Vec<String> = read("PROBE").lines().map(str::to_owned).collect();
    for (method, kinds) in probe(&paths, &read("RECORDED")) {
        println!("{method}: {}", kinds.join(" "));
    }
}

/// Settings from a todo file, the department and a config in a subdirectory,
/// Include and Exclude, and comments that disable. `script/rubycop/project.sh`
/// recorded what RuboCop makes of the same project.
#[test]
fn a_projects_settings_are_those_of_rubocop() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/rubycop/project");
    let read = |path: &str| std::fs::read_to_string(format!("{root}/{path}")).unwrap();
    let env = Env {
        cwd: root.into(),
        vars: BTreeMap::new(),
    };
    let mut configs = ConfigStore::new(env, LoadOptions::default(), None, false).unwrap();
    let files = ["cops/no_puts.rb", "cops/settings.rb"].map(|path| (path, read(path)));
    let files = files.each_ref().map(|(path, code)| (*path, &**code));
    let cops = super::read(&files, &[]);
    let expected: BTreeMap<String, Vec<(String, u32, String)>> =
        serde_json::from_str(include_str!("../../tests/rubycop/project.json")).unwrap();
    for (path, expected) in expected {
        let config = configs.for_file(&format!("{root}/{path}")).unwrap();
        let mut found = Vec::new();
        for cop in &cops {
            let def = cop.cop.as_ref().unwrap().def();
            let report = lint(
                &def,
                &config.cop(&cop.name),
                Some(&format!("{root}/{path}")),
                read(&path),
            );
            let report = report.unwrap();
            assert!(report.handed_over.is_empty(), "{:?}", report.handed_over);
            let seen = report
                .offenses
                .into_iter()
                .filter(|offense| !offense.suppressed);
            found.extend(seen.map(|o| (cop.name.clone(), o.at.start_line, o.message.to_string())));
        }
        assert_eq!(found, expected, "{path}");
    }
}
