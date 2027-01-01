use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::reparsed_equivalence::{Oversized, Reparsed, verified_by_reparse};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, NodeId, Part, Span};

const MESSAGE: &str = "Do not use parentheses for method calls with no arguments.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MethodCallWithoutArgsParentheses", |config| {
        Ok(MethodCallWithoutArgsParentheses {
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct MethodCallWithoutArgsParentheses {
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

#[derive(Default)]
struct Candidates(Vec<NodeId>);

impl Cop for MethodCallWithoutArgsParentheses {
    fn interests(&self) -> Interests {
        Interests::new().every_call()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let text = cx.source().text().as_bytes();
        if text[node.span().end as usize - 1] != b')' || node.has_arguments() {
            return;
        }
        let Some(parentheses) = parentheses(node) else {
            return;
        };
        let name = node.method_name().unwrap_or_default();
        if node.is_camel_case_method()
            || node.is_implicit_call()
            || node.is_prefix_not()
            || node.parent().is_some_and(|p| p.kind() == Kind::Optarg)
            || self.methods.allow(name)
            || self.patterns.allow(name)
            || is_assigned_to_same_name(node, name)
            || is_it_in_block(node)
            || has_comment_on_lines(parentheses, cx)
        {
            return;
        }
        cx.state::<Candidates>().0.push(node.id());
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let found = std::mem::take(&mut cx.state::<Candidates>().0);
        let nodes: Vec<Node<'a>> = found.into_iter().map(|id| cx.node(id)).collect();
        for node in verified_by_reparse(cx, &nodes, Oversized::Report, &WithoutParentheses) {
            if let Some(parentheses) = parentheses(node) {
                cx.offense_with_fix(parentheses, MESSAGE, |fixer, _| fixer.remove(parentheses));
            }
        }
    }
}

struct WithoutParentheses;

impl Reparsed for WithoutParentheses {
    fn correct<'a>(&self, fixer: &mut Fixer, node: Node<'a>, _cx: &Cx<'a>) {
        if let Some(parentheses) = parentheses(node) {
            fixer.remove(parentheses);
        }
    }
}

fn parentheses(node: Node<'_>) -> Option<Span> {
    let (begin, end) = (node.loc(Part::Begin)?, node.loc(Part::End)?);
    node.is_parenthesized().then(|| begin.to(end))
}

/// In `a = a()`, the method would be the variable.
fn is_assigned_to_same_name(node: Node<'_>, name: &str) -> bool {
    use Kind::*;
    if node.receiver().is_some() {
        return false;
    }
    let mut assignments = node.ancestors().filter(|a| a.is_any(Kind::ASSIGNMENTS));
    assignments.any(|assignment| match assignment.kind() {
        Masgn => {
            let targets = assignment.assignments().into_iter();
            let mut targets = targets.filter(|target| target.kind() != Send);
            targets.any(|target| {
                // RuboCop fails here, too.
                assert!(target.kind() != Splat, "an anonymous splat has no name");
                target.name() == Some(name)
            })
        }
        OpAsgn | OrAsgn | AndAsgn if assignment.lhs().is_some_and(|lhs| lhs.kind().is_call()) => {
            false
        }
        _ => assignment.name() == Some(name),
    })
}

/// Without its parentheses, `it` would be the block's parameter.
fn is_it_in_block(node: Node<'_>) -> bool {
    if !node.is_command("it") || node.has_block() {
        return false;
    }
    let block = node.ancestors().find(|a| a.kind().is_any_block());
    block.is_some_and(|block| block.args().is_none_or(|args| !args.has_span()))
}

/// Anywhere on them, not just between the parentheses.
fn has_comment_on_lines(at: Span, cx: &Cx<'_>) -> bool {
    !cx.comments().is_empty()
        && (cx.line(at.start)..=cx.line(at.end)).any(|line| cx.comment_on_line(line).is_some())
}
