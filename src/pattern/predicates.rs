//! The methods ending in `?` that a pattern can ask of a node, name or value.
//!
//! They answer as rubocop-ast's do (MIT, Copyright (c) Bozhidar Batsov and
//! contributors). Where Ruby would raise because the receiver has no such
//! method, as in `:foo.literal?`, the answer is no.

use super::Arg;
use super::kinds::{KindSet, types_named};
use crate::tree::{Kind, Literal, Node, Part, Slot};

#[derive(Clone, Copy)]
pub(super) enum Predicate {
    /// Only the type decides.
    Kinds(KindSet),
    Nil,
    Node(fn(Node<'_>) -> bool),
    /// Asks a name, a value or a node, with arguments.
    Any {
        arguments: (usize, usize),
        test: for<'a> fn(Slot<'a>, &[Arg<'_, 'a>]) -> bool,
    },
}

/// Names whose answer only depends on the type.
fn by_kind(name: &str) -> Option<KindSet> {
    use Kind::*;
    Some(match name {
        "assignment?" => return None,
        "basic_conditional?" => KindSet::of(&[If, While, Until]),
        "basic_literal?" => KindSet::where_(Kind::is_basic_literal),
        "conditional?" => KindSet::where_(Kind::is_conditional),
        "equals_asgn?" => KindSet::of(Kind::EQUALS_ASGN),
        "falsey_literal?" => KindSet::where_(Kind::is_falsey_literal),
        "immutable_literal?" => {
            KindSet::where_(|kind| kind.is_literal() && !kind.is_mutable_literal())
        }
        "literal?" => KindSet::where_(Kind::is_literal),
        "loop_keyword?" => KindSet::of(Kind::LOOP),
        "mutable_literal?" => KindSet::where_(Kind::is_mutable_literal),
        "operator_keyword?" => KindSet::of(&[And, Or]),
        "post_condition_loop?" => KindSet::of(&[WhilePost, UntilPost]),
        "reference?" => KindSet::of(&[NthRef, BackRef]),
        "shorthand_asgn?" => KindSet::of(Kind::SHORTHAND_ASGN),
        "truthy_literal?" => KindSet::where_(Kind::is_truthy_literal),
        "variable?" => KindSet::of(Kind::VARIABLE),
        _ => return types_named(name.strip_suffix("_type?")?),
    })
}

type OfNode = (&'static str, fn(Node<'_>) -> bool);

