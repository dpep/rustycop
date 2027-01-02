//! Throwaway cops that use every hook.

use super::*;
use crate::cop::{Cop, Cx, Interests, Offense, Severity};
use crate::source::{Source, Span, TokenKind};
use crate::tree::{Ast, Kind, Node, NodeId, RubyVersion};
use std::ops::ControlFlow;

const RUBY: (u8, u8) = (3, 4);

fn lint(cops: Vec<ActiveCop>, source: &str) -> Report {
    lint_with(cops, source, |_, _, _| false).0
}

fn lint_with(
    cops: Vec<ActiveCop>,
    source: &str,
    suppresses: impl Fn(&str, u32, u32) -> bool,
) -> (Report, Vec<u64>) {
    let plan = Plan::new(cops);
    let mut worker = Worker::default();
    worker.parse("t.rb", source.into(), RUBY, false).unwrap();
    let report = worker.scan(&plan, &|_| true, &suppresses);
    (report, worker.calls().to_vec())
}

fn messages(report: &Report) -> Vec<&str> {
    report.offenses.iter().map(|o| &*o.message).collect()
}

/// Reports the source of each node it is called for.
struct Echo(Interests);

impl Cop for Echo {
    fn interests(&self) -> Interests {
        self.0.clone()
    }
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        cx.offense(node, cx.text(node).to_owned());
    }
}

