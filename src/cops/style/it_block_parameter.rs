//! Adapted from RuboCop's `style/it_block_parameter.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::regexp_tree::Regexp;
use crate::cops::support::util::argument_list;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, NodeId, Part, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ItBlockParameter", |config| {
        let styles = [
            ("allow_single_line", Style::AllowSingleLine),
            ("only_numbered_parameters", Style::OnlyNumberedParameters),
            ("always", Style::Always),
            ("disallow", Style::Disallow),
        ];
        Ok(ItBlockParameter {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
    .min_ruby(3, 4)
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    AllowSingleLine,
    OnlyNumberedParameters,
    Always,
    Disallow,
}

struct ItBlockParameter {
    style: Style,
}

/// What assigns to a variable named `it`, once something asked.
#[derive(Default)]
struct Definitions(Option<Vec<NodeId>>);

impl Cop for ItBlockParameter {
    fn interests(&self) -> Interests {
        Interests::new().kinds(match self.style {
            Style::AllowSingleLine => &[Kind::Numblock, Kind::Itblock],
            Style::OnlyNumberedParameters => &[Kind::Numblock],
            Style::Always => &[Kind::Block, Kind::Numblock],
            Style::Disallow => &[Kind::Itblock],
        })
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::Block => replace_parameter(node, cx),
            Kind::Numblock => {
                let is_one = |slot| matches!(slot, Slot::Value(Literal::Int(1)));
                if !node.slots().any(is_one) {
                    return;
                }
                for variable in variables(node, "_1", cx) {
                    let message = "Use `it` block parameter.";
                    cx.offense_with_fix(variable, message, |fixer, _| {
                        fixer.replace(variable, "it");
                    });
                }
            }
            _ if self.style == Style::Disallow => {
                for variable in variables(node, "it", cx) {
                    cx.offense(variable, "Avoid using `it` block parameter.");
                }
            }
            _ if node.is_multiline() => {
                let message = "Avoid using `it` block parameter for multi-line blocks.";
                cx.offense(node, message);
            }
            _ => {}
        }
    }
}

fn replace_parameter<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(args), Some(body)) = (node.args(), node.body()) else {
        return;
    };
    let mut parameters = args.children();
    let first = parameters.next().filter(|it| it.kind() == Kind::Arg);
    let Some(name) = first
        .filter(|_| parameters.next().is_none())
        .map(Node::source)
    else {
        return;
    };
    if is_kept(body, name, cx) {
        return;
    }
    for variable in variables(node, name, cx) {
        cx.offense_with_fix(variable, "Use `it` block parameter.", |fixer, _| {
            fixer.remove(args);
            let pair = variable.parent().filter(|it| it.is_value_omission());
            match pair.and_then(|pair| pair.loc(Part::Operator)) {
                Some(colon) => fixer.replace(colon, ": it"),
                None => fixer.replace(variable, "it"),
            }
        });
    }
}

/// `keep_parameter_name?`: an inner block uses it, or something assigns to it.
fn is_kept<'a>(body: Node<'a>, name: &str, cx: &mut Cx<'a>) -> bool {
    let blocks = block_ranges(body);
    named(body, name).any(|it| is_in(&blocks, it))
        || body.each_node().any(|it| defines(it, name, cx))
}

/// `find_block_variables`: of this block, but not of one inside.
fn variables<'a>(block: Node<'a>, name: &str, cx: &mut Cx<'a>) -> Vec<Node<'a>> {
    let Some(body) = block.body() else {
        return Vec::new();
    };
    let blocks = block_ranges(body);
    let variables: Vec<Node<'a>> = named(body, name)
        .filter(|it| !is_in(&blocks, *it))
        .collect();
    if variables.is_empty() || has_variable_named_it(block, cx) {
        return Vec::new();
    }
    variables
}

fn named<'a>(body: Node<'a>, name: &str) -> impl Iterator<Item = Node<'a>> {
    let inside = body.descendants();
    inside.filter(move |it| it.kind() == Kind::Lvar && it.source() == name)
}

fn block_ranges(body: Node<'_>) -> Vec<Span> {
    let blocks = body.each_node().filter(|it| it.kind().is_any_block());
    blocks
        .filter_map(|it| Some(it.loc(Part::Begin)?.join(it.loc(Part::End)?)))
        .collect()
}

fn is_in(ranges: &[Span], node: Node<'_>) -> bool {
    ranges.iter().any(|range| range.contains(node.span()))
}

/// `it_variable_in_scope?`
fn has_variable_named_it<'a>(block: Node<'a>, cx: &mut Cx<'a>) -> bool {
    let scope = scope_of(block);
    let is_in_scope = |it: Node<'a>| scope_of(it).map(Node::id) == scope.map(Node::id);
    let blocks = block.ancestors().filter(|it| it.kind() == Kind::Block);
    let mut owners = blocks
        .filter(|it| is_in_scope(*it))
        .chain(scope.filter(|it| it.kind().is_any_def()));
    let takes_it = |owner: Node<'_>| {
        let args = owner.args();
        args.is_some_and(|args| argument_list(args).any(|it| it.name() == Some("it")))
    };
    if owners.any(takes_it) {
        return true;
    }
    if cx.state::<Definitions>().0.is_none() {
        let mut found = Vec::new();
        for node in cx.root().into_iter().flat_map(Node::each_node) {
            if defines(node, "it", cx) {
                found.push(node.id());
            }
        }
        cx.state::<Definitions>().0 = Some(found);
    }
    let definitions = cx.state::<Definitions>().0.as_ref();
    definitions.into_iter().flatten().any(|id| {
        let definition = block.other(*id);
        let is_visible = definition.span().start < block.span().start
            || block.span().contains(definition.span());
        is_visible && is_in_scope(definition)
    })
}

/// `nearest_scope`
fn scope_of(node: Node<'_>) -> Option<Node<'_>> {
    use Kind::*;
    let mut ancestors = node.ancestors();
    ancestors.find(|it| it.is_any(&[Def, Defs, Class, Module, Sclass]))
}

fn defines<'a>(node: Node<'a>, name: &str, cx: &mut Cx<'a>) -> bool {
    match node.kind() {
        Kind::Lvasgn | Kind::MatchVar => node.name() == Some(name),
        Kind::MatchWithLvasgn => node
            .first_child()
            .and_then(|it| Regexp::of(it, cx))
            .is_some_and(|regexp| regexp.names().any(|it| it == name)),
        _ => false,
    }
}