/// Questions about a node that take no argument.
const NODE: &[OfNode] = &[
    ("absolute?", |node| is_absolute(node) == Some(true)),
    ("access_modifier?", |node| node.is_access_modifier()),
    ("argument?", |node| node.is_argument()),
    ("argument_forwarding?", |node| node.is_argument_forwarding()),
    ("arguments?", |node| node.has_arguments()),
    ("arithmetic_operation?", |node| {
        node.is_arithmetic_operation()
    }),
    ("assignment?", |node| node.is_assignment()),
    ("assignment_method?", |node| node.is_assignment_method()),
    ("assignment_or_similar?", |node| {
        node.kind().is_assignment() || node.is_assignment() || is_shovel(node)
    }),
    ("bang_method?", |node| node.is_bang_method()),
    ("bare_access_modifier?", |node| {
        node.is_bare_access_modifier()
    }),
    ("binary_operation?", |node| node.is_binary_operation()),
    ("block_argument?", |node| node.has_block_argument()),
    ("block_literal?", |node| node.has_block()),
    ("braces?", |node| node.has_braces()),
    ("bracketed?", |node| node.is_bracketed()),
    ("camel_case_method?", |node| node.is_camel_case_method()),
    ("chained?", |node| node.is_chained()),
    ("character_literal?", |node| node.is_character_literal()),
    ("class_constructor?", |node| node.is_class_constructor()),
    ("class_name?", |node| !is_screaming(node)),
    ("colon?", |node| node.has_colon()),
    ("command_call?", |node| node.is_command_call()),
    ("comparison_method?", |node| node.is_comparison_method()),
    ("const_receiver?", |node| receiver_is(node, Kind::Const)),
    ("default?", |node| {
        matches!(node.kind(), Kind::Optarg | Kind::Kwoptarg)
    }),
    ("do?", |node| node.has_do()),
    ("dot?", |node| node.is_dot()),
    ("double_colon?", |node| node.is_double_colon()),
    ("double_quoted?", |node| {
        is_string(node) && node.loc_is(Part::Begin, "\"")
    }),
    ("else?", |node| node.has_else()),
    ("elsif?", |node| node.is_elsif()),
    ("elsif_conditional?", |node| node.is_elsif_conditional()),
    ("empty_source?", |node| node.span().is_empty()),
    ("endless?", |node| node.is_endless()),
    ("guard_clause?", |node| node.is_guard_clause()),
    ("hash_rocket?", |node| node.has_hash_rocket()),
    ("heredoc?", |node| is_string(node) && node.is_heredoc()),
    ("if?", |node| node.is_if()),
    ("implicit_call?", |node| node.is_implicit_call()),
    ("interpolation?", |node| {
        node.kind() == Kind::Regexp && node.has_interpolation()
    }),
    ("keywords?", |node| node.has_keywords()),
    ("lambda?", |node| {
        node.is_lambda() || (node.is_command("lambda") && node.has_block())
    }),
    ("lambda_literal?", |node| node.is_lambda_literal()),
    ("lambda_or_proc?", |node| {
        node.is_proc() || node.is_lambda() || (node.is_command("lambda") && node.has_block())
    }),
    ("logical_operator?", |node| node.is_logical_operator()),
    ("macro?", |node| node.is_macro()),
    ("modifier_form?", |node| node.is_modifier_form()),
    ("module_name?", |node| !is_screaming(node)),
    ("multiline?", |node| {
        node.has_span() && !is_single_line(node)
    }),
    ("negation_method?", |node| node.is_negation_method()),
    ("non_bare_access_modifier?", |node| {
        node.is_non_bare_access_modifier()
    }),
    ("operator_method?", |node| node.is_operator_method()),
    ("parent?", |node| node.parent().is_some()),
    ("parenthesized?", |node| {
        !matches!(node.kind(), Kind::Begin) && node.loc_is(Part::End, ")")
    }),
    ("parenthesized_call?", |node| node.loc_is(Part::Begin, "(")),
    ("percent_literal?", |node| {
        (is_string(node) || node.kind() == Kind::Array) && node.is_percent_literal()
    }),
    ("predicate_method?", |node| node.is_predicate_method()),
    ("prefix_bang?", |node| node.is_prefix_bang()),
    ("prefix_not?", |node| node.is_prefix_not()),
    ("proc?", |node| node.is_proc()),
    ("recursive_basic_literal?", |node| {
        is_literal_throughout(node, Kind::is_basic_literal)
    }),
    ("recursive_literal?", |node| {
        is_literal_throughout(node, Kind::is_literal)
    }),
    ("relative?", |node| is_absolute(node) == Some(false)),
    ("rest_argument?", |node| node.has_splat_argument()),
    ("root?", |node| node.parent().is_none()),
    ("safe_navigation?", |node| node.is_safe_navigation()),
    ("self_receiver?", |node| receiver_is(node, Kind::SelfRef)),
    ("semantic_operator?", |node| node.is_semantic_operator()),
    ("setter_method?", |node| node.is_setter_method()),
    ("sign?", |node| {
        Kind::NUMERIC.contains(&node.kind()) && node.source().starts_with(['+', '-'])
    }),
    ("single_line?", |node| is_single_line(node)),
    ("single_quoted?", |node| {
        is_string(node) && node.loc_is(Part::Begin, "'")
    }),
    ("slash_literal?", |node| node.is_slash_literal()),
    ("special_modifier?", |node| {
        node.is_bare_access_modifier() && matches!(node.source(), "private" | "protected")
    }),
    ("splat_argument?", |node| node.has_splat_argument()),
    ("square_brackets?", |node| node.has_square_brackets()),
    ("ternary?", |node| node.is_ternary()),
    ("then?", |node| {
        matches!(node.kind(), Kind::If | Kind::When | Kind::InPattern) && node.has_then()
    }),
    ("unary_operation?", |node| node.is_unary_operation()),
    ("unless?", |node| node.is_unless()),
    ("value_omission?", |node| node.is_value_omission()),
    ("value_used?", |node| node.is_value_used()),
];