/// Below Ruby 3.3 RuboCop has an older parser, whose trees and tokens cops see.
#[test]
fn what_older_parsers_read_differently_is_left_to_rubocop() {
    let left = |ruby, source: &str| {
        let mut worker = Worker::default();
        let parsed = worker.parse("t.rb", source.into(), ruby, false).err();
        matches!(parsed, Some(Failure::Unsupported(_)))
    };
    let since = [
        ((2, 1), "1r"),
        ((2, 1), "2i"),
        ((2, 1), "def a(b:); end"),
        ((2, 2), "{ \"a\": 1 }"),
        ((2, 2), "a \"#{b}\": 1"),
        ((2, 3), "a&.b"),
        ((2, 3), "a&.b += 1"),
        ((2, 3), "<<~A\nA"),
        ((2, 4), "a if b && (c, d = e)"),
        ((2, 5), "a = 1\na (b).c"),
        ((2, 5), "a do\nrescue\nend"),
        ((2, 6), "-> do\nensure\nend"),
        ((2, 7), "a\n  # b\n  .c"),
        ((2, 6), "a = 1.."),
        ((2, 7), "a { _1 }"),
        ((2, 7), "b(..1)"),
        ((3, 0), "def a = b"),
        ((3, 0), "a => b"),
        ((3, 1), "a(b:)"),
        ((3, 1), "def a(&) = b(&)"),
        ((3, 1), "def a(&); end"),
        ((3, 1), "def a = b c"),
        ((3, 1), "def a() = b.c d rescue e"),
        ((3, 1), "def a = return b"),
        ((3, 2), "def a(*)\n  b(*)\nend"),
        ((3, 3), "\u{c9} = 1"),
        ((3, 3), "a(- 1)"),
        ((3, 3), "+ 1.a"),
        ((3, 3), "nil!=a"),
        ((3, 3), "def # b\n=begin\n=end\na; end"),
        ((3, 3), "a.\n=begin\n=end\nb"),
        ((3, 3), "a::\n=begin\n=end\nB"),
        ((3, 3), "alias a\n=begin\n=end\nb"),
        ((3, 3), "undef a,\n=begin\n=end\nb"),
        ((3, 3), "a \\\n=begin\n=end\n"),
        ((3, 3), "a, ((b, c)) = d"),
        ((3, 3), "A!=a"),
        ((3, 3), "a\n  ..b"),
        ((3, 3), "<<A\n A\nA"),
        ((3, 3), "<<~A\n\\\na\nA"),
        ((3, 3), "<<A.b \\\na\nA"),
        ((3, 3), "a\n __END__\nb"),
        ((3, 3), "\t__END__"),
        ((3, 3), "a(1)\\\n__END__\nb"),
        ((3, 3), " __END__\r\nb"),
        ((3, 3), "\"\\\n#{a}b\""),
        ((3, 3), "\"#$+\""),
        ((3, 3), "a b &&\n  c do\nend"),
        ((3, 3), "a do\n  def b\n    _1\n  end\nend"),
        ((3, 3), "<<~A.b\\\n + 1\nA"),
        ((3, 3), "a(<<~A, \u{e9}\\\n b\nA\n  )"),
        ((3, 3), "a(<<~A, B::c\\\n b\nA\n  )"),
        ((3, 3), "a\n \\\n"),
        ((3, 3), "a\n\\\n__END__"),
        ((3, 3), "-\\\n1"),
        ((3, 3), "class # a\nB\nend"),
        ((3, 3), "class \\\n # a\nB\nend"),
        ((3, 3), "def a = not b"),
        ((3, 3), "def a() = not (b) rescue c"),
        ((3, 3), "a (b; c)"),
        ((3, 3), "a.b (c\nd).e"),
        ((3, 3), "A (b;)"),
        ((3, 3), "a? (;)"),
        ((3, 3), "a.if \\\n (b; c)"),
        ((3, 3), "defined? (b; c)"),
        ((3, 3), "not (a; b)"),
        ((3, 3), "not (;a)"),
        ((3, 3), "not (a;)"),
        ((3, 3), "defined? (;a)"),
        ((3, 3), "a.== (b\nnil)"),
        ((3, 3), "a::[] (b;)"),
        ((3, 3), "a (\nb\n){}"),
        ((3, 3), "a.b (c # d\n) { }"),
        ((3, 3), "a (b # c\n\n)"),
        ((3, 3), "not (a\n\n)"),
        ((3, 3), "a && return && b"),
        ((3, 3), "if a || b && return || c\nend"),
        ((3, 1), "a in b, *c"),
        ((3, 1), "a => b:"),
        ((3, 3), "alias $& $a"),
        ((3, 3), "def $1.a; end"),
        ((3, 3), "def $&.a; end"),
        ((3, 3), "def a\n  yield (b; c)\nend"),
        ((3, 3), "A::B { }"),
        ((3, 3), "a b::\n  C{ |d| d }"),
        ((3, 3), "::A ||= b c"),
        ((3, 3), "a ?\u{e9}b : c"),
        ((3, 3), "/#{a}\\\u{e9}/"),
        ((3, 3), "a.. && b"),
        ((3, 3), "a... == b"),
        ((3, 3), "-# b\na"),
        ((3, 3), "a.\n!= (;)"),
        ((3, 3), "a(<<~B,\nB\n=begin\n=end\nc)"),
        ((3, 3), "::A += B = b.c = d.+ e"),
        ((3, 3), "::A &&= b c do\nend.d { } rescue e"),
        ((3, 3), "a ? b : :\\\nc"),
        ((2, 7), "a, = b rescue c"),
        ((3, 2), "case a\nin ^(b\n)\nend"),
        ((3, 3), "case a\nin {\"\u{1f600}\":}\nend"),
        ((3, 3), "A=b:c"),
        ((3, 3), "a if b?:\"c#{d}\""),
        ((3, 3), "=begin\n=end=begin\n=end\na"),
        ((3, 3), "%\n\n__END__\n"),
        ((3, 3), "a<<_1 *2"),
        ((3, 1), "def a ...\nend"),
        ((3, 3), "A\n\\\n\n#a"),
        ((3, 3), "until a\t\n ..a\nend"),
        ((3, 3), "<<-A.b\n__END__\nA\n"),
    ];
    for (ruby, source) in since {
        let before = match ruby {
            (3, 0) => (2, 7),
            (major, minor) => (major, minor - 1),
        };
        assert!(left(before, source), "{source}");
        assert!(!left(ruby, source), "{source}");
    }
    assert!(left((3, 2), "a\n __END__\n)"));
    assert!(!left((2, 4), "a (b).c\na = 1\na.a (b).c"));
    for same in [
        "a do\n  ..b\nend",
        "%\n\n",
        "a = %\nb\n",
        "a = <<B\n__END__\nB\nc",
        "for _ in a do\n  b _1\nend\n_1",
        "alias:a b",
        "a:b => 1",
        "case a\nin ^(b) then 1\nin {\"b\":} then 2\nin {\u{e9}:} then 3\nend",
        "a b ? c : d\na(b ? :c : :d, :e)\n{ a: :b }\na::b :c\nx = \"%\\n\"",
        "A::B() { }\nA::b { }\nA::B? { }\nA.B { }\nB { }\na A::B do\nend",
        "::A ||= 1",
        "::A ||= b(c) { }\n::A ||= not(b c)\n::A += b + c\n::A = b c\n::A ||= (b c)\nA::B ||= b c\n::A ||= b.c(d).e",
        "a\n\n  ..b",
        "a(-1, b - 1, -c)",
        "a, ((b, c), d) = ((e, f)) = g",
        "def a\n=begin\n=end\nend\nalias a b\n=begin\n=end\na..\n=begin\n=end\nb",
        "nil != a || a!=nil || a.nil!=a || @A!=a",
        "\u{e9} = 1",
        "a\n__END__\nb",
        "a __END__\n",
        " __END__.b",
        "# __END__",
        "a(<<A) \\\na\nA\n.b",
        "<<A + <<B\na \\\nA\nb\nB\n",
        "a b,\n  c do\nend",
        "a b\nc do\nend",
        "a b: -> do\n  c\nend do\nend",
        "a.\n  c do\nend",
        "a(<<~A) \\\n b\nA\n  .c",
        "a(<<~A, 1\\\n b\nA\n  )",
        "a(<<~A, @b\\\n b\nA\n  )",
        "a(<<~A, :b\\\n b\nA\n  )",
        "a(<<~A, nil\\\n b\nA\n  )",
        "a (b) + (c; d)\na b, (c; d)\na ((b; c))\na (\n b # c\n)",
        "a ? (b; c) : (d; e)\na if (b; c)\na(b) { return (c; d) }\na = (b; c)",
        "a (\nb){}\na (b\n) do end\na (b\n).c { }\na ((b\n)) { }\na (b\n)",
        "not (\na\n)\nnot(\na)\n!(;a)\ndefined? (\na\n)\na..- (b; c)\na.b = (c; d)\na - (b; c)",
        "a (\n\nb)\na ((b\n\n))\na(b\n\n)\na (b\n# c\n)",
        "a && (return) && b\na && return\na and return and b\na || (b && return) || c",
        "a in [b, *c]\na in {b:}\na in A(b)\ncase a\nin b, c then 1\nend",
        "alias $a $&\ndef $a.b; end\nclass \\\nA\nend",
        "def a = b(c)\ndef d = (e f)\ndef g = h + 1\ndef i = j[1]\ndef k = raise\ndef l = not(m)",
    ] {
        assert!(!left((3, 2), same), "{same}");
    }
    for (regexp, is_valid) in [
        ("/#{})/", false),
        ("/[#{}]/", false),
        ("/#{\"(\"}#{\"a\"; \"b\"}/", false),
        ("%r{[z#{(\"-a\")}]}", false),
        ("/#{a})/", true),
        ("/#{:a})/", true),
        ("/#{}\\//i", true),
        ("%r{/#{\"#\"}[{]a}", true),
        ("/#{\"(\"})/x", true),
    ] {
        for ruby in [(2, 7), (3, 4)] {
            assert_eq!(left(ruby, regexp), !is_valid, "{regexp}");
        }
    }
}

