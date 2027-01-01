//! `lambda { |a| b }` for `->(a) { b }`: RuboCop's `LambdaLiteralToMethodCorrector`.

use super::util::is_space;
use crate::plugin::{Cx, Fixer, Kind, Node, Part, Span};

/// `block` is the whole literal.
pub fn correct<'a>(fixer: &mut Fixer, block: Node<'a>, cx: &Cx<'a>) {
    let (Some(arrow), Some(begin), Some(end)) = (
        block.send_node().map(Node::span),
        block.loc(Part::Begin),
        block.loc(Part::End),
    ) else {
        return;
    };
    let args = block.args().filter(|args| args.has_span());
    let has_parameters = args.is_some_and(|args| args.first_child().is_some());
    if let Some(args) = args.filter(|args| has_parameters && !args.loc_is(Part::Begin, "(")) {
        fixer.remove(Span::new(arrow.end, args.span().start));
        let after = Span::new(args.span().end, begin.start);
        if after.len() > 1 {
            fixer.replace(after, " ");
        }
    }
    if block.kind() == Kind::Block {
        let place = |part, at: fn(Span) -> u32| args.and_then(|args| args.loc(part)).map(at);
        let touches_args = place(Part::End, |end| end.end) == Some(begin.start)
            && place(Part::Begin, |begin| begin.start) == Some(arrow.end);
        // Not `lambdado`.
        if touches_args || begin.start == arrow.end {
            fixer.insert_before(begin, " ");
        }
        if let Some(args) = args {
            fixer.remove(args);
        }
    }
    fixer.replace(arrow, "lambda");
    if replaces_delimiters(block) {
        let second = cx.source().text()[begin.start as usize..].chars().nth(2);
        if !second.is_some_and(is_space) {
            fixer.insert_after(begin, " ");
        }
        fixer.replace(begin, "{");
        fixer.replace(end, "}");
    }
    if let Some(args) = args.filter(|_| has_parameters) {
        fixer.insert_after(begin, format!(" |{}|", parameters(args, parameter_source)));
    }
}

/// Whether `do` and `end` would belong to the call that it is an argument of.
pub fn replaces_delimiters(block: Node<'_>) -> bool {
    if block.has_braces() {
        return false;
    }
    let mut argument = block;
    let mut parent = block.parent();
    if let Some(pair) = parent.filter(|parent| parent.kind() == Kind::Pair) {
        let Some(hash) = pair.parent() else {
            return false;
        };
        argument = hash;
        parent = hash.parent();
    }
    parent.is_some_and(|call| {
        call.kind() == Kind::Send
            && !call.is_parenthesized()
            && call.arguments().any(|it| it.is(argument))
    })
}

/// The parameters with commas between them, and those after a `;`.
pub fn parameters<'a>(args: Node<'a>, source: fn(Node<'a>) -> String) -> String {
    let is_shadow = |it: &Node<'_>| it.kind() == Kind::Shadowarg;
    let (shadow, regular): (Vec<_>, Vec<_>) = args.children().partition(is_shadow);
    let mut text = regular
        .into_iter()
        .map(source)
        .collect::<Vec<_>>()
        .join(", ");
    if !shadow.is_empty() {
        let shadow: Vec<&str> = shadow.into_iter().map(Node::source).collect();
        text += &format!("; {}", shadow.join(", "));
    }
    text
}

/// With parentheses around a default value that could contain the closing `|`.
fn parameter_source(parameter: Node<'_>) -> String {
    let source = parameter.source();
    let has_default = parameter.is_any(&[Kind::Optarg, Kind::Kwoptarg]);
    let value = parameter.default_value().filter(|_| has_default);
    let Some(value) = value.filter(|value| is_operation(*value)) else {
        return source.to_owned();
    };
    let name = &source[..(value.span().start - parameter.span().start) as usize];
    format!("{name}({})", value.source())
}

fn is_operation(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Irange, Kind::Erange, Kind::If, Kind::And, Kind::Or])
        || node.kind().is_call() && node.is_operator_method() && !node.is_method("[]")
}