/// Ruby's own, on symbols, strings and numbers, and rubocop-ast's that take
/// an argument.
const ANY: &[Any] = &[
    ("blank?", (0, 0), |slot, _| is_blank(slot)),
    ("command?", (1, 1), |slot, args| {
        let named = |node: Node<'_>| !matches!(node.kind(), Kind::Def | Kind::Defs);
        node(slot)
            .is_some_and(|node| named(node) && node.receiver().is_none() && is_named(node, args[0]))
    }),
    ("empty?", (0, 0), |slot, _| is_empty(slot)),
    ("end_with?", (1, 4), |slot, args| {
        affix(slot, args, |text, end| text.ends_with(end))
    }),
    ("equal?", (1, 1), |slot, args| is_identical(slot, args[0])),
    ("even?", (0, 0), |slot, _| is_odd(slot) == Some(false)),
    ("global_const?", (1, 1), |slot, args| {
        let of = |node: Node<'_>| {
            let scope = node.namespace();
            node.kind() == Kind::Const && scope.is_none_or(|s| s.kind() == Kind::Cbase)
        };
        node(slot).is_some_and(|node| of(node) && is_named(node, args[0]))
    }),
    ("include?", (1, 1), |slot, args| {
        affix(slot, args, |text, part| {
            memchr::memmem::find(text, part).is_some()
        })
    }),
    ("match?", (1, 1), |slot, args| match (text(slot), args[0]) {
        (Some(text), Arg::Regex(regex)) => regex.is_match(text),
        _ => false,
    }),
    ("method?", (1, 1), |slot, args| {
        node(slot).is_some_and(|node| {
            let name = node.method_name();
            name.is_some_and(|name| args[0].accepts(Slot::Name(name)))
        })
    }),
    ("negative?", (0, 0), |slot, _| {
        number(slot).is_some_and(|n| n < 0.0)
    }),
    ("odd?", (0, 0), |slot, _| is_odd(slot) == Some(true)),
    ("positive?", (0, 0), |slot, _| {
        number(slot).is_some_and(|n| n > 0.0)
    }),
    ("present?", (0, 0), |slot, _| !is_blank(slot)),
    ("start_with?", (1, 4), |slot, args| {
        let by_regex = |arg: &Arg<'_, '_>| match (arg, text(slot)) {
            (Arg::Regex(regex), Some(text)) => {
                regex.find(text).is_some_and(|(start, _)| start == 0)
            }
            _ => false,
        };
        affix(slot, args, |text, start| text.starts_with(start)) || args.iter().any(by_regex)
    }),
    ("zero?", (0, 0), |slot, _| number(slot) == Some(0.0)),
];

type Any = (
    &'static str,
    (usize, usize),
    for<'a> fn(Slot<'a>, &[Arg<'_, 'a>]) -> bool,
);

/// What `name`, `?` included, asks.
pub(super) fn named(name: &str) -> Option<Predicate> {
    if name == "nil?" {
        return Some(Predicate::Nil);
    }
    if let Some(kinds) = by_kind(name) {
        return Some(Predicate::Kinds(kinds));
    }
    if let Some((_, test)) = NODE.iter().find(|(known, _)| *known == name) {
        return Some(Predicate::Node(*test));
    }
    let (_, arguments, test) = ANY.iter().find(|(known, ..)| *known == name)?;
    Some(Predicate::Any {
        arguments: *arguments,
        test: *test,
    })
}

/// Names for suggestions, without those of single types.
pub(super) fn names() -> impl Iterator<Item = &'static str> {
    let node = NODE.iter().map(|(name, _)| *name);
    let any = ANY.iter().map(|(name, ..)| *name);
    let by_kind = [
        "nil?",
        "literal?",
        "basic_literal?",
        "variable?",
        "conditional?",
    ];
    by_kind.into_iter().chain(node).chain(any)
}