#[test]
fn nodes_are_dispatched_by_kind_and_name() {
    let source = "foo\na.foo\na&.foo\nbar\nfoo { 1 }\na&.foo { _1 }\n";
    let seen = |interests| lint(vec![ActiveCop::plain("T/Echo", Echo(interests))], source);
    let sends = seen(Interests::new().sends(&["foo"]));
    assert_eq!(messages(&sends), ["foo", "a.foo", "foo"]);
    let calls = seen(Interests::new().calls(&["foo"]));
    assert_eq!(
        messages(&calls),
        ["foo", "a.foo", "a&.foo", "foo", "a&.foo"]
    );
    let blocks = seen(Interests::new().blocks_of(&["foo"]));
    assert_eq!(messages(&blocks), ["foo { 1 }", "a&.foo { _1 }"]);
    let plain = seen(Interests::new().plain_blocks_of(&["foo"]));
    assert_eq!(messages(&plain), ["foo { 1 }"]);
    let kinds = seen(Interests::new().kinds(&[Kind::Int, Kind::Numblock]));
    assert_eq!(messages(&kinds), ["1", "a&.foo { _1 }"]);
    let consts = {
        let interests = Interests::new().consts(&["Foo"]);
        let cops = vec![ActiveCop::plain("T/Echo", Echo(interests))];
        lint(cops, "A::Foo\nFoo::A\nFoo()\n::Foo = 1\n")
    };
    assert_eq!(messages(&consts), ["A::Foo", "Foo"]);
    let setters = {
        let interests = Interests::new().setters().sends(&["[]=", "foo"]);
        let cops = vec![ActiveCop::plain("T/Echo", Echo(interests))];
        lint(cops, "a.b = 1\na[0] = 1\na.b == 1\na.b += 1\na.foo\na.b\n")
    };
    assert_eq!(messages(&setters), ["a.b = 1", "a[0] = 1", "a.foo"]);
    let every = seen(Interests::new().every_call().calls(&["foo"]));
    assert_eq!(every.offenses.len(), 9);
}

