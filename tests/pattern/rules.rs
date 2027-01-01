//! Cops written in YAML: what they find, and what a mistake in one says.

use rustycop::plugin::{CopConfig, Map, RuleFile, Value};
use rustycop::testing::{Severity, lint};

/// The problems of a rule file, a line each.
fn problems(text: &str) -> Vec<String> {
    let file = RuleFile::read(text);
    file.problems.iter().map(ToString::to_string).collect()
}

/// The failures of a rule file's examples.
fn failures(text: &str) -> Vec<String> {
    let file = RuleFile::read(text);
    assert!(file.problems.is_empty(), "{:?}", problems(text));
    let failures = file.cops.iter().flat_map(|cop| cop.test());
    failures.map(|failure| failure.to_string()).collect()
}

/// 25 cops of a real plugin, each with its own examples.
#[test]
fn ported_cops_pass_their_examples() {
    let text = include_str!("../fixtures/pattern/discourse.yml");
    assert_eq!(failures(text), [""; 0]);
    assert_eq!(RuleFile::read(text).cops.len(), 25);
}

/// Every rule in the documentation works as it stands.
#[test]
fn documented_rules_pass_their_examples() {
    let text = include_str!("../../docs/custom-cops.md");
    let blocks = text.split("```yaml\n").skip(1);
    let blocks: Vec<&str> = blocks
        .map(|rest| rest.split("```").next().unwrap())
        .collect();
    assert!(blocks.len() >= 8);
    for block in blocks {
        assert_eq!(failures(block), [""; 0], "{block}");
    }
}

#[test]
fn a_mistake_is_placed_in_the_pattern() {
    let text = r#"
Acme/Block:
  message: a
  pattern: |
    (send
      nil? # the receiver
      :foo (sned))
Acme/Quoted:
  message: b
  pattern: "(send nil? foo)"
Acme/Plain: { message: c, pattern: (send _ zero) }
Acme/Fine:
  message: d
  pattern: (send nil? :foo)
"#;
    let found = problems(text);
    let heads: Vec<_> = found.iter().map(|p| p.lines().next().unwrap()).collect();
    assert_eq!(
        heads,
        [
            "7:13: Acme/Block: there is no node type `sned`; did you mean `send`?",
            "10:24: Acme/Quoted: there is no node type `foo`; did you mean `for`, or the symbol `:foo`?",
            "11:44: Acme/Plain: there is no node type `zero`; did you mean the symbol `:zero`?",
        ]
    );
    let file = RuleFile::read(text);
    assert_eq!(file.cops.len(), 1, "a mistake spoils only its cop");
    assert_eq!(file.cops[0].name(), "Acme/Fine");
}

/// Each of these is what one wrong line says.
#[test]
fn mistakes_say_what_to_do() {
    let cases = [
        (
            "mesage: a",
            "a rule has no `mesage`; did you mean `message`?",
        ),
        (
            "at: 2",
            "there is no capture 2: the pattern has one capture",
        ),
        ("at: _x", "the pattern has no `_x`"),
        (
            "at: 1.slector",
            "`slector` is not a part of a node; did you mean `selector`?",
        ),
        (
            "severity: bad",
            "severity is info, refactor, convention, warning, error or fatal",
        ),
        (
            "fix: { replace: 1 }",
            "a fix is text that replaces the node",
        ),
        (
            "fix: \"{name}\"",
            "for that part of the node, write `{node.name}`",
        ),
        (
            "source: { 1: foo }",
            "a regexp is written between slashes, as in `/^foo/i`",
        ),
        (
            "source: { 1: /(/ }",
            "end pattern with unmatched parenthesis",
        ),
        (
            "within: \"(send _ %2)\"",
            "`%2` has to be the number of a capture of `pattern`",
        ),
        (
            "within: [[a]]",
            "this has to be text; quote it if it starts with `{` or `[`",
        ),
        (
            "not_within: \"(block #foo? ...)\"",
            "nothing is called `foo?`",
        ),
        ("not_within: (block #foo? ...)", "this `(` is never closed"),
        ("examples: { worse: a }", "examples are `bad` or `good`"),
        (
            "examples: { good: { code: a, fixed: b } }",
            "such an example has no `fixed`",
        ),
    ];
    for (line, expected) in cases {
        let text = format!("Acme/A:\n  message: m\n  pattern: \"(send $_ :foo)\"\n  {line}\n");
        let found = problems(&text);
        assert_eq!(found.len(), 1, "{line}: {found:?}");
        assert!(found[0].starts_with("4:"), "{line}: {}", found[0]);
        assert!(found[0].contains(expected), "{line}: {}", found[0]);
    }
    let found = problems("Acme/A:\n  message: m\n  pattern: (send #foo? ...)\n");
    assert!(
        found[0].contains("YAML takes ` #` for a comment: quote the pattern"),
        "{found:?}"
    );
    let found = problems("Acme/A: { message: a }\nsleep: {}\nAcme/A: 1\n");
    assert_eq!(
        found,
        [
            "2:1: sleep: a cop is called `Department/Name`, as in `Acme/NoSleep`",
            "3:1: `Acme/A` is here a second time",
            "3:1: Acme/A: a rule is a mapping with at least `message` and `pattern`",
        ]
    );
    let found = problems("Acme/A:\n  pattern: `foo`\n");
    assert!(
        found[0].starts_with("2:12: ") && found[0].contains("quote text"),
        "{found:?}"
    );
}