fn node(slot: Slot<'_>) -> Option<Node<'_>> {
    match slot {
        Slot::Node(node) => Some(node),
        _ => None,
    }
}

fn text(slot: Slot<'_>) -> Option<&str> {
    match slot {
        Slot::Name(text) | Slot::Value(Literal::Str(text)) => Some(text),
        _ => None,
    }
}

fn is_odd(slot: Slot<'_>) -> Option<bool> {
    match slot {
        Slot::Value(Literal::Int(number)) => Some(number % 2 != 0),
        // The last digit decides in every base Ruby has.
        Slot::Value(Literal::BigInt(text)) => Some(text.as_bytes().last()? % 2 != 0),
        _ => None,
    }
}

fn number(slot: Slot<'_>) -> Option<f64> {
    match slot {
        Slot::Value(value) => super::value::as_f64(value),
        _ => None,
    }
}

fn affix<'a>(slot: Slot<'a>, args: &[Arg<'_, 'a>], test: fn(&[u8], &[u8]) -> bool) -> bool {
    let subject = match slot {
        Slot::Value(Literal::Bytes(bytes)) => bytes,
        _ => match text(slot) {
            Some(text) => text.as_bytes(),
            None => return false,
        },
    };
    let mut parts = args.iter().filter_map(Arg::text);
    parts.any(|part| test(subject, part.as_bytes()))
}

fn is_empty(slot: Slot<'_>) -> bool {
    match slot {
        Slot::Node(node) => {
            matches!(node.kind(), Kind::Args | Kind::Hash) && node.children().is_empty()
        }
        _ => text(slot) == Some(""),
    }
}

/// What `String#lstrip` removes.
fn is_space(c: char) -> bool {
    matches!(c, '\0' | '\t'..='\r' | ' ')
}

fn is_blank(slot: Slot<'_>) -> bool {
    match slot {
        Slot::Nil => true,
        Slot::Node(_) => is_empty(slot),
        Slot::Value(_) => text(slot).is_some_and(|text| text.chars().all(is_space)),
        Slot::Name(name) => name.is_empty(),
    }
}

fn is_identical<'a>(slot: Slot<'a>, arg: Arg<'_, 'a>) -> bool {
    match (slot, arg) {
        (Slot::Node(a), Arg::Slot(Slot::Node(b))) => a.is(b),
        (Slot::Node(_), _) => false,
        (slot, arg) => arg.accepts(slot),
    }
}

/// Whether a method or constant has the name that an argument gives, as a
/// symbol or as a string.
fn is_named<'a>(node: Node<'a>, arg: Arg<'_, 'a>) -> bool {
    let name = node.method_name().or_else(|| node.name());
    name.is_some_and(|name| match arg {
        Arg::Slot(given) => text(given) == Some(name),
        arg => arg.accepts(Slot::Name(name)),
    })
}

fn is_string(node: Node<'_>) -> bool {
    Kind::ANY_STR.contains(&node.kind())
}

/// `<<` with a receiver or without.
fn is_shovel(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.is_method("<<")
}

fn receiver_is(node: Node<'_>, kind: Kind) -> bool {
    node.receiver()
        .is_some_and(|receiver| receiver.kind() == kind)
}

/// Not a class or module's name: it has no lowercase letter.
fn is_screaming(node: Node<'_>) -> bool {
    let lower = |name: &str| name.contains(char::is_lowercase);
    !matches!(node.kind(), Kind::Const | Kind::Casgn) || !node.name().is_some_and(lower)
}

/// A block is on one line when its delimiters are.
fn is_single_line(node: Node<'_>) -> bool {
    if node.kind().is_any_block() {
        node.is_single_line_block()
    } else {
        node.has_span() && node.is_single_line()
    }
}

/// Whether a constant starts with `::`. `None` if it isn't one.
fn is_absolute(node: Node<'_>) -> Option<bool> {
    let mut scope = matches!(node.kind(), Kind::Const | Kind::Casgn).then(|| node.namespace())?;
    while let Some(outer) = scope.filter(|scope| scope.kind() == Kind::Const) {
        scope = outer.namespace();
    }
    Some(scope.is_some_and(|scope| scope.kind() == Kind::Cbase))
}

fn is_literal_throughout(node: Node<'_>, is_literal: fn(Kind) -> bool) -> bool {
    let all = |mut nodes: crate::tree::Children<'_>| {
        nodes.all(|node| is_literal_throughout(node, is_literal))
    };
    use Kind::*;
    match node.kind() {
        Send => {
            let operator = ["==", "===", "!=", "<=", ">=", ">", "<", "*", "!", "<=>"];
            node.method_name()
                .is_some_and(|name| operator.contains(&name))
                && node.receiver().is_some()
                && all(node.children())
        }
        And | Or | Begin | Pair | Dstr | Xstr | Dsym | Array | Hash | Irange | Erange | Regexp => {
            all(node.children())
        }
        kind => is_literal(kind),
    }
}