#[test]
fn calls_are_dispatched_by_how_their_names_start() {
    let cops = [
        ("T/A", Interests::new().calls_starting_with("a_")),
        (
            "T/AB",
            Interests::new().calls_starting_with("a_b").setters(),
        ),
        ("T/Name", Interests::new().calls(&["a_c"])),
        (
            "T/Twice",
            Interests::new()
                .calls_starting_with("a_")
                .kinds(&[Kind::Csend]),
        ),
    ];
    let cops = cops.map(|(name, interests)| ActiveCop::plain(name, Echo(interests)));
    let report = lint(
        cops.into(),
        "a_\na_b\n1&.a_bc\na_c\n1.a_d = 1\n1.b = 1\na\n",
    );
    let of = |cop: &str| {
        let offenses = report.offenses.iter().filter(|o| &*o.cop == cop);
        offenses.map(|o| &*o.message).collect::<Vec<_>>()
    };
    assert_eq!(of("T/A"), ["a_", "a_b", "1&.a_bc", "a_c", "1.a_d = 1"]);
    assert_eq!(of("T/AB"), ["a_b", "1&.a_bc", "1.a_d = 1", "1.b = 1"]);
    assert_eq!(of("T/Name"), ["a_c"]);
    assert_eq!(of("T/Twice"), of("T/A"));
}

#[test]
fn multiline_leaves_out_nodes_on_one_line() {
    let plain = || Interests::new().every_call().kinds(&[Kind::Array]);
    let source = "a(1)\nb(\n[2],\n[\n3])\nc(4); d(\n5)\n\"#{e(\n6)}\"\n";
    let cops = vec![
        ActiveCop::plain("T/Echo", Echo(plain().multiline())),
        ActiveCop::plain("T/All", Echo(plain())),
    ];
    let report = lint(cops, source);
    let of = |cop: &str| {
        let offenses = report.offenses.iter().filter(|o| &*o.cop == cop);
        offenses.map(|o| &*o.message).collect::<Vec<_>>()
    };
    let (mut all, some) = (of("T/All"), of("T/Echo"));
    assert_eq!(all.len(), 7);
    all.retain(|code| code.contains('\n'));
    assert_eq!(some, all);
}

