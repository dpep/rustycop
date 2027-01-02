//! Our trees and node methods against RuboCop's, for the snippets here.
//! `script/tree/record.sh` writes the `.tree` and `.views` files;
//! `script/tree/compare.sh` compares the trees of whole projects.

use rustycop::dev::{Ast, RubyVersion, Source, dump};
use rustycop::plugin::{Kind, Node, Span};
use std::path::Path;

/// Calls `check` with each snippet's name, tree, and recording.
fn each_snippet(recording: &str, check: impl Fn(&str, &Ast, &str)) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut ast = Ast::default();
    let mut seen = 0;
    for entry in root.join("tests/tree").read_dir().unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "rb") {
            continue;
        }
        let name = path.strip_prefix(root).unwrap().to_str().unwrap();
        let source = Source::new(name, std::fs::read(&path).unwrap()).unwrap();
        ast.parse(source, RubyVersion(4, 0), false).unwrap();
        let expected = std::fs::read_to_string(path.with_extension(recording)).unwrap();
        check(name, &ast, &expected);
        seen += 1;
    }
    assert!(seen > 5);
}

fn assert_lines(name: &str, ours: &str, expected: &str) {
    let lines = ours.lines().zip(expected.lines());
    let wrong: Vec<String> = lines
        .filter(|(ours, expected)| ours != expected)
        .map(|(ours, expected)| format!("  ours    {ours}\n  RuboCop {expected}\n"))
        .collect();
    assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
    assert_eq!(ours.lines().count(), expected.lines().count(), "{name}");
}

#[test]
fn trees_match_rubocop() {
    each_snippet("tree", |name, ast, expected| {
        assert_lines(name, &dump(ast), expected);
    });
}

#[test]
fn node_methods_match_rubocop() {
    each_snippet("views", |name, ast, expected| {
        let nodes = ast.root().into_iter().flat_map(Node::each_node);
        let lines: Vec<String> = nodes.map(|node| views(ast, node)).collect();
        assert_lines(name, &lines.join("\n"), expected);
    });
}

#[test]
fn blocks_are_those_of_a_walk() {
    each_snippet("tree", |name, ast, _| {
        for node in ast.root().into_iter().flat_map(Node::each_node) {
            let walked = node.descendants().filter(|it| it.kind() == Kind::Block);
            assert!(
                node.blocks().map(Node::id).eq(walked.map(Node::id)),
                "{name}"
            );
        }
    });
}

