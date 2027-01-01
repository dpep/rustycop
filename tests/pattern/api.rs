//! What a cop's author sees: captures, supplied values, and mistakes.

use super::harness::with_nodes;
use rustycop::dev::Ast;
use rustycop::plugin::{Arg, Function, Literal, Node, Pattern, Slot};

/// What `run` returns for the first node of `text` that it returns something for.
fn first<R>(text: &str, run: impl Fn(Node) -> Option<R>) -> Option<R> {
    let mut ast = Ast::default();
    let found = with_nodes(&mut ast, text, |nodes, _| {
        nodes.iter().copied().find_map(run)
    });
    found.unwrap_or_else(|| panic!("{text} does not parse"))
}

fn matches(pattern: &Pattern, text: &str) -> bool {
    first(text, |node| pattern.matches(node).then_some(())).is_some()
}

#[test]
fn captures_come_typed() {
    static CALL: Pattern = Pattern::new("(send $_ $_ $... ${int sym})");
    let found = first("a.foo(1, b, :c)", |node| {
        let (receiver, name, rest, last) =
            CALL.captures::<(Option<Node>, &str, Vec<Node>, Node)>(node)?;
        let rest: Vec<_> = rest.iter().map(|node| node.source()).collect();
        Some(format!(
            "{} {name} {rest:?} {}",
            receiver?.source(),
            last.source()
        ))
    });
    assert_eq!(found.unwrap(), r#"a foo ["1", "b"] :c"#);

    static VALUE: Pattern = Pattern::new("({int str sym} $_)");
    let value = |text| {
        first(text, |node| {
            VALUE.captures::<Slot>(node).map(|slot| format!("{slot:?}"))
        })
    };
    assert!(value("1").unwrap().contains('1'));
    assert!(
        first(":a", |node| VALUE
            .captures::<&str>(node)
            .map(|name| assert_eq!(name, "a")))
        .is_some()
    );
    assert!(
        first("7", |node| VALUE
            .captures::<i64>(node)
            .map(|n| assert_eq!(n, 7)))
        .is_some()
    );
    let is_x = |node: Node<'_>| {
        VALUE
            .captures::<Literal>(node)
            .map(|it| matches!(it, Literal::Str("x")))
    };
    assert_eq!(first("'x'", is_x), Some(true));
}

#[test]
#[should_panic(expected = "capture 1 is nil, not a Node")]
fn nil_needs_an_option() {
    static CALL: Pattern = Pattern::new("(send $_ :foo)");
    first("foo", |node| CALL.captures::<Node>(node).map(|_| ()));
}

/// Even when nothing matches, or the mistake would be found in production.
#[test]
#[should_panic(expected = "captures 2 things, not 1")]
fn the_number_of_captures_is_checked() {
    static CALL: Pattern = Pattern::new("(send $_ $_)");
    first("1", |node| CALL.captures::<Node>(node).map(|_| ()));
}

#[test]
fn functions_get_what_is_in_their_place() {
    fn is_loud(slot: Slot<'_>, args: &[Arg<'_, '_>]) -> bool {
        let suffix = args.first().and_then(Arg::text).unwrap_or("!");
        matches!(slot, Slot::Name(name) if name.ends_with(suffix))
    }
    static ROUTES: Pattern = Pattern::new("(send (const nil? :Rails) %1)");
    static PATTERN: Pattern = Pattern::with_functions(
        "(send {nil? #routes?(:app)} #loud?(\"_bang\"))",
        &[
            ("loud?", Function::Rust(is_loud)),
            ("routes?", Function::Pattern(&ROUTES)),
        ],
    );
    assert!(matches(&PATTERN, "Rails.app.draw_bang"));
    assert!(matches(&PATTERN, "draw_bang"));
    assert!(!matches(&PATTERN, "Rails.env.draw_bang"));
    assert!(!matches(&PATTERN, "Rails.app.draw!"));
}

#[test]
fn supplied_values() {
    static PATTERN: Pattern = Pattern::new("(send %1 {%name NAMES} ...)");
    let names = ["bar", "baz"];
    let found = |text| {
        first(text, |node| {
            let is_int = |slot: Slot<'_>| matches!(slot, Slot::Node(node) if node.source() == "1");
            let supplied = [
                ("1", Arg::Test(&is_int)),
                ("name", Arg::Name("foo")),
                ("NAMES", Arg::Names(&names)),
            ];
            PATTERN.with(&supplied).matches(node).then_some(())
        })
        .is_some()
    };
    assert!(found("1.foo") && found("1.baz(2)"));
    assert!(!found("1.qux") && !found("2.foo"));
}

#[test]
#[should_panic(expected = "the pattern needs `name`, which was not supplied")]
fn nothing_may_be_missing() {
    static PATTERN: Pattern = Pattern::new("(send _ %name)");
    matches(&PATTERN, "1");
}

#[test]
fn mistakes_say_what_and_where() {
    let errors = [
        "(send nil? :foo",
        "(send nil? :foo))",
        "(sned nil? :foo)",
        "(send nil :foo?) (int 1)",
        "(send _ foo)",
        "(send _ nul?)",
        "(send ${:a | :b $_} ...)",
        "(send {(lvar _x) | nil?} _ _x)",
        "(send _ nil?(1))",
        "(send _ int?)",
        "((send ...) :foo)",
        "(<send int> ...)",
        "(send _ :[] \"a)",
        "(send _ /(/)",
        "(send _ !)",
        "(send\n  _\n  {})",
        "",
    ];
    let text: Vec<String> = errors
        .iter()
        .map(|text| format!("{}\n", Pattern::parse(*text).unwrap_err()))
        .collect();
    let expected = include_str!("errors.txt");
    assert_eq!(text.join("\n"), expected, "\n{}", text.join("\n"));
}

#[test]
fn warns_of_what_cannot_match() {
    let warnings = |text: &str| -> Vec<String> {
        let pattern = Pattern::parse(text).unwrap();
        pattern
            .warnings()
            .iter()
            .map(|w| format!("{}: {}", &text[w.at.clone()], w.message))
            .collect()
    };
    assert_eq!(warnings("(send nil? :foo (int 1))"), [""; 0]);
    let texts = [
        "(send :foo)",
        "(send (sym :a) str)",
        "(int :a)",
        "(ident _)",
    ];
    let expected = [
        "(send :foo): never matches: `send` nodes have 2 or more children, not 1",
        "str: never matches: child 2 of `send` is a symbol",
        ":a: never matches: child 1 of `int` is a value",
        "ident: RuboCop's trees never contain `ident` nodes",
    ];
    for (text, expected) in texts.iter().zip(expected) {
        assert_eq!(warnings(text), [expected]);
    }
}

#[test]
fn says_when_it_has_to_be_tried_everywhere() {
    let broad = |text: &str| Pattern::parse(text).unwrap().is_broad();
    for text in [
        "(send _ :foo ...)",
        "{(int 1) str}",
        "[!^begin (send _ {:a :b})]",
        "(hash ...)",
    ] {
        assert_eq!(broad(text), None, "{text}");
    }
    for text in ["_", "!send", "(_ :foo)", "(send ...)", "(send _ /foo/)"] {
        assert!(broad(text).is_some(), "{text}");
    }
}