/// Logs every hook in its state, and reports the log at the end.
struct Hooks;

impl Cop for Hooks {
    fn interests(&self) -> Interests {
        let kinds = &[Kind::Class, Kind::Def, Kind::Int];
        Interests::new()
            .kinds(kinds)
            .leave(&[Kind::Class, Kind::Def])
    }
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        assert!(cx.state::<Vec<String>>().is_empty(), "state leaked");
        cx.state::<Vec<String>>().push("start".into());
    }
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let entry = format!("+{}", node.kind().name());
        cx.state::<Vec<String>>().push(entry);
        // A second type of state lives beside the first.
        cx.state::<Option<NodeId>>().get_or_insert(node.id());
    }
    fn on_leave<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let entry = format!("-{}", node.kind().name());
        cx.state::<Vec<String>>().push(entry);
    }
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let log = cx.state::<Vec<String>>().join(" ");
        let first = cx.state::<Option<NodeId>>().map(|id| cx.node(id));
        match first {
            Some(node) => cx.offense(node, log),
            None => cx.global_offense(log),
        }
    }
}

#[test]
fn hooks_run_in_order_with_fresh_state_for_each_file() {
    let plan = Plan::new(vec![ActiveCop::plain("T/Hooks", Hooks)]);
    let mut worker = Worker::default();
    let mut run = |source: &str| {
        worker.parse("t.rb", source.into(), RUBY, false).unwrap();
        worker.scan(&plan, &|_| true, &|_, _, _| false)
    };
    let report = run("class A\n  def b = 1\n  2\nend\n");
    assert_eq!(
        messages(&report),
        ["start +class +def +int -def +int -class"]
    );
    let empty = run("");
    assert_eq!(messages(&empty), ["start"]);
    assert_eq!(empty.offenses[0].at, Location::FILE);
}

/// Quotes: 'a' becomes "a".
struct Quotes;

impl Cop for Quotes {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Str])
    }
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for _ in 0..2 {
            cx.offense_with_fix(node, "quotes", |fixer, cx| {
                *cx.state::<u32>() += 1;
                let text = node.str_value().unwrap();
                fixer.replace(node, format!("\"{text}\""));
                fixer.insert_after(node, "!");
            });
        }
    }
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let fixes = *cx.state::<u32>();
        cx.global_offense(format!("{fixes} fixes"));
    }
}

#[test]
fn a_range_is_reported_once_and_suppressed_offenses_run_no_fix() {
    let cops = vec![ActiveCop::plain("T/Quotes", Quotes)];
    let (report, _) = lint_with(cops, "'\u{e9}'; 'b'\n'c'\n", |cop, first, last| {
        assert_eq!(cop, "T/Quotes");
        (first, last) == (2, 2)
    });
    assert_eq!(messages(&report), ["2 fixes", "quotes", "quotes", "quotes"]);
    let b = &report.offenses[2];
    let at = Location {
        start_line: 1,
        start_column: 6,
        last_line: 1,
        last_column: 8,
        begin_pos: 5,
        end_pos: 8,
    };
    assert_eq!((b.at, b.correctable, b.suppressed), (at, true, false));
    let correction = b.correction.as_ref().unwrap();
    let edits = correction.edits.iter().map(|e| {
        let at = (e.at.begin_pos, e.at.end_pos);
        (at, e.replacement.as_str())
    });
    assert_eq!(
        edits.collect::<Vec<_>>(),
        [((5, 8), "\"b\""), ((8, 8), "!")]
    );
    let c = &report.offenses[3];
    assert_eq!((c.correctable, c.suppressed), (false, true));
    assert!(c.correction.is_none());
}

