//! Adapted from RuboCop's `style/for.rb``, `correctors/for_to_each_corrector.rb` and `correctors/each_to_for_corrector.rb (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::{is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/For", |config| {
        let styles = [("each", true), ("for", false)];
        let wants_each = EnforcedStyle::new(config, &styles)?;
        Ok(For { wants_each })
    })
}

struct For {
    wants_each: EnforcedStyle<bool>,
}

impl Cop for For {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::For]).blocks_of(&["each"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::For {
            self.check_for(node, cx);
        } else {
            self.check_each(node, cx);
        }
    }
}

impl For {
    fn check_for<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !self.wants_each.chosen() {
            return self.wants_each.correct_style_detected(cx);
        }
        cx.offense_with_fix(node, "Prefer `each` over `for`.", |fixer, cx| {
            self.wants_each.opposite_style_detected(cx);
            if is_convertible_to_each(node) {
                for_to_each(fixer, node, cx);
            }
        });
    }

    fn check_each<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = node.send_node() else {
            return;
        };
        if node.is_single_line() || call.has_arguments() {
            return;
        }
        if self.wants_each.chosen() {
            return self.wants_each.correct_style_detected(cx);
        }
        let Some(collection) = node.receiver() else {
            return;
        };
        if !is_convertible_to_for(node, collection, cx) {
            return;
        }
        cx.offense_with_fix(
            offense_range(node, call, cx),
            "Prefer `for` over `each`.",
            |fixer, cx| {
                each_to_for(fixer, node, collection, cx);
                self.wants_each.opposite_style_detected(cx);
            },
        );
    }
}

fn is_convertible_to_each(node: Node<'_>) -> bool {
    let is_local = |it: Node<'_>| it.is_any(&[Kind::Lvasgn, Kind::Mlhs, Kind::Splat]);
    let variable = node.place(0);
    variable.is_some_and(|variable| variable.each_node().all(is_local))
        && !node.body().is_some_and(|body| {
            body.each_node()
                .any(|inside| is_implicit_parameter(inside, node))
        })
}

/// `_1` or `it`, which would change its meaning in a block.
fn is_implicit_parameter(reference: Node<'_>, node: Node<'_>) -> bool {
    let is_implicit = match reference.kind() {
        Kind::Lvar => reference.name().is_some_and(is_implicit_name),
        Kind::Send => {
            reference.receiver().is_none()
                && !reference.has_arguments()
                && reference.method_name().is_some_and(is_implicit_name)
        }
        _ => false,
    };
    let mut around = reference.ancestors().take_while(|it| !it.is(node));
    is_implicit && !around.any(|it| it.kind().is_any_block())
}

fn is_implicit_name(name: &str) -> bool {
    name == "it" || matches!(name.as_bytes(), [b'_', b'1'..=b'9'])
}

fn for_to_each<'a>(fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) {
    use Kind::{And, Erange, Irange, Or};
    let (Some(variable), Some(collection)) = (node.place(0), node.place(1)) else {
        return;
    };
    let is_operation = collection.is_any(&[Irange, Erange, And, Or])
        || collection.kind() == Kind::Send && collection.is_operator_method();
    let (open, close) = if is_operation { ("(", ")") } else { ("", "") };
    fixer.replace(Span::new(node.span().start, collection.span().start), open);
    let dot = match collection.kind() {
        Kind::Csend => "&.",
        _ => ".",
    };
    let collection_end = collection.span().end;
    let end = match node.loc(Part::Begin).filter(|_| node.has_do()) {
        Some(begin) => begin.end,
        None => collection_end,
    };
    let parameters = block_parameters(variable, cx);
    fixer.replace(
        Span::new(collection_end, end),
        format!("{close}{dot}each do |{parameters}|"),
    );
}

fn block_parameters<'a>(variable: Node<'a>, cx: &Cx<'a>) -> String {
    let mut text = String::new();
    let mut from = variable.span().start;
    for comma in commas_before_parentheses(variable, cx) {
        text += cx.text(Span::new(from, comma.start));
        from = comma.end;
    }
    text += cx.text(Span::new(from, variable.span().end));
    // `for a, in b`
    if variable.kind() == Kind::Mlhs
        && variable.child(1).is_none()
        && variable.loc(Part::Begin).is_none()
    {
        text.push(',');
    }
    text
}

/// The `,` of each `(a,)`.
fn commas_before_parentheses<'a>(variable: Node<'a>, cx: &Cx<'a>) -> Vec<Span> {
    let targets = variable.each_node().filter(|it| it.kind() == Kind::Mlhs);
    let ends = targets.filter(|it| it.loc_is(Part::End, ")"));
    let mut commas: Vec<Span> = ends
        .filter_map(|it| {
            let last = it.children().last()?.span();
            let gap = Span::new(last.end, it.loc(Part::End)?.start);
            cx.text(gap).contains(',').then_some(gap)
        })
        .collect();
    commas.sort_by_key(|comma| comma.start);
    commas
}

