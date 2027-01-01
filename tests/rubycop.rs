//! Cops written in Ruby give RuboCop's answers without Ruby, or none at all.
//!
//! `rubycop/discourse` has rubocop-discourse 4.6.0's cops and RuboCop's answers to
//! their specs (MIT, see its LICENSE), recorded by `script/rubycop/record.sh`.

use rustycop::plugin::{CopConfig, CopDef, Interests, Map, Value};
use rustycop::rubycop::{Found, read, read_rubocops_own};
use rustycop::testing::{Reported, lint};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::Path;

fn discourse() -> (Vec<Found>, Vec<Json>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rubycop/discourse");
    let mut files = Vec::new();
    let mut dirs = vec![dir.clone()];
    while let Some(next) = dirs.pop() {
        for entry in std::fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rb") {
                let name = path
                    .strip_prefix(&dir)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned();
                files.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    files.sort();
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
    let expected = std::fs::read_to_string(dir.join("expected.json")).unwrap();
    (read(&files, &[]), serde_json::from_str(&expected).unwrap())
}

/// The offenses, or what was left to Ruby.
fn run(cop: &CopDef, path: Option<&str>, source: &str) -> Result<Vec<Json>, String> {
    let config = CopConfig::from_sections(&cop.name, Map::new());
    let report = lint(cop, &config, path, source).unwrap();
    match report.handed_over.first() {
        Some(left) => Err(left.reason.clone()),
        None => {
            let seen = report.offenses.iter().filter(|offense| !offense.suppressed);
            Ok(seen.map(as_json).collect())
        }
    }
}

fn as_json(offense: &Reported) -> Json {
    let at = offense.at;
    let mut json = json!({
        "at": [at.start_line, at.start_column, at.last_line, at.last_column, at.length()],
        "severity": offense.severity.name(),
        "message": offense.message,
        "correctable": offense.correctable,
    });
    if let Some(correction) = &offense.correction {
        let edits = correction.edits.iter();
        let edits = edits.map(|edit| json!([edit.at.begin_pos, edit.at.end_pos, edit.replacement]));
        json["safe"] = correction.safe.into();
        json["edits"] = edits.collect::<Vec<_>>().into();
    }
    json
}

#[test]
fn discourse_cops_pass_their_own_specs() {
    let (cops, examples) = discourse();
    let cops: BTreeMap<String, CopDef> = cops
        .iter()
        .filter_map(|found| Some((found.name.clone(), found.cop.as_ref().ok()?.def())))
        .collect();
    let mut equal = 0;
    let mut different = Vec::new();
    for example in &examples {
        let Some(cop) = cops.get(example["cop"].as_str().unwrap()) else {
            continue;
        };
        let lines = example["source"].as_array().unwrap().iter();
        let lines: Vec<&str> = lines.map(|line| line.as_str().unwrap()).collect();
        let source = lines.join("\n");
        let actual = run(cop, example["path"].as_str(), &source);
        match actual {
            Ok(offenses) if Json::from(offenses.clone()) == example["offenses"] => equal += 1,
            // Ruby will do it, so there is nothing to compare.
            Err(_) if cop.name == "Discourse/Plugins/CallRequiresPlugin" => {}
            actual => different.push(format!("{}: {source}\n{actual:?}", cop.name)),
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n\n"));
    assert!(equal > 100, "only {equal} examples ran");
}

#[test]
fn what_needs_ruby_says_why_and_where() {
    let (cops, _) = discourse();
    let refused: Vec<String> = cops
        .iter()
        .filter_map(|found| found.cop.as_ref().err())
        .flatten()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        refused,
        [
            "no_iteration_over_rspec_definitions.rb:58: the superclass `RuboCop::Cop::RSpec::Base`",
            "request_spec_structure.rb:63: the superclass `RuboCop::Cop::RSpec::Base`",
        ]
    );
    let escapes: Vec<String> = cops
        .iter()
        .filter_map(|found| found.cop.as_ref().ok())
        .flat_map(|cop| cop.escapes())
        .map(ToString::to_string)
        .collect();
    assert!(
        escapes
            .iter()
            .all(|escape| escape.starts_with("plugins/call_requires_plugin.rb:")),
        "{escapes:#?}"
    );
}

/// A cop that says what an expression is.
fn cop(body: &str) -> Found {
    let code = format!(
        "module RuboCop\n  module Cop\n    module Test\n      class Probe < Base\n{body}\n      end\n    end\n  end\nend\n"
    );
    let mut cops = read(&[("probe.rb", &code)], &[]);
    assert_eq!(cops.len(), 1, "{code}");
    cops.remove(0)
}

/// The cop's first message, or why it needs Ruby.
fn message(body: &str, source: &str) -> Result<Option<String>, String> {
    match cop(body).cop {
        Err(refusals) => Err(refusals[0].to_string()),
        Ok(cop) => run(&cop.def(), None, source).map(|offenses| {
            let first = offenses.first()?;
            Some(first["message"].as_str().unwrap().to_owned())
        }),
    }
}

#[test]
fn expressions_are_what_ruby_says() {
    let expressions = include_str!("rubycop/expressions.rb").lines();
    let answers = include_str!("rubycop/expressions.txt").lines();
    assert_eq!(expressions.clone().count(), answers.clone().count());
    let mut wrong = Vec::new();
    for (expression, answer) in expressions.zip(answers) {
        let body = format!(
            "def on_new_investigation\n  add_offense(processed_source.ast, message: ({expression}).inspect)\nend"
        );
        let actual = message(&body, "x");
        if actual != Ok(Some(answer.to_owned())) {
            wrong.push(format!("{expression} is {answer}, not {actual:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn methods_and_blocks_do_what_ruby_does() {
    let groups = include_str!("rubycop/methods.rb").trim_end().split("\n\n");
    let answers = include_str!("rubycop/methods.txt").lines();
    assert_eq!(groups.clone().count(), answers.clone().count());
    let mut wrong = Vec::new();
    for (methods, answer) in groups.zip(answers) {
        let body = format!(
            "def on_new_investigation\n  add_offense(processed_source.ast, message: answer.inspect)\nend\n{methods}"
        );
        let actual = message(&body, "x");
        if actual != Ok(Some(answer.to_owned())) {
            wrong.push(format!("{methods}\nis {answer}, not {actual:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// See the cops for how their answers were recorded.
#[test]
fn variables_are_those_of_rubocop() {
    let code = include_str!("rubycop/variables.rb");
    let mut answers = BTreeMap::new();
    for line in include_str!("rubycop/variables.jsonl").lines() {
        let line: Json = serde_json::from_str(line).unwrap();
        let text = |key: &str| line[key].as_str().unwrap().to_owned();
        answers.insert((text("cop"), text("path")), line["offenses"].clone());
    }
    let mut left = Vec::new();
    let count = answers.len();
    for ((name, path), expected) in answers {
        let cops = read(&[("variables.rb", code)], &[]);
        let cop = cops.into_iter().find(|cop| cop.name == name).unwrap();
        let source = std::fs::read_to_string(path.clone()).unwrap();
        let all = Map::from_iter([("TargetRubyVersion".to_owned(), Value::Float(3.4))]);
        let all = Map::from_iter([("AllCops".to_owned(), Value::Map(all))]);
        let config = CopConfig::from_sections(&name, all);
        let report = lint(&cop.cop.unwrap().def(), &config, None, source.as_str()).unwrap();
        match report.handed_over.first() {
            None => {
                let actual: Vec<Json> = report.offenses.iter().map(as_json).collect();
                assert_eq!(json!(actual), expected, "{name} {path}");
            }
            Some(other) => left.push(format!("{name} {path} {}", other.reason)),
        }
    }
    // RuboCop lists a loop there once for each reason to take the variable as read.
    let reason = "variables.rb:44: a loop that reads a variable in several ways";
    let loops =
        ["exceptions", "loops"].map(|file| format!("Test/Readers tests/scopes/{file}.rb {reason}"));
    assert_eq!((count, left), (18, loops.to_vec()));
}

#[test]
fn a_cop_of_another_force_or_hook_needs_ruby() {
    let join = "def self.joining_forces = ";
    for (body, reason) in [
        ("TableForce", "the class method `joining_forces`"),
        (
            "VariableForce\ndef before_leaving_scope(scope, table) = nil",
            "a cop that looks at variables before their scope ends",
        ),
        (
            "VariableForce\ndef after_leaving_scope(scope, table) = table.scope_stack",
            "",
        ),
    ] {
        match cop(&format!("{join}{body}")).cop {
            Err(refusals) => {
                let what = refusals[0].to_string();
                assert!(!reason.is_empty() && what.ends_with(reason), "{what}");
            }
            Ok(cop) => assert!(reason.is_empty() && run(&cop.def(), None, "a = 1").is_err()),
        }
    }
}

/// Ruby's `ancestors` for these are the class and then these three.
#[test]
fn mixins_come_in_rubys_order() {
    for includes in [
        "include Plain\ninclude Deep\ninclude Middle",
        "include Middle, Deep",
        "include Deep",
    ] {
        let body = format!(
            "module Plain\n  def who = [:plain]\nend\n\
             module Middle\n  include Plain\n  def who = [:middle] + super\nend\n\
             module Deep\n  include Middle\n  def who = [:deep] + super\nend\n\
             {includes}\n\
             def on_new_investigation\n  \
             add_offense(processed_source.ast, message: who.inspect)\nend"
        );
        let order = Ok(Some("[:deep, :middle, :plain]".to_owned()));
        assert_eq!(message(&body, "x"), order, "{includes}");
    }
}

#[test]
fn a_mixin_gives_each_class_its_matchers() {
    let body = |more: &str| {
        format!(
            "module Mixin\n  \
             def self.included(base)\n    \
             base.def_node_matcher :named?, \"(int #{{base::WANTED}})\"\n{more}  end\nend\n\
             WANTED = 7\ninclude Mixin\n\
             def on_int(node)\n  add_offense(node, message: 'x') if named?(node)\nend"
        )
    };
    assert_eq!(message(&body(""), "7"), Ok(Some("x".into())));
    assert_eq!(message(&body(""), "8"), Ok(None));
    let refused = message(&body("    base.include Other\n"), "7");
    assert_eq!(
        refused,
        Err("probe.rb:6: the class method `included`".into())
    );
}

#[test]
fn a_constant_may_come_from_a_modules_method() {
    let body = "module Names\n  ALL = { a: [:x, 1], b: [:y, 2], c: [:x, 3] }.freeze\n  module_function\n  \
                def first = ALL.keys.first\n  \
                def of(*kinds) = ALL.filter_map { |name, (kind, _)| name if kinds.include?(kind) }\nend\n\
                FIRST = Names.first\nSOME = Names.of(:x).freeze\n\
                def on_new_investigation = add_offense(processed_source.ast, message: [FIRST, SOME].inspect)";
    assert_eq!(message(body, "x"), Ok(Some("[:a, [:a, :c]]".into())));
    // Ruby would look for the constant while it makes it.
    let body = "module Names\n  module_function\n  def all = LIST\nend\nLIST = Names.all\n\
                def on_new_investigation = add_offense(processed_source.ast, message: LIST.inspect)";
    assert!(message(body, "x").is_err());
}

/// `Interests::patterns` refuses these from a cop in Rust.
#[test]
fn a_pattern_may_match_every_call_or_every_node() {
    for pattern in ["(send ...)", "(call _ /o/ ...)", "!int", "_"] {
        let body = format!(
            "def_node_matcher :it?, '{pattern}'\n\
             def on_send(node)\n  add_offense(node, message: 'x') if it?(node)\nend"
        );
        assert_eq!(message(&body, "foo(1)"), Ok(Some("x".into())), "{pattern}");
    }
}

#[test]
fn a_pattern_may_ask_which_node_it_is() {
    let body = |pattern: &str| {
        format!(
            "def_node_matcher :it?, '{pattern}'\n\
             def on_send(node) = add_offense(node, message: node.each_child_node.map {{ |x| it?(node, x) ? 1 : 0 }}.inspect)"
        )
    };
    let says = |pattern: &str| message(&body(pattern), "foo(1, 1)");
    assert_eq!(says("(send _ _ equal?(%1) _)"), Ok(Some("[1, 0]".into())));
    // Nodes with the same code are equal otherwise.
    assert_eq!(says("(send _ _ %1 _)"), Ok(Some("[1, 1]".into())));
    for (asked, pattern) in [
        ("equal? and more", "(send _ _ equal?(%1) %1)"),
        ("method?", "(send _ _ !method?(%1) _)"),
    ] {
        let why = format!("probe.rb:5: an argument of `{asked}` in the pattern of `it?`");
        assert_eq!(says(pattern), Err(why));
    }
}

#[test]
fn matchers_may_come_from_a_hash() {
    let body = |options: &str| {
        format!(
            "MATCHERS = {{ a?: {{ is: '(int 1)' }}, b?: {{ is: '(int 2)' }} }}.freeze\n\
             MATCHERS.each {{ |name, options| def_node_matcher name, {options} }}\n\
             def on_int(node) = add_offense(node, message: [a?(node), b?(node)].map {{ |x| x ? 1 : 0 }}.inspect)"
        )
    };
    let says = |source: &str| message(&body("options[:is]"), source);
    assert_eq!(says("1"), Ok(Some("[1, 0]".into())));
    assert_eq!(says("2"), Ok(Some("[0, 1]".into())));
    let other = message(&body("options[:was]"), "1");
    assert_eq!(other, Err("probe.rb:6: `block` in the class body".into()));
}

/// The project's gems may have added to `Enumerable`.
#[test]
fn a_cop_for_enumerables_methods_finds_nothing_for_others() {
    let body = "NAMES = (Enumerable.instance_methods + [:each]).to_set.freeze\nRESTRICT_ON_SEND = NAMES | %i[at]\n\
                def on_send(node)\n  return if node.receiver&.int_type?\n  \
                add_offense(node, message: NAMES.include?(node.method_name).inspect)\nend";
    assert_eq!(message(body, "self.each_slice"), Ok(Some("true".into())));
    let why = "probe.rb:9: whether `RESTRICT_ON_SEND` has the method";
    assert_eq!(message(body, "self.index_by"), Err(why.into()));
    assert_eq!(message(body, "1.index_by"), Ok(None));
    let body = "NAMES = Enumerable.instance_methods.to_set\n\
                def on_new_investigation = add_offense(processed_source.ast, message: NAMES.include?(:index_by).inspect)";
    let why = "probe.rb:6: `include?` of a list that only Ruby has all of";
    assert_eq!(message(body, "x"), Err(why.into()));
}

/// As rubocop-rspec does, with a method of its own for every node.
#[test]
fn a_plugin_can_give_nodes_a_method() {
    let ast = "module RuboCop\nmodule AST\nclass Node\nend\nmodule Builder\n\
               NODE_MAP = { array: Node, int: Node }.freeze\nend\nend\nend";
    let plugin = "module RuboCop\nmodule RSpec\nmodule Node\ndef all_numbers?\n\
                  int_type? || (array_type? && children.all?(&:all_numbers?))\nend\nend\nend\nend";
    let path = "module RuboCop\nmodule PathUtil\nmodule_function\ndef pwd = Dir.pwd\nend\nend";
    let code = "module RuboCop\nmodule Cop\nmodule Own\nclass Probe < Base\ninclude PathUtil\n\
                def on_array(node) = add_offense(node, message: node.all_numbers?.inspect)\n\
                def on_sym(node) = add_offense(node, message: pwd)\nend\nend\nend\nend";
    let others = [
        ("ast.rb", ast),
        ("rspec/node.rb", plugin),
        ("path_util.rb", path),
    ];
    let found = read(&[("probe.rb", code)], &others).remove(0);
    let cop = found.cop.unwrap();
    let says = |source: &str| {
        let offenses = run(&cop.def(), None, source).map_err(|why| why.contains("`pwd`"))?;
        Ok(offenses.len())
    };
    assert_eq!(says("[1, [2, 3]]"), Ok(2));
    assert_eq!(says("[:a]"), Err(true));
}

/// What `read` makes of cop files, by name and with all that keeps one from
/// running.
fn refusals(files: &[(&str, &str)], others: &[(&str, &str)]) -> Vec<String> {
    let all = read(files, others).into_iter().map(|found| {
        let why = match found.cop {
            Ok(_) => "runs".into(),
            Err(all) => all
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "),
        };
        format!("{}: {why}", found.name)
    });
    all.collect()
}

#[test]
fn a_class_that_is_already_there_is_only_changed() {
    let code = "class RuboCop::Cop::Style::OneClassPerFile < RuboCop::Cop::Base\n  def on_class(node) = add_offense(node, message: 'x')\nend";
    let own = "is RuboCop's own cop, and this only changes parts of it";
    assert_eq!(
        refusals(&[("a.rb", code)], &[]),
        [format!(
            "Style/OneClassPerFile: a.rb:1: `RuboCop::Cop::Style::OneClassPerFile` {own}"
        )]
    );
    // Without a superclass it looks like any other class.
    let code =
        "module RuboCop\nmodule Cop\nmodule Style\nclass Alias\nMSG = 'x'\nend\nend\nend\nend";
    assert_eq!(
        refusals(&[("a.rb", code)], &[]),
        [format!(
            "Style/Alias: a.rb:4: `RuboCop::Cop::Style::Alias` {own}"
        )]
    );
    let mine = "module RuboCop::Cop::Mine\nclass Foo < RuboCop::Cop::Base\ndef on_send(node) = nil\nend\nend";
    let runs = refusals(&[("a.rb", mine)], &[]);
    assert_eq!(runs, ["Mine/Foo: runs"]);
    let twice = ["Mine/Foo: a.rb:2: a class that is opened more than once"];
    assert_eq!(refusals(&[("a.rb", mine), ("b.rb", mine)], &[]), twice);
    // As when a gem has it.
    assert_eq!(refusals(&[("a.rb", mine)], &[("gem.rb", mine)]), twice);
    // All cops have this class's methods.
    let base = "class RuboCop::Cop::Base\ndef relevant_file?(file) = true\nend";
    assert_eq!(
        refusals(&[("a.rb", mine), ("base.rb", base)], &[]),
        ["Mine/Foo: base.rb:1: `RuboCop::Cop::Base`, which is RuboCop's own, is opened again"]
    );
    assert_eq!(
        refusals(&[("a.rb", mine), ("b.rb", "class")], &[]),
        ["Mine/Foo: b.rb:1: a syntax error"]
    );
}

#[test]
fn rubocops_own_files_define_its_cops() {
    let code = "class RuboCop::Cop::Security::Open < RuboCop::Cop::Base\n  def on_send(node) = add_offense(node, message: 'x')\nend";
    let severity = |base: &str| {
        let others = [("base.rb", base)];
        let others = if base.is_empty() { &[][..] } else { &others };
        let cop = read_rubocops_own(&[("open.rb", code)], others).remove(0);
        run(&cop.cop.unwrap().def(), None, "foo").unwrap()[0]["severity"].clone()
    };
    assert_eq!(severity(""), "warning");
    // As before RuboCop 1.91.
    assert_eq!(severity("class RuboCop::Cop::Base\nend"), "convention");
    let table =
        "class RuboCop::Cop::Base\nDEPARTMENT_SEVERITIES = { Security: :error }.freeze\nend";
    assert_eq!(severity(table), "error");
}

#[test]
fn no_cop_is_left_out() {
    let names = |code: &str| refusals(&[("a.rb", code)], &[]);
    let cop =
        |path: &str| format!("class {path} < RuboCop::Cop::Base\ndef on_send(node) = nil\nend");
    for (path, name) in [
        ("Foo", "Foo"),
        ("Mine::Foo", "Mine/Foo"),
        ("A::Mine::Foo", "Mine/Foo"),
        ("RuboCop::Cop::A::Mine::Foo", "A/Mine/Foo"),
    ] {
        assert_eq!(names(&cop(path)), [format!("{name}: runs")]);
    }
    assert_eq!(
        names("class Foo < Checks::Abstract\ndef on_send(node) = nil\nend"),
        ["Foo: a.rb:1: the superclass `Checks::Abstract`"]
    );
    assert_eq!(
        names("class Foo < Checks::Abstract\ndef to_s = ''\nend"),
        [""; 0]
    );
    let made = format!("{}\nBar = Class.new(RuboCop::Cop::Base)", cop("Foo"));
    assert_eq!(
        names(&made),
        ["Foo: a.rb:4: a cop made with `Class.new(RuboCop::Cop::Base)`"]
    );
}

#[test]
fn a_cop_that_asks_for_too_much_is_handed_over() {
    let on_send = |body: &str| message(&format!("def on_send(node)\n{body}\nend"), "foo(1)");
    let says = |what: &str| Err(format!("probe.rb:{what}"));
    assert_eq!(
        on_send("1 while true"),
        says("1: more work than a file is worth")
    );
    assert_eq!(on_send("on_send(node)"), says("6: very deep recursion"));
    assert_eq!(
        on_send("text = 'a' * 1000\ntext += text while text"),
        says("7: a very large string or array")
    );
    assert_eq!(
        on_send("('a' * 40 + '!').match?(/^(a|aa)+$/)"),
        says("6: a regexp that backtracks too much")
    );
    // Ruby raises for these.
    assert_eq!(
        on_send("node.first_argument.receiver.source"),
        says("6: `source` of nil")
    );
    assert_eq!(
        on_send("node.first_argument.method_name"),
        says("6: `method_name` of a `int` node")
    );
    assert_eq!(
        on_send("add_offense(node, message: 'a') { |fix| fix.remove(node) }"),
        says("6: a fix by a cop that doesn't extend `AutoCorrector`")
    );
    assert_eq!(
        message(
            "extend AutoCorrector\ndef on_send(node)\nadd_offense(node, message: 'a') { |fix| fix.replace(node, 'a'); fix.replace(node, 'b') }\nend",
            "foo",
        )
        .map_err(|why| why.contains("is replaced with both")),
        Err(true)
    );
    assert_eq!(
        on_send("if /^(a|aa)+$/.match?('a' * 40 + '!') then 1 end"),
        says("6: a regexp that backtracks too much")
    );
    // In Ruby the offense is never added.
    assert_eq!(
        on_send("add_offense(node, message: 'a') { return }"),
        says("6: a jump out of an offense's block")
    );
    let mut learned = Vec::new();
    for (expression, why) in [
        ("'a-c'.delete('a-c')", "`delete` of a String"),
        // Older Rubies don't know that it has a lower case.
        ("\"\\u{A7CB}\".downcase", "`downcase` of a String"),
        ("[nil, 1].max", "`max` of an Array"),
        (
            "processed_source.disabled_line_ranges",
            "`disabled_line_ranges` of processed_source",
        ),
    ] {
        let body = format!("x = {expression}\nadd_offense(node, message: x.inspect)");
        let body = format!("def on_send(node)\n{body}\nend");
        if message(&body, "foo # rubocop") != says(&format!("6: {why}")) {
            learned.push(expression);
        }
    }
    assert!(learned.is_empty(), "{learned:?}");
    // Whether a class includes it is for Ruby to say.
    assert_eq!(
        message(
            "module Named\ndef self.call = 1\nend\ndef on_send(node)\nnode.is_a?(Named)\nend",
            "foo"
        ),
        says("9: whether something includes a module")
    );
    assert_eq!(on_send("node.exotic if node.command?(:bar)"), Ok(None));
    assert_eq!(
        on_send("node.exotic if node.command?(:foo)"),
        says("6: `node.exotic`")
    );
}

/// These add to what RuboCop writes into a todo file, which we can't yet.
#[test]
fn a_cop_that_reports_settings_for_a_todo_file_needs_ruby() {
    let refusal = |body: &str| message(body, "foo").unwrap_err();
    assert_eq!(
        refusal("include ConfigurableEnforcedStyle"),
        "probe.rb:5: `include ConfigurableEnforcedStyle`"
    );
    assert_eq!(
        refusal("exclude_limit 'Max'\ndef on_send(node) = self.max = 1.5"),
        "probe.rb:5: an unusual value for `Max`"
    );
    for call in ["opposite_style_detected", "correct_style_detected"] {
        let refusal = refusal(&format!("def on_send(node)\n{call}\nend"));
        assert!(refusal.starts_with("probe.rb:6: `"), "{refusal}");
    }
    let config = "def on_send(node)\nself.config_to_allow_offenses = {}\nend";
    assert!(refusal(config).contains("probe.rb:6: `config_to_allow_offenses=`"));
}

#[test]
fn a_cop_is_not_called_for_what_it_ignores() {
    let interests = |body: &str| {
        let cop = cop(body).cop.unwrap();
        format!("{:?}", cop.interests())
    };
    let calls = format!("{:?}", Interests::new().sends(&["a", "b"]));
    let on_send = |body: &str| interests(&format!("def on_send(node)\n{body}\nend"));
    let all = format!("{:?}", Interests::new().every_call());
    for guard in [
        "return unless node.method?(:a) || node.command?(:b)",
        "return unless %i[a b].include?(node.method_name)",
        "return if node.receiver || !%i[a b].include?(node.method_name)",
        "return if node.method_name != :a && node.method_name != :b",
        "case node.method_name\nwhen :a, :b then 1\nelse return\nend",
        "name = node.method_name\nreturn if [name == :a, name == :b].none?",
    ] {
        let body = format!("{guard}\nadd_offense(node, message: 'x')");
        assert_eq!(on_send(&body), calls, "{guard}");
    }
    for guard in [
        // It may raise, or do something, before the name is looked at.
        "return unless node.first_argument.sym_type? && node.method?(:a)",
        "@seen = true\nreturn unless node.method?(:a)",
        "return if node.method?(:a)",
        "return if node.method_name.to_s.start_with?('a')",
        "return unless node.parent && node.method?(:a) || node.receiver",
    ] {
        let body = format!("{guard}\nadd_offense(node, message: 'x')");
        assert_eq!(on_send(&body), all, "{guard}");
    }
}

#[test]
fn a_disabled_offense_is_not_fixed() {
    let body = "extend AutoCorrector\ndef on_send(node)\nadd_offense(node, message: 'x') { |fix| fix.exotic }\nend";
    let run = |source: &str| message(body, source);
    assert_eq!(run("foo"), Err("probe.rb:7: `fix.exotic`".into()));
    assert_eq!(run("foo # rubocop:disable Test/Probe"), Ok(None));
    assert_eq!(run("foo # rubocop:todo Test"), Ok(None));
}

#[test]
fn a_cop_runs_for_the_rubies_it_names() {
    let body = |calls: &str| {
        format!(
            "extend TargetRubyVersion\n{calls}\ndef on_int(node) = add_offense(node, message: 'x')"
        )
    };
    let runs = |calls: &str| message(&body(calls), "1").unwrap().is_some();
    assert!(runs("minimum_target_ruby_version 2.7"));
    assert!(!runs("minimum_target_ruby_version 9.1"));
    assert!(runs("maximum_target_ruby_version 9.1"));
    assert!(!runs("maximum_target_ruby_version 2.5"));
}

#[test]
fn a_cop_notes_the_limit_that_would_allow_what_it_finds() {
    let cop = cop("exclude_limit 'MaxDepth'
      exclude_limit 'CountAsOne', method_name: 'ones'
      def on_send(node)
        self.max_depth = node.arguments.size
        self.ones = 1
      end");
    let def = cop.cop.unwrap().def();
    let config = CopConfig::from_sections("Test/Probe", Map::new());
    let report = lint(&def, &config, None, "foo(1, 2)\nfoo(1, 2, 3)\nfoo").unwrap();
    let lines: Vec<_> = report
        .allowed
        .iter()
        .flat_map(|(_, it)| it.lines())
        .collect();
    let expected = [["limit", "MaxDepth", "3"], ["limit", "CountAsOne", "1"]];
    assert_eq!(lines, expected);
}

#[test]
fn raw_source_has_the_line_endings_of_the_file() {
    let body =
        "def on_int(node) = add_offense(node, message: processed_source.raw_source.size.to_s)";
    assert_eq!(message(body, "1\n"), Ok(Some("2".into())));
    assert!(message(body, "1\r\n").is_err());
}

#[test]
fn lines_are_those_of_rubocop() {
    let body = "def on_int(node) = add_offense(node, message: [*processed_source.lines, processed_source[1]].inspect)";
    for (source, lines) in [
        ("1\r\r\nx", r#"["1", "x", "x"]"#),
        ("1\n", r#"["1", "", ""]"#),
        ("1\nx\n__END__\ny", r#"["1", "x", "x"]"#),
        ("1\n=begin\n__END__\n=end", r#"["1", "=begin", "=begin"]"#),
    ] {
        assert_eq!(message(body, source), Ok(Some(lines.into())), "{source:?}");
    }
}

#[test]
fn a_node_that_a_cop_makes_is_compared_by_type_and_name() {
    let body = "def on_lvasgn(node) = add_offense(node, message: [node, *node.right_siblings]\
                .map { |it| it == s(:lvar, :a) }.inspect)";
    let says = "[false, true, false]";
    assert_eq!(message(body, "a = 1; a; self.a"), Ok(Some(says.into())));
    let body = "def on_int(node) = add_offense(node, message: node.type?.inspect)";
    assert_eq!(message(body, "1"), Ok(Some("false".into())));
}

#[test]
fn a_quoted_key_is_not_taken_for_a_symbol() {
    let cop = cop(
        "def on_int(node) = add_offense(node, message: cop_config['Inverse'].key?(:a).inspect)",
    );
    let def = cop.cop.unwrap().def();
    let run = |value: Value| {
        let inverse = Map::from_iter([(":a".to_owned(), value)]);
        let options = Map::from_iter([("Inverse".to_owned(), Value::Map(inverse))]);
        let sections = Map::from_iter([("Test/Probe".to_owned(), Value::Map(options))]);
        let config = CopConfig::from_sections("Test/Probe", sections);
        lint(&def, &config, None, "1").unwrap()
    };
    assert_eq!(run(Value::Symbol("b".into())).offenses[0].message, "true");
    assert!(!run(Value::Int(1)).handed_over.is_empty());
}