struct Fails;

impl Cop for Fails {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Int])
    }
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        cx.offense(node, "before");
        cx.offense_with_fix(node.parent().unwrap(), "lost", |fixer, _| {
            fixer.replace(node, "x");
            fixer.replace(node, "y");
        });
    }
}

#[test]
fn a_panic_is_reported_and_costs_only_that_callback() {
    let echo = Echo(Interests::new().kinds(&[Kind::Int]));
    let cops = vec![
        ActiveCop::plain("T/Fails", Fails),
        ActiveCop::plain("T/Echo", echo),
    ];
    let report = lint(cops, "a = 1\nb = 1\n");
    assert_eq!(messages(&report), ["1", "before", "1", "before"]);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    let error = &report.errors[0];
    assert_eq!((&*error.cop, error.at.unwrap().start_line), ("T/Fails", 1));
    assert!(error.message.contains("is replaced with both"));
    assert!(error.thrown_at.contains("tests.rs"), "{}", error.thrown_at);
}

/// Reports two offenses, then gives up.
struct GivesUp;

impl Cop for GivesUp {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Int])
    }
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        cx.offense(node, "lost");
        cx.exclude_limit("Max", 1);
        if cx.text(node) == "2" {
            cx.hand_over("too hard");
        }
        assert_ne!(cx.text(node), "3", "not called again");
    }
}

#[test]
fn a_cop_that_hands_a_file_over_reports_nothing_in_it() {
    let echo = Echo(Interests::new().kinds(&[Kind::Int]));
    let cops = vec![
        ActiveCop::plain("T/GivesUp", GivesUp),
        ActiveCop::plain("T/Echo", echo),
    ];
    let report = lint(cops, "1\n2\n3\n");
    assert_eq!(messages(&report), ["1", "2", "3"]);
    assert_eq!(report.errors, []);
    assert_eq!(report.allowed, []);
    let [left] = &report.handed_over[..] else {
        panic!("{:?}", report.handed_over)
    };
    assert_eq!((&*left.cop, &*left.reason), ("T/GivesUp", "too hard"));
}

/// Uses the rest of what `Cx` offers.
struct Reader;

impl Cop for Reader {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["foo"]).tokens()
    }
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let commas = cx
            .tokens_in(node)
            .iter()
            .filter(|token| token.kind == TokenKind::Comma);
        assert_eq!(commas.count(), 1);
        let [inside] = cx.comments_in(node) else {
            panic!("one comment is inside")
        };
        assert_eq!((cx.text(*inside), inside.own_line), ("# two", false));
        assert_eq!(cx.comments().len(), 2);
        assert_eq!(cx.line_text(cx.line(node.span().end)), "  3)");
        let parsed = cx.parse("1 + 1").unwrap();
        assert!(parsed.root().unwrap().is_binary_operation());
        assert!(cx.parse("1 +").is_none());
        let at = Span::new(0, 5);
        let offense = Offense {
            at,
            message: "done".into(),
            severity: Some(Severity::Error),
        };
        cx.report(offense, |_, _| {});
    }
}

#[test]
fn a_cop_can_read_the_whole_file() {
    let cops = vec![ActiveCop::plain("T/Reader", Reader)];
    let report = lint(cops, "# one\nfoo(2, # two\n  3)\n");
    assert_eq!(report.errors, []);
    assert_eq!(messages(&report), ["done"]);
    assert_eq!(report.offenses[0].severity, Severity::Error);
}

#[test]
fn a_cop_has_to_say_that_it_reads_tokens() {
    struct Forgets;
    impl Cop for Forgets {
        fn interests(&self) -> Interests {
            Interests::new()
        }
        fn on_start<'a>(&self, cx: &mut Cx<'a>) {
            cx.tokens();
        }
    }
    let report = lint(vec![ActiveCop::plain("T/Forgets", Forgets)], "1\n");
    let [error] = &report.errors[..] else {
        panic!("{:?}", report.errors)
    };
    assert!(error.message.starts_with("say `tokens()` in `interests`"));
}