/// In the format and order of `script/tree/views.rb`.
fn views(ast: &Ast, node: Node<'_>) -> String {
    let mut line = format!("{} {}", node.show(ast).unwrap(), node.kind().name());
    // Blocks don't have these in RuboCop, but the question makes sense.
    let block = node.kind().is_any_block();
    let answers = [
        ("receiver", node.receiver().show(ast)),
        ("method_name", node.method_name().show(ast)),
        ("selector", node.selector().show(ast)),
        ("arguments", node.arguments().collect::<Vec<_>>().show(ast)),
        ("first_argument", node.first_argument().show(ast)),
        ("last_argument", node.last_argument().show(ast)),
        (
            "has_splat_argument",
            (!block && node.has_splat_argument()).show(ast),
        ),
        (
            "has_block_argument",
            (!block && node.has_block_argument()).show(ast),
        ),
        ("is_parenthesized", node.is_parenthesized().show(ast)),
        ("body", node.body().show(ast)),
        ("condition", node.condition().show(ast)),
        ("is_modifier_form", node.is_modifier_form().show(ast)),
        ("has_then", node.has_then().show(ast)),
        ("has_do", node.has_do().show(ast)),
        ("has_else", node.has_else().show(ast)),
        ("branches", node.branches().show(ast)),
        ("else_branch", node.else_branch().show(ast)),
        ("is_value_used", node.is_value_used().show(ast)),
        ("is_guard_clause", node.is_guard_clause().show(ast)),
        ("block_node", node.block_node().show(ast)),
        ("is_macro", node.is_macro().show(ast)),
        (
            "is_bare_access_modifier",
            node.is_bare_access_modifier().show(ast),
        ),
        (
            "is_non_bare_access_modifier",
            node.is_non_bare_access_modifier().show(ast),
        ),
        ("def_modifier", node.def_modifier().show(ast)),
        ("is_setter_method", node.is_setter_method().show(ast)),
        ("is_command_call", node.is_command_call().show(ast)),
        ("is_dot", node.is_dot().show(ast)),
        ("is_double_colon", node.is_double_colon().show(ast)),
        ("is_safe_navigation", node.is_safe_navigation().show(ast)),
        ("is_implicit_call", node.is_implicit_call().show(ast)),
        ("is_unary_operation", node.is_unary_operation().show(ast)),
        ("is_binary_operation", node.is_binary_operation().show(ast)),
        (
            "is_arithmetic_operation",
            node.is_arithmetic_operation().show(ast),
        ),
        ("is_prefix_not", node.is_prefix_not().show(ast)),
        ("is_prefix_bang", node.is_prefix_bang().show(ast)),
        ("is_chained", node.is_chained().show(ast)),
        ("is_argument", node.is_argument().show(ast)),
        ("is_operator_method", node.is_operator_method().show(ast)),
        (
            "is_comparison_method",
            node.is_comparison_method().show(ast),
        ),
        (
            "is_assignment_method",
            node.is_assignment_method().show(ast),
        ),
        ("is_predicate_method", node.is_predicate_method().show(ast)),
        ("is_bang_method", node.is_bang_method().show(ast)),
        (
            "is_camel_case_method",
            node.is_camel_case_method().show(ast),
        ),
        ("send_node", node.send_node().show(ast)),
        ("has_braces", node.has_braces().show(ast)),
        ("has_keywords", node.has_keywords().show(ast)),
        (
            "is_multiline",
            (node.has_span() && node.is_multiline()).show(ast),
        ),
        ("is_lambda", node.is_lambda().show(ast)),
        ("is_lambda_literal", node.is_lambda_literal().show(ast)),
        ("is_proc", node.is_proc().show(ast)),
        (
            "is_class_constructor",
            node.is_class_constructor().show(ast),
        ),
        ("is_endless", node.is_endless().show(ast)),
        (
            "is_argument_forwarding",
            node.is_argument_forwarding().show(ast),
        ),
        ("default_value", node.default_value().show(ast)),
        ("namespace", node.namespace().show(ast)),
        ("const_name", node.const_name().show(ast)),
        ("assignments", node.assignments().show(ast)),
        ("is_if", node.is_if().show(ast)),
        ("is_unless", node.is_unless().show(ast)),
        ("is_elsif", node.is_elsif().show(ast)),
        ("is_ternary", node.is_ternary().show(ast)),
        ("if_branch", node.if_branch().show(ast)),
        (
            "is_elsif_conditional",
            node.is_elsif_conditional().show(ast),
        ),
        (
            "when_branches",
            node.when_branches().collect::<Vec<_>>().show(ast),
        ),
        (
            "in_pattern_branches",
            node.in_pattern_branches().collect::<Vec<_>>().show(ast),
        ),
        (
            "conditions",
            node.conditions().collect::<Vec<_>>().show(ast),
        ),
        ("pattern", node.pattern().show(ast)),
        (
            "resbody_branches",
            node.resbody_branches().collect::<Vec<_>>().show(ast),
        ),
        (
            "exceptions",
            node.exceptions().collect::<Vec<_>>().show(ast),
        ),
        ("exception_variable", node.exception_variable().show(ast)),
        ("rescue_node", node.rescue_node().show(ast)),
        ("ensure_node", node.ensure_node().show(ast)),
        ("ensure_branch", node.ensure_branch().show(ast)),
        ("is_logical_operator", node.is_logical_operator().show(ast)),
        (
            "is_semantic_operator",
            node.is_semantic_operator().show(ast),
        ),
        ("is_single_quoted", node.is_single_quoted().show(ast)),
        ("is_double_quoted", node.is_double_quoted().show(ast)),
        (
            "is_character_literal",
            node.is_character_literal().show(ast),
        ),
        ("is_heredoc", node.is_heredoc().show(ast)),
        ("is_percent_literal", node.is_percent_literal().show(ast)),
        ("has_square_brackets", node.has_square_brackets().show(ast)),
        ("is_bracketed", node.is_bracketed().show(ast)),
        ("pairs", node.pairs().collect::<Vec<_>>().show(ast)),
        ("key", node.key().show(ast)),
        ("pair_value", node.pair_value().show(ast)),
        ("has_hash_rocket", node.has_hash_rocket().show(ast)),
        ("has_colon", node.has_colon().show(ast)),
        ("is_value_omission", node.is_value_omission().show(ast)),
        ("regopt", node.regopt().show(ast)),
        ("is_slash_literal", node.is_slash_literal().show(ast)),
        ("range_begin", node.range_begin().show(ast)),
        ("range_end", node.range_end().show(ast)),
        ("identifier", node.identifier().show(ast)),
        ("parent_class", node.parent_class().show(ast)),
        ("operator", node.operator().show(ast)),
        ("rhs", node.rhs().show(ast)),
        ("sibling_index", node.sibling_index().show(ast)),
        ("is_literal", node.is_literal().show(ast)),
        ("is_basic_literal", node.kind().is_basic_literal().show(ast)),
        (
            "is_truthy_literal",
            node.kind().is_truthy_literal().show(ast),
        ),
        (
            "is_mutable_literal",
            node.kind().is_mutable_literal().show(ast),
        ),
        ("is_assignment", node.is_assignment().show(ast)),
        ("is_conditional", node.kind().is_conditional().show(ast)),
        (
            "first_line",
            node.has_span().then(|| node.first_line()).show(ast),
        ),
        (
            "last_line",
            node.has_span().then(|| node.last_line()).show(ast),
        ),
    ];
    for (name, answer) in answers {
        if let Some(answer) = answer {
            line += &match answer.as_str() {
                "true" => format!(" {name}"),
                _ => format!(" {name}={answer}"),
            };
        }
    }
    line
}