fn is_convertible_to_for<'a>(node: Node<'a>, collection: Node<'a>, cx: &Cx<'a>) -> bool {
    if node.kind() != Kind::Block {
        return false;
    }
    if let Some(args) = node.args().filter(|_| node.has_arguments()) {
        let is_only = args.child(1).is_none();
        let is_splat = args
            .first_child()
            .is_some_and(|it| it.kind() == Kind::Restarg);
        let is_plain = |it: Node<'_>| it.is_any(&[Kind::Arg, Kind::Restarg, Kind::Mlhs]);
        if is_only && is_splat || !args.descendants().all(is_plain) {
            return false;
        }
    }
    let body = node.body();
    !body.is_some_and(|body| body.is_any(&[Kind::Rescue, Kind::Ensure]))
        && !collection
            .each_node()
            .any(|it| it.kind().is_any_block() && it.has_keywords())
        && !calls_leaked_variable(node, cx)
}

/// Whether a method called later has the name of a variable that a `for` doesn't keep
/// to itself.
fn calls_leaked_variable<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    let names = leaked_variables(node);
    let Some(around) = innermost(node, is_scope_or_block).or(cx.root()) else {
        return false;
    };
    if names.is_empty() {
        return false;
    }
    let id = |scope: Option<Node<'_>>| scope.map(Node::id);
    let scope = id(innermost(node, is_scope));
    around.descendants().any(|call| {
        call.kind() == Kind::Send
            && call.receiver().is_none()
            && !call.is_parenthesized()
            && call.span().start >= node.span().end
            && call.method_name().is_some_and(|name| names.contains(&name))
            && id(innermost(call, is_scope)) == scope
    })
}

fn leaked_variables(node: Node<'_>) -> Vec<&str> {
    let parameters = node.args().into_iter().flat_map(Node::descendants);
    let parameters = parameters.filter(|it| it.is_any(&[Kind::Arg, Kind::Restarg]));
    let assigned = node
        .body()
        .into_iter()
        .flat_map(Node::each_node)
        .filter(|it| {
            it.kind() == Kind::Lvasgn
                && innermost(*it, is_scope_or_block).is_some_and(|scope| scope.is(node))
        });
    parameters.chain(assigned).filter_map(Node::name).collect()
}

fn innermost(node: Node<'_>, is_scope: fn(Kind) -> bool) -> Option<Node<'_>> {
    node.ancestors().find(|it| is_scope(it.kind()))
}

fn is_scope(kind: Kind) -> bool {
    kind.is_any_def() || matches!(kind, Kind::Class | Kind::Module | Kind::Sclass)
}

fn is_scope_or_block(kind: Kind) -> bool {
    is_scope(kind) || kind.is_any_block()
}

/// From the line that `each` is on, if that isn't the first.
fn offense_range(node: Node<'_>, call: Node<'_>, cx: &Cx<'_>) -> Span {
    let span = node.span();
    let Some(selector) = call.selector().filter(|it| !same_line(cx, span, *it)) else {
        return span;
    };
    let line = cx.source().line_span(cx.line(selector.start));
    let code = cx.text(line).trim_start_matches(is_space);
    Span::new(line.end - code.len() as u32, span.end)
}

fn each_to_for<'a>(fixer: &mut Fixer, node: Node<'a>, collection: Node<'a>, cx: &Cx<'a>) {
    let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
        return;
    };
    let args = node.args().filter(|args| args.first_child().is_some());
    let variables = args.map_or("_".to_owned(), loop_variables);
    fixer.insert_before(node, format!("for {variables} in "));

    let text = cx.source().text();
    let is_code = |c: Option<char>| c.is_some_and(|c| !is_space(c));
    let opening = args.map_or(begin, Node::span);
    let space = match is_code(text[opening.end as usize..].chars().next()) {
        true => " ",
        false => "",
    };
    fixer.replace(
        Span::new(collection.span().end, opening.end),
        format!(" do{space}"),
    );
    if node.has_braces() {
        let space = match is_code(text[..end.start as usize].chars().next_back()) {
            true => " ",
            false => "",
        };
        fixer.replace(end, format!("{space}end"));
    }
}

fn loop_variables(args: Node<'_>) -> String {
    let mut variables = joined(args);
    let source = args.source();
    let inside = source.strip_suffix('|').unwrap_or(source);
    if inside.trim_end_matches(is_space).ends_with(',') {
        variables.push(',');
    }
    variables
}

fn joined(targets: Node<'_>) -> String {
    let variables: Vec<String> = targets.children().map(loop_variable).collect();
    variables.join(", ")
}

fn loop_variable(argument: Node<'_>) -> String {
    if argument.kind() != Kind::Mlhs {
        return argument.source().to_owned();
    }
    let is_alone = argument.child(1).is_none();
    let first = argument.first_child().map(Node::kind);
    let comma = if is_alone && first != Some(Kind::Restarg) {
        ","
    } else {
        ""
    };
    format!("({}{comma})", joined(argument))
}
