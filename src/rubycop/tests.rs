//! The interpreter's pieces. What whole cops do is in `tests/rubycop.rs`.

use super::ir::{Call, Expr, Name, Place, Program};
use super::lower::named;
use super::run::{Run, Stop};
use super::settings::Settings;
use super::value::Value;
use super::{Loaded, read_loaded};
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
        text: "".into(),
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
    let run = Run::new(&program, &settings, Some(ast), None);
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
argument_list: itblock numblock
assignments: masgn mlhs
body: case case_match ensure kwbegin
children: complex int rational str
conditions: and or
each_key: hash
each_value: array hash
loc.begin: and_asgn op_asgn or_asgn
loc.dot: and_asgn op_asgn or_asgn
loc.double_colon: and_asgn const op_asgn or_asgn
loc.end: and_asgn op_asgn or_asgn
loc.operator: const int
str_content: str
to_a: complex int rational str
value: complex int rational str
values: masgn
variable: for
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

struct Asker<'r> {
    run: Run<'r, 'r, 'r>,
    calls: &'r BTreeMap<&'static str, Call>,
}

impl<'r> Asker<'r> {
    fn ask(&self, of: &Value<'r>, name: &str, args: &[Value<'r>]) -> Result<Value<'r>, String> {
        let answer = self.run.invoke(of.clone(), &self.calls[name], args, &[], 0);
        answer.map_err(|stop| match stop {
            Stop::Escape(refusal) => refusal.what,
            _ => unreachable!("no method jumps"),
        })
    }

    fn list(&self, of: &Value<'r>, name: &str, args: &[Value<'r>]) -> Result<Vec<u32>, String> {
        let Value::Array(list) = self.ask(of, name, args)? else {
            panic!("`{name}` is a list");
        };
        let place = |value: &Value<'r>| match value {
            Value::Token(place) => *place,
            Value::Comment(comment) => self.run.char_at(comment.span.start),
            other => panic!("{} in `{name}`", other.class_name()),
        };
        Ok(list.to_vec().iter().map(place).collect())
    }
}

/// What `script/rubycop/tokens.rb` writes for a file, but with every type that a token may
/// have, and `?` for a text that is left to Ruby. `Err` if all the tokens are.
fn token_lines(ast: &Ast) -> Result<Vec<String>, String> {
    let program = Program {
        files: vec!["cop.rb".into()],
        wants_comments: true,
        ..Program::default()
    };
    let settings = Settings::default();
    let names = [
        "tokens",
        "sorted_tokens",
        "tokens_within",
        "type",
        "text",
        "begin_pos",
        "end_pos",
        "space_before?",
        "space_after?",
        "first_token_of",
        "last_token_of",
        "ast_with_comments",
        "[]",
    ];
    let calls = names.map(|name| (name, call(named(name, false).unwrap())));
    let asker = Asker {
        run: Run::new(&program, &settings, Some(ast), None),
        calls: &calls.into_iter().collect(),
    };
    let file = Value::Source;
    let mut lines = Vec::new();
    for place in asker.list(&file, "tokens", &[])? {
        let ask = |name: &str| asker.ask(&Value::Token(place), name, &[]);
        let kind = match ask("type")? {
            Value::Sym(name) => name.to_string(),
            Value::OneOf(names) => names.join("|"),
            other => panic!("{} as a type", other.class_name()),
        };
        let (Value::Int(start), Value::Int(end)) = (ask("begin_pos")?, ask("end_pos")?) else {
            panic!("a place is a number");
        };
        let is = |name: &str| matches!(ask(name), Ok(Value::Truth(true)));
        let before = if is("space_before?") { "<" } else { "" };
        let after = if is("space_after?") { ">" } else { "" };
        let text = match ask("text") {
            Ok(Value::Str(text)) => dump(&text),
            _ => "?".into(),
        };
        lines.push(format!("token {kind} {start}-{end} {before}{after} {text}"));
    }
    let join = |places: Vec<u32>| {
        let places = places.iter().map(ToString::to_string);
        places.collect::<Vec<_>>().join(" ")
    };
    let sorted = asker.list(&file, "sorted_tokens", &[])?;
    lines.push(format!("sorted {}", join(sorted)));
    let comments = asker.ask(&file, "ast_with_comments", &[])?;
    for node in ast.root().into_iter().flat_map(Node::each_node) {
        if !node.has_span() {
            continue;
        }
        let value = Value::Node(node);
        let name = text(ast.source(), &value).unwrap();
        let within = asker.list(&file, "tokens_within", std::slice::from_ref(&value))?;
        let end = |place: Option<&u32>| place.map_or(String::new(), ToString::to_string);
        lines.push(format!(
            "within {name} {} {}",
            end(within.first()),
            end(within.last())
        ));
        // They raise where there is none.
        for (name, place) in [
            ("first_token_of", within.first()),
            ("last_token_of", within.last()),
        ] {
            if let (Ok(Value::Token(found)), Some(place)) =
                (asker.ask(&file, name, std::slice::from_ref(&value)), place)
            {
                assert_eq!(found, *place, "`{name}`");
            }
        }
        let own = asker.list(&comments, "[]", &[value])?;
        if !own.is_empty() {
            lines.push(format!("comments {name} {}", join(own)));
        }
    }
    Ok(lines)
}

