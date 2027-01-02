//! Adapted from RuboCop's `style/format_string.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FormatString", |config| {
        let styles = ["format", "sprintf", "percent"].map(|name| (name, name));
        let style = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(FormatString { style })
    })
}

struct FormatString {
    style: &'static str,
}

/// What a fix has replaced.
#[derive(Default)]
struct Corrected(Vec<Span>);

impl Cop for FormatString {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["format", "sprintf", "%"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(method), Some(selector)) = (node.method_name(), node.selector()) else {
            return;
        };
        let style = if method == "%" { "percent" } else { method };
        if style == self.style || !formats(node) {
            return;
        }
        let mut is_inside = || {
            let Corrected(corrected) = cx.state();
            corrected.iter().any(|it| it.contains(node.span()))
        };
        let is_fixed = !has_unknown_argument(node) && !is_inside();
        if is_fixed && !node.has_arguments() {
            return cx.hand_over("RuboCop raises on `%` without an argument");
        }
        let named = |style| match style {
            "percent" => "String#%",
            other => other,
        };
        let message = format!("Favor `{}` over `{}`.", named(self.style), named(style));
        cx.offense_with_fix(selector, message, |fixer, cx| {
            if !is_fixed {
                return;
            }
            cx.state::<Corrected>().0.push(node.span());
            if style == "percent" {
                fixer.replace(node, self.without_percent(node));
            } else if self.style == "percent" {
                fixer.replace(node, to_percent(node));
            } else {
                fixer.replace(selector, self.style);
            }
        });
    }
}

impl FormatString {
    fn without_percent(&self, node: Node<'_>) -> String {
        let given = node.first_argument().map(|it| match it.kind() {
            Kind::Array | Kind::Hash => joined(it.children()),
            _ => it.source().to_owned(),
        });
        let text = node.receiver().map_or("", Node::source);
        format!("{}({text}, {})", self.style, given.unwrap_or_default())
    }
}

/// `formatter`
fn formats(node: Node<'_>) -> bool {
    let mut arguments = node.arguments();
    let (first, second) = (arguments.next(), arguments.next());
    let is_collection = |it: Node<'_>| it.is_any(&[Kind::Array, Kind::Hash]);
    match node.receiver() {
        None => second.is_some() && !node.is_method("%"),
        Some(_) if !node.is_method("%") => false,
        Some(text) if text.is_any(&[Kind::Str, Kind::Dstr]) => true,
        Some(_) => second.is_none() && first.is_some_and(is_collection),
    }
}

/// `variable_argument?`: `'%s' % a`, where `a` may be an array.
fn has_unknown_argument(node: Node<'_>) -> bool {
    let conversions = ["to_d", "to_f", "to_h", "to_i", "to_r", "to_s", "to_sym"];
    let is_known = |it: Node<'_>| {
        it.kind().is_literal()
            || it.kind().is_call() && conversions.contains(&it.method_name().unwrap_or_default())
    };
    let has_text = |it: Node<'_>| it.is_any(&[Kind::Str, Kind::Dstr]);
    node.is_method("%")
        && node.receiver().is_some_and(has_text)
        && node
            .first_argument()
            .is_some_and(|it| it.right_sibling().is_none() && !is_known(it))
}

fn joined<'a>(nodes: impl Iterator<Item = Node<'a>>) -> String {
    nodes.map(Node::source).collect::<Vec<_>>().join(", ")
}

/// `autocorrect_to_percent`
fn to_percent(node: Node<'_>) -> String {
    let mut arguments = node.arguments();
    let text = arguments.next().map_or("", Node::source);
    let given: Vec<Node<'_>> = arguments.collect();
    match given[..] {
        [one] => format!("{text} % {}", single_argument(one)),
        _ => format!("{text} % [{}]", joined(given.into_iter())),
    }
}

/// `format_single_parameter`
fn single_argument(node: Node<'_>) -> String {
    use Kind::{And, Erange, Hash, If, Irange, Or, Send, Splat};
    let code = node.source();
    match node.kind() {
        Splat => match node.first_child() {
            Some(hash) if hash.kind() == Hash => format!("{}.to_a", hash.source()),
            Some(other) => single_argument(other),
            None => String::new(),
        },
        Hash if !node.has_braces() => format!("{{ {code} }}"),
        If | And | Or | Irange | Erange => format!("({code})"),
        _ if node.is_assignment() => format!("({code})"),
        Send if node.is_operator_method() && !node.is_parenthesized() => format!("({code})"),
        _ => code.to_owned(),
    }
}