/// An answer as `views.rb` prints it, or `None` if it leaves it out.
trait Show {
    fn show(&self, ast: &Ast) -> Option<String>;
}

impl Show for bool {
    fn show(&self, _: &Ast) -> Option<String> {
        self.then(|| "true".into())
    }
}

impl Show for Node<'_> {
    fn show(&self, ast: &Ast) -> Option<String> {
        let mut nodes = ast.root()?.each_node();
        nodes.position(|node| node.is(*self)).map(|i| i.to_string())
    }
}

impl Show for Span {
    fn show(&self, ast: &Ast) -> Option<String> {
        let char = |offset| ast.source().char_offset(offset);
        Some(format!("{}-{}", char(self.start), char(self.end)))
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self, ast: &Ast) -> Option<String> {
        self.as_ref()?.show(ast)
    }
}

impl<T: Show> Show for Vec<T> {
    fn show(&self, ast: &Ast) -> Option<String> {
        let show = |item: &T| item.show(ast).unwrap_or("nil".into());
        let items: Vec<String> = self.iter().map(show).collect();
        (!items.is_empty()).then(|| format!("[{}]", items.join(",")))
    }
}

macro_rules! show_as_text {
    ($($type:ty)*) => {
        $(impl Show for $type {
            fn show(&self, _: &Ast) -> Option<String> {
                Some(self.to_string())
            }
        })*
    };
}

show_as_text!(&str String usize u32);

#[test]
fn siblings_are_next_to_each_other() {
    each_snippet("tree", |name, ast, _| {
        for node in ast.root().into_iter().flat_map(Node::each_node) {
            let children: Vec<Node<'_>> = node.children().collect();
            let left = children.iter().map(|child| child.left_sibling());
            let expected = std::iter::once(None).chain(children.iter().map(|n| Some(n.id())));
            assert!(
                left.map(|n| n.map(Node::id))
                    .eq(expected.take(children.len())),
                "{name} {node:?}"
            );
        }
    });
}

/// Walking from the first child each time would take minutes here.
#[test]
fn a_left_sibling_is_found_without_passing_the_others() {
    let mut ast = Ast::default();
    let elements = 200_000;
    let source = format!("[{}]", "[1],".repeat(elements)).into_bytes();
    let source = Source::new("t.rb", source).unwrap();
    ast.parse(source, RubyVersion(4, 0), false).unwrap();
    let started = std::time::Instant::now();
    let left = ast
        .root()
        .unwrap()
        .children()
        .filter_map(Node::left_sibling);
    assert_eq!(left.count(), elements - 1);
    assert!(started.elapsed().as_secs() < 10);
}

#[test]
fn slots_count_as_many_as_they_give() {
    each_snippet("tree", |name, ast, _| {
        for node in ast.root().into_iter().flat_map(Node::each_node) {
            for given in 0..4 {
                let slots = || {
                    let mut slots = node.slots();
                    slots.by_ref().take(given).for_each(drop);
                    slots
                };
                let one_by_one = slots().fold(0, |count, _| count + 1);
                assert_eq!(slots().count(), one_by_one, "{name} {node:?} after {given}");
            }
        }
    });
}