/// Ruby's `String#dump`.
fn dump(text: &str) -> String {
    let mut out = String::from("\"");
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '#' if matches!(chars.peek(), Some('{' | '$' | '@')) => out.push_str("\\#"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\u{1b}' => out.push_str("\\e"),
            '\u{b}' => out.push_str("\\v"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            c if c.is_ascii() => write!(out, "\\x{:02X}", c as u32).unwrap(),
            c if c as u32 > 0xffff => write!(out, "\\u{{{:X}}}", c as u32).unwrap(),
            c => write!(out, "\\u{:04X}", c as u32).unwrap(),
        }
    }
    out.push('"');
    out
}

/// Whether two lines of `token_lines` say the same, as far as ours says anything.
fn is_same_token(ours: &str, theirs: &str) -> bool {
    let (Some(mine), Some(real)) = (ours.strip_prefix("token "), theirs.strip_prefix("token "))
    else {
        return ours == theirs;
    };
    let (kinds, mine) = mine.split_once(' ').unwrap();
    let (kind, real) = real.split_once(' ').unwrap();
    let mut kinds = kinds.split('|');
    kinds.any(|known| known == kind)
        && match mine.strip_suffix('?') {
            Some(known) => real.starts_with(known),
            None => mine == real,
        }
}

/// Compares the tokens of files with what the script wrote. Returns how many files are
/// left to Ruby, and how many texts.
fn compare_tokens(recorded: &str, read: impl Fn(&str) -> Option<Ast>) -> (usize, usize) {
    let mut wrong = String::new();
    let (mut files, mut texts) = (0, 0);
    for file in recorded.trim_start_matches("file ").split("\nfile ") {
        let mut theirs = file.lines();
        let path = theirs.next().unwrap();
        let Some(ast) = read(path) else { continue };
        let Ok(ours) = token_lines(&ast) else {
            files += 1;
            continue;
        };
        texts += ours.iter().filter(|line| line.ends_with(" ?")).count();
        let theirs: Vec<&str> = theirs.collect();
        let lines = ours.iter().map(|line| &**line).zip(theirs.iter().copied());
        let first = lines
            .enumerate()
            .find(|(_, (ours, theirs))| !is_same_token(ours, theirs));
        if let Some((n, (ours, theirs))) = first {
            writeln!(wrong, "{path}, line {n}: {ours}, not {theirs}").unwrap();
        } else if ours.len() != theirs.len() {
            writeln!(wrong, "{path}: {} lines, not {}", ours.len(), theirs.len()).unwrap();
        }
    }
    assert!(wrong.is_empty(), "other answers than RuboCop's:\n{wrong}");
    (files, texts)
}

