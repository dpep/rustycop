//! Adapted from RuboCop's `style/reduce_to_hash.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::{byte_at, only, two_parameters};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ReduceToHash", |_| Ok(ReduceToHash)).min_ruby(2, 6)
}

struct ReduceToHash;

impl Cop for ReduceToHash {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["each_with_object", "inject", "reduce"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some(build) = Build::of(block) else {
            return;
        };
        let parts = [build.key, build.value];
        let uses_hash = |part: Node<'_>| {
            let mut nodes = part.each_node();
            nodes.any(|it| it.kind() == Kind::Lvar && it.name() == Some(build.hash))
        };
        let has_another = |part: Node<'_>| {
            let calls = part.each_node().filter(|it| it.kind().is_call());
            calls
                .filter_map(Node::block_node)
                .any(|it| Build::of(it).is_some())
        };
        let has_heredoc = |part: Node<'_>| part.is_heredoc() || part.heredocs().next().is_some();
        if parts.into_iter().any(|it| uses_hash(it) || has_another(it))
            || build.renumbers(block) && parts.into_iter().any(has_heredoc)
        {
            return;
        }
        let method = block.method_name().unwrap_or_default();
        let selector = block
            .send_node()
            .and_then(|call| Some((call, call.selector()?)));
        let Some((call, selector)) = selector else {
            return;
        };
        let message = format!("Use `to_h {{ ... }}` instead of `{method}`.");
        cx.offense_with_fix(selector, message, |fixer, cx| {
            fixer.replace(selector.to(call.span()), "to_h");
            if let Some(args) = block.args() {
                fixer.replace(args, format!("|{}|", build.element));
            }
            correct_body(fixer, block, &build, cx);
        });
    }
}

/// A block that does nothing but put pairs in a hash
struct Build<'a> {
    /// The names of its parameters
    element: &'a str,
    hash: &'a str,
    /// `hash[key] = value`
    assignment: Node<'a>,
    key: Node<'a>,
    value: Node<'a>,
    /// The `hash` that `inject` needs after it
    result: Option<Node<'a>>,
}

impl<'a> Build<'a> {
    fn of(block: Node<'a>) -> Option<Self> {
        let call = block.send_node()?;
        let is_inject = match call.method_name()? {
            "each_with_object" => false,
            "inject" | "reduce" => true,
            _ => return None,
        };
        let start = only(call.arguments()).filter(|it| it.kind() == Kind::Hash)?;
        let (first, second) = two_parameters(block)?;
        let (element, hash) = match is_inject {
            true => (second, first),
            false => (first, second),
        };
        let is_hash = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(hash);
        let body = block.body()?;
        let (assignment, result) = match is_inject {
            true => {
                let mut statements = body.children();
                let assignment = statements.next().filter(|_| body.kind() == Kind::Begin)?;
                (
                    assignment,
                    Some(only(statements).filter(|it| is_hash(*it))?),
                )
            }
            false => (body, None),
        };
        let is_assignment = assignment.kind() == Kind::Send
            && assignment.is_method("[]=")
            && assignment.receiver().is_some_and(is_hash);
        let mut arguments = assignment.arguments();
        let (key, value) = (arguments.next()?, arguments.next()?);
        (is_assignment && start.children().is_empty() && arguments.is_empty()).then_some(Self {
            element,
            hash,
            assignment,
            key,
            value,
            result,
        })
    }

    /// The pair that `inject` calls `_2` is the `_1` of `to_h`.
    fn renumbers(&self, block: Node<'_>) -> bool {
        self.result.is_some() && block.kind() == Kind::Numblock
    }
}

fn correct_body(fixer: &mut Fixer, block: Node<'_>, build: &Build<'_>, cx: &Cx<'_>) {
    let source = |part: Node<'_>| {
        let source = element_source(part);
        match build.renumbers(block) {
            true => source.replace("_2", "_1"),
            false => source,
        }
    };
    let pair = format!("[{}, {}]", source(build.key), source(build.value));
    fixer.replace(build.assignment, pair);
    if let Some(result) = build.result {
        fixer.remove(accumulator_range(result.span(), cx));
    }
}

fn element_source(part: Node<'_>) -> String {
    let source = part.source();
    if is_command(part) || part.is_assignment() || part.kind() == Kind::Rescue {
        format!("({source})")
    } else if part.kind() == Kind::Array && !part.is_bracketed() {
        format!("[{source}]")
    } else {
        source.to_owned()
    }
}

/// `command_call?`
fn is_command(part: Node<'_>) -> bool {
    let call = part.send_node().unwrap_or(part);
    (call.kind().is_call() || matches!(call.kind(), Kind::Super | Kind::Yield))
        && call.has_arguments()
        && !call.is_parenthesized()
        && !call.is_operator_method()
        && !call.is_setter_method()
}

/// The `hash` at the end, with what separates it from the statement before
fn accumulator_range(result: Span, cx: &Cx<'_>) -> Span {
    let left = Space {
        side: Side::Left,
        ..Space::default()
    };
    let range = with_surrounding_space(cx, result, left);
    if range.start == 0 || byte_at(cx, range.start - 1) != Some(b';') {
        return range;
    }
    let range = Span::new(range.start - 1, range.end);
    let newlines = false;
    with_surrounding_space(cx, range, Space { newlines, ..left })
}