#[test]
fn calls_are_counted_by_cop_and_only_where_it_applies() {
    let cops = || {
        vec![
            ActiveCop::plain("T/Echo", Echo(Interests::new().kinds(&[Kind::Int]))),
            ActiveCop::plain("T/Hooks", Hooks),
        ]
    };
    let (_, calls) = lint_with(cops(), "1\n2\n", |_, _, _| false);
    // Hooks also overrides `on_start` and `on_end`.
    assert_eq!(calls, [2, 4]);

    let mut cops = cops();
    cops[1].id = 7;
    let plan = Plan::new(cops);
    let mut worker = Worker::default();
    worker.parse("t.rb", "1".into(), RUBY, false).unwrap();
    worker.scan(&plan, &|id| id != 7, &|_, _, _| false);
    assert_eq!(worker.calls(), [1, 0]);
}

#[test]
fn files_in_parallel_keep_their_order_and_can_stop() {
    let plan = Plan::new(vec![ActiveCop::plain("T/Quotes", Quotes)]);
    let files: Vec<String> = (0..40).map(|n| "'a'\n".repeat(n)).collect();
    let run = |until: usize| {
        let mut counts = Vec::new();
        in_parallel(
            &files,
            4,
            |worker, file| {
                worker
                    .parse("t.rb", file.clone().into(), RUBY, false)
                    .unwrap();
                let report = worker.scan(&plan, &|_| true, &|_, _, _| false);
                report.offenses.len() - 1
            },
            |i, count| {
                assert_eq!(i, counts.len());
                counts.push(count.unwrap());
                if i == until {
                    return ControlFlow::Break(());
                }
                ControlFlow::Continue(())
            },
        );
        counts
    };
    assert_eq!(run(99), (0..40).collect::<Vec<_>>());
    assert_eq!(run(2), [0, 1, 2]);
}

/// Recorded from RuboCop 1.93.0 with `script/tree/syntax.rb`.
#[test]
fn syntax_errors_match_rubocop() {
    let recorded = include_str!("syntax.txt");
    let mut worker = Worker::default();
    let mut cases = 0;
    for case in recorded
        .split("\n\n")
        .filter(|case| !case.trim().is_empty())
    {
        let mut lines = case.trim().lines();
        let source = lines.next().unwrap().replace("\\n", "\n");
        let failure = worker
            .parse("t.rb", source.clone().into(), RUBY, false)
            .err()
            .unwrap();
        let report = worker.failed(&failure, RUBY, &|_, _, _| false).unwrap();
        let ours = report.offenses.iter().map(|o| {
            let at = o.at;
            format!(
                "{}:{}-{}:{} {} {}",
                at.start_line,
                at.start_column,
                at.last_line,
                at.last_column,
                o.severity.name(),
                o.message.replace('\n', "\\n")
            )
        });
        let ours: Vec<String> = ours.collect();
        assert_eq!(ours, lines.collect::<Vec<_>>(), "{source:?}");
        cases += 1;
    }
    assert!(cases > 20);
}

/// Prism lists those in a heredoc first, and the lookups by place and line search.
#[test]
fn comments_around_heredocs_are_in_source_order() {
    let code = "# 1\na(<<~A, <<~B) # 2\n  #{b # 3\n  }\nA\n  #{\n  # 4\n  c}\nB\n# 5\n";
    let source = Source::new("a.rb", code.into()).unwrap();
    let mut ast = Ast::default();
    ast.parse(source, RubyVersion(3, 4), false).unwrap();
    let comments = ast.comments().iter().map(|it| ast.source().slice(*it));
    assert_eq!(
        comments.collect::<Vec<_>>(),
        ["# 1", "# 2", "# 3", "# 4", "# 5"]
    );
}