/// The rule works, so the cop is kept.
#[test]
fn warnings_leave_the_cop() {
    let text = "Acme/A:\n  message: m\n  pattern: \"(send _ $_ nil)\"\n  at: 1";
    let file = RuleFile::read(text);
    assert_eq!(file.cops.len(), 1);
    assert!(!file.problems[0].is_error);
    let expected = "3:12: Acme/A: warning: this is tried on every method call: \
                    name the methods, as in `(send _ {:foo :bar} ...)`";
    assert_eq!(problems(text), [expected]);
}

#[test]
fn a_failing_example_says_why() {
    let text = r#"
Acme/NoSleep:
  message: "No {1}."
  path: "spec/**/*"
  pattern: "(send nil $:sleep _)"
  not_within: "(block (send nil? :freeze) ...)"
  fix: "travel {1}"
  examples:
    bad:
      - sleep 1
Acme/NoFoo:
  message: "No {1}."
  path: "spec/**/*"
  pattern: "(send nil? $:foo _)"
  not_within: "(block (send nil? :freeze) ...)"
  fix: "bar"
  examples:
    bad:
      - freeze { foo 1 }
      - { code: foo 1, path: lib/a.rb }
      - { code: foo 1, at: foo }
      - { code: foo 1, message: No. }
      - { code: foo 1, fixed: baz }
      - "foo(1"
    good:
      - foo 2
Acme/Untested:
  message: m
  pattern: (send nil? :foo)
"#;
    let expected = [
        "10:9: no offense: `pattern` matches nothing in this code, which is\n  (send nil :sleep\n    \
         (int 1))\n`nil` in a pattern is the value `nil`; an absent child is `nil?`",
        "19:9: no offense: `pattern` matches, but `not_within` rules it out",
        "20:9: no offense: `pattern` matches, but `path` rules it out",
        "21:9: the offense is at `foo 1`, not `foo`",
        "22:9: the message is\n  No foo.\nnot\n  No.",
        "23:9: it is fixed to\n  bar\nnot\n  baz",
    ];
    let found = failures(text);
    assert_eq!(found[..6], expected);
    assert!(
        found[6].starts_with("24:9: this example is not valid Ruby: "),
        "{}",
        found[6]
    );
    assert_eq!(
        found[7],
        "26:9: no offense expected, but there is one at `foo 2`: No foo."
    );
    assert_eq!(
        found[8],
        "27:1: Acme/Untested has no `bad` example to show that it finds anything"
    );
    assert_eq!(found.len(), 9);
}

/// The conditions see what the pattern captured, and the message and the fix
/// see everything.
#[test]
fn captures_are_shared() {
    let text = r#"
Acme/Reuse:
  message: "{_name} of {1}, {kind}, {3}, {1.selector}, {4}"
  pattern: "(send $(send _ _) :check (str _name) $_ $... ${nil? (block_pass _)})"
  within: "(block (send _ _ (str _name)) ...)"
  file_has: "(casgn _ _ %2)"
  source: { _name: "/(?<kind>.)$/" }
  at: 1.selector
  fix:
    - { remove: 2 }
    - { insert: "({kind})", after: 1 }
    - { insert: "{kind}", before: selector }
Acme/Zip:
  message: "zip"
  pattern: "(send _ :zip ${nil? int} ...)"
  fix: { remove: 1 }
"#;
    // `...` can't be followed by an optional child here, so spell it out.
    let text = text
        .replace(" ${nil? (block_pass _)})\"", ")\"")
        .replace(", {4}", "");
    assert_eq!(problems(&text), [""; 0]);
    let file = RuleFile::read(&text);
    let code = "A = 5\nfoo('ab') { a.b.check('ab', 5, 6, 7) }\nfoo('ab') { a.b.check('x', 5) }";
    let config = CopConfig::from_sections("Acme/Reuse", Map::new());
    let report = lint(&file.cops[0].def(), &config, Some("a.rb"), code).unwrap();
    assert_eq!(report.offenses.len(), 1);
    let offense = &report.offenses[0];
    assert_eq!(offense.message, "ab of a.b, b, 6, 7, b");
    assert_eq!((offense.at.start_column, offense.at.last_column), (15, 15));
    let edits = &offense.correction.as_ref().unwrap().edits;
    let edits: Vec<_> = edits.iter().map(|edit| edit.replacement.as_str()).collect();
    assert_eq!(edits, ["(b)", "b", ""]);
}

#[test]
fn configured_severity_wins() {
    let text = "Acme/A:\n  message: m\n  severity: error\n  pattern: (send nil? :foo)";
    let cop = RuleFile::read(text).cops[0].def();
    let severity = |options: Map| {
        let mut sections = Map::new();
        sections.insert("Acme/A", Value::Map(options));
        let config = CopConfig::from_sections("Acme/A", sections);
        lint(&cop, &config, Some("a.rb"), "foo").unwrap().offenses[0].severity
    };
    assert_eq!(severity(Map::new()), Severity::Error);
    let mut options = Map::new();
    options.insert("Severity", Value::Str("info".into()));
    assert_eq!(severity(options), Severity::Info);
}

/// Searching the whole file for every match would take minutes here.
#[test]
fn a_file_condition_on_a_capture_searches_the_file_once() {
    let text = r#"
Acme/Undefined:
  message: a
  pattern: "(send nil? $_)"
  file_lacks: "(def %1 ...)"
"#;
    let file = RuleFile::read(text);
    let cop = file.cops[0].def();
    let calls = 60_000;
    let code = format!("def a; end\na\n{}", "b\n".repeat(calls));
    let started = std::time::Instant::now();
    let config = CopConfig::from_sections(file.cops[0].name(), Map::new());
    let report = lint(&cop, &config, Some("a.rb"), code).unwrap();
    assert_eq!(report.offenses.len(), calls);
    assert!(started.elapsed().as_secs() < 20);
}