fn read_ast(path: &str, version: RubyVersion) -> Option<Ast> {
    let source = Source::new(path, std::fs::read(path).unwrap()).ok()?;
    let mut ast = Ast::default();
    ast.parse(source, version, true).ok()?;
    ast.root()?;
    Some(ast)
}

#[test]
fn tokens_are_those_of_rubocop() {
    let recorded = include_str!("../../tests/rubycop/tokens.txt");
    let root = env!("CARGO_MANIFEST_DIR");
    let read = |path: &str| read_ast(&format!("{root}/{path}"), RubyVersion(3, 4));
    // Texts with an escape or a changed indentation, and numbers.
    assert_eq!(compare_tokens(recorded, read), (0, 42));
}

/// The same for any files, with `RECORDED` from `script/rubycop/tokens.rb`.
#[test]
#[ignore = "needs RuboCop's answers"]
fn tokens_of_other_files_are_those_of_rubocop() {
    let recorded = std::fs::read_to_string(std::env::var("RECORDED").unwrap()).unwrap();
    let version = std::env::var("RUBY").unwrap_or("3.4".into());
    let (major, minor) = version.split_once('.').unwrap();
    let version = RubyVersion(major.parse().unwrap(), minor.parse().unwrap());
    let (files, texts) = compare_tokens(&recorded, |path| read_ast(path, version));
    println!("left to Ruby: {files} files, and the text of {texts} tokens");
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
    let files =
        ["cops/comments.rb", "cops/no_puts.rb", "cops/settings.rb"].map(|path| (path, read(path)));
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

/// RuboCop has many files, and a few cops need few of them.
#[test]
fn cops_are_read_the_same_from_what_they_needed_of_the_code() {
    let root = std::env::temp_dir().join(format!("rustycop-needed-{}", std::process::id()));
    let cop = |name: &str, body: &str| {
        let body = format!("class {name} < Base\n{body}\nend");
        format!("module RuboCop\nmodule Cop\nmodule Style\n{body}\nend\nend\nend\n")
    };
    let wanted = "MSG = 'Shout.'\ninclude Loud\n\
                  def on_send(node)\nadd_offense(node) if loud?(node, LIMIT)\n\
                  far_away if node.nowhere\nnode.receiver.far_away\nend";
    let loud = "def loud?(node, limit)\nnode.method_name.length > limit\nend";
    let files = [
        ("style/zeal.rb", cop("Zeal", "def far_away\nend")),
        (
            "style/limits.rb",
            cop("Limits", "end\nLIMIT = 3\nclass Other"),
        ),
        ("style/shout.rb", cop("Shout", wanted)),
        (
            "mixin/loud.rb",
            format!("module RuboCop\nmodule Cop\nmodule Loud\n{loud}\nend\nend\nend\n"),
        ),
    ];
    for (path, code) in files {
        let path = root.join("lib/rubocop/cop").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, code).unwrap();
    }
    let class = Some("RuboCop::Cop::Style::Shout".to_string());
    let loaded = Loaded {
        version: "1.93.0".into(),
        sources: vec![root.to_str().unwrap().into()],
        classes: [("Style/Shout".to_string(), class)].into_iter().collect(),
        ..Loaded::default()
    };
    let read = |known| {
        let (found, needed) = read_loaded(&loaded, &["Style/Shout"], known).unwrap();
        let cop = found.into_iter().next().unwrap().cop.ok().unwrap();
        let escapes: Vec<String> = cop.escapes().iter().map(ToString::to_string).collect();
        (escapes, needed.unwrap())
    };
    let (escapes, needed) = read(None);
    let again = read(Some(&needed));
    assert_eq!((&again.0, &again.1), (&escapes, &needed));
    std::fs::remove_dir_all(&root).unwrap();
    let names = needed
        .files
        .iter()
        .map(|path| path.rsplit('/').next().unwrap());
    assert_eq!(
        names.collect::<Vec<_>>(),
        ["limits.rb", "shout.rb", "loud.rb"]
    );
    assert_eq!(needed.defined, ["far_away"]);
    assert!(
        escapes[0].ends_with("shout.rb:9: `node.nowhere`"),
        "{escapes:?}"
    );
}
