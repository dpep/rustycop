//! Adapted from RuboCop's `style/mutable_constant.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::frozen_string_literal::FrozenStringLiteral;
use crate::cops::support::magic_comment::{Magic, MagicComment};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part};

const MESSAGE: &str = "Freeze mutable objects assigned to constants.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MutableConstant", |config| {
        let styles = [("literals", false), ("strict", true)];
        Ok(MutableConstant {
            is_strict: EnforcedStyle::new(config, &styles)?.chosen(),
            is_recursive: config.is_on("Recursive"),
            strings: FrozenStringLiteral::new(config),
            ruby: config.target_ruby(),
        })
    })
}

struct MutableConstant {
    is_strict: bool,
    is_recursive: bool,
    strings: FrozenStringLiteral,
    ruby: (u8, u8),
}

/// The lines with a `shareable_constant_value` comment, and whether it turns it on.
#[derive(Default)]
struct Shareable(Option<Vec<(u32, bool)>>);

impl Cop for MutableConstant {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Casgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let value = node.rhs().or_else(|| {
            let parent = node.parent().filter(|parent| parent.kind() == Kind::OrAsgn);
            parent.and_then(Node::rhs)
        });
        if let Some(value) = value {
            self.check(value, cx);
        }
    }
}

impl MutableConstant {
    /// `mutable_nodes`
    fn check<'a>(&self, value: Node<'a>, cx: &mut Cx<'a>) {
        if self.is_recursive
            && let Some(frozen) = self.frozen_literal(value)
        {
            for child in literal_children(frozen) {
                self.check(child, cx);
            }
            return;
        }
        let is_offense = match self.is_strict {
            true => self.may_be_mutable(value, cx),
            false => {
                let is_range = || self.ruby <= (2, 7) && is_range_in_parentheses(value);
                (self.is_mutable_literal(value) || is_range()) && !self.is_frozen(value, cx)
            }
        };
        if is_offense {
            cx.offense_with_fix(value, MESSAGE, |fixer, cx| self.freeze(fixer, value, cx));
        }
    }

    /// `strict_check`
    fn may_be_mutable<'a>(&self, value: Node<'a>, cx: &mut Cx<'a>) -> bool {
        let is_immutable_literal = value.is_literal() && !self.is_mutable_literal(value);
        if value.is_assignment()
            || is_immutable_literal
            || makes_immutable(value)
            || self.is_frozen(value, cx)
        {
            return false;
        }
        let inside = (value.kind() == Kind::Begin && value.child(1).is_none())
            .then(|| value.first_child())
            .flatten();
        !inside.is_some_and(|inside| !inside.is_assignment() && !self.may_be_mutable(inside, cx))
    }

    fn is_mutable_literal(&self, value: Node<'_>) -> bool {
        let is_frozen_kind = value.kind() == Kind::Regexp || value.is_any(Kind::RANGE);
        value.kind().is_mutable_literal() && !(self.ruby >= (3, 0) && is_frozen_kind)
    }

    /// The literal in `[].freeze`.
    fn frozen_literal<'a>(&self, value: Node<'a>) -> Option<Node<'a>> {
        let receiver = value.receiver().filter(|on| self.is_mutable_literal(*on));
        receiver.filter(|_| value.kind() == Kind::Send && value.is_method("freeze"))
    }

    /// Whether a magic comment freezes it.
    fn is_frozen(&self, value: Node<'_>, cx: &mut Cx<'_>) -> bool {
        self.strings.is_frozen(value, cx) || self.ruby >= (3, 0) && is_shareable(value, cx)
    }

    fn freeze<'a>(&self, fixer: &mut Fixer, value: Node<'a>, cx: &mut Cx<'a>) {
        let pair = value.parent().filter(|parent| parent.is_value_omission());
        if let Some(splat) = only_splat(value) {
            let object = splat.first_child().map_or("", Node::source);
            let object = match splat.first_child().is_some_and(is_range_in_parentheses) {
                true => format!("{object}.to_a"),
                false => format!("({object}).to_a"),
            };
            fixer.replace(value, object);
        } else if let Some(pair) = pair {
            let key = pair.key().and_then(Node::name).unwrap_or_default();
            fixer.replace(pair, format!("{key}: {key}.freeze"));
            return;
        } else {
            let around = match value.kind() {
                Kind::Array if !value.is_bracketed() => Some(("[", "]")),
                Kind::Hash if !value.has_braces() => Some(("{ ", " }")),
                _ if needs_parentheses(value) => Some(("(", ")")),
                _ => None,
            };
            if let Some((open, close)) = around {
                fixer.wrap(value, open, close);
            }
        }
        fixer.insert_after(value, ".freeze");
        if self.is_recursive && only_splat(value).is_none() {
            self.freeze_nested(fixer, value, cx);
        }
    }

    fn freeze_nested<'a>(&self, fixer: &mut Fixer, value: Node<'a>, cx: &mut Cx<'a>) {
        for child in literal_children(value) {
            if let Some(frozen) = self.frozen_literal(child) {
                self.freeze_nested(fixer, frozen, cx);
            } else if self.is_mutable_literal(child) && !self.is_frozen(child, cx) {
                self.freeze(fixer, child, cx);
            }
        }
    }
}

/// The elements, or the keys and values, that may be frozen themselves.
fn literal_children<'a>(node: Node<'a>) -> Vec<Node<'a>> {
    match node.kind() {
        Kind::Array if !node.is_percent_literal() => {
            let elements = node.children();
            elements.filter(|it| it.kind() != Kind::Splat).collect()
        }
        Kind::Hash => node.pairs().flat_map(Node::children).collect(),
        _ => Vec::new(),
    }
}

/// `*a` or `[*a]`
fn only_splat(value: Node<'_>) -> Option<Node<'_>> {
    let splat = value.first_child().filter(|it| it.kind() == Kind::Splat);
    splat.filter(|splat| value.kind() == Kind::Array && splat.right_sibling().is_none())
}

fn is_range_in_parentheses(node: Node<'_>) -> bool {
    node.kind() == Kind::Begin
        && node.first_child().is_some_and(|it| it.is_any(Kind::RANGE))
        && node.child(1).is_none()
}

/// `requires_parentheses?`
fn needs_parentheses(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Irange | Kind::Erange | Kind::And | Kind::Or => true,
        Kind::Send | Kind::Csend => {
            node.loc(Part::Dot).is_none() || node.has_arguments() && !node.is_parenthesized()
        }
        _ => node.is_ternary(),
    }
}

/// `operation_produces_immutable_object?`. Some of these aren't sure to.
fn makes_immutable(node: Node<'_>) -> bool {
    let is_number =
        |node: Option<Node<'_>>| node.is_some_and(|node| node.is_any(&[Kind::Int, Kind::Float]));
    let counts = |call: Node<'_>| {
        call.kind() == Kind::Send && matches!(call.method_name(), Some("count" | "length" | "size"))
    };
    let is_class = |call: Node<'_>| {
        let on = |name| call.receiver().is_some_and(|on| on.is_global_const(name));
        call.is_method("new") && on("Struct") || call.is_method("define") && on("Data")
    };
    let is_env = |call: Node<'_>| {
        call.kind() == Kind::Send
            && call.is_method("[]")
            && call.receiver().is_some_and(|on| on.is_global_const("ENV"))
            && call.arguments().count() == 1
    };
    match node.kind() {
        Kind::Const => true,
        Kind::Or => node.lhs().is_some_and(is_env),
        Kind::Block | Kind::Numblock | Kind::Itblock => node.send_node().is_some_and(|call| {
            counts(call)
                || node.kind() == Kind::Block && call.kind() == Kind::Send && is_class(call)
        }),
        Kind::Send => {
            let only = node
                .first_argument()
                .filter(|it| it.right_sibling().is_none());
            counts(node)
                || is_class(node)
                || is_env(node)
                || match node.method_name() {
                    Some("freeze") => !node.has_arguments(),
                    Some("==" | "===" | "!=" | "<=" | ">=" | "<" | ">") => only.is_some(),
                    Some("+" | "-" | "*" | "**" | "/" | "%") => {
                        only.is_some() && is_number(node.receiver()) || is_number(only)
                    }
                    Some("<<") => only.is_some() && is_number(node.receiver()),
                    _ => false,
                }
        }
        _ => false,
    }
}

/// `recent_shareable_value?`: what the last such comment up to the node's end says. A line
/// of a string counts too.
fn is_shareable(node: Node<'_>, cx: &mut Cx<'_>) -> bool {
    if cx.state::<Shareable>().0.is_none() {
        let comments = cx.source().code_lines().filter_map(|(number, line)| {
            let line = cx.text(line);
            // The one letter that is not in the other keywords.
            if !line.contains('#') {
                return None;
            }
            let value = MagicComment::parse(line).value(Magic::ShareableConstantValue)?;
            match value.as_str() {
                "none" => Some((number, false)),
                "literal" | "experimental_everything" | "experimental_copy" => Some((number, true)),
                _ => None,
            }
        });
        let comments = comments.collect();
        cx.state::<Shareable>().0 = Some(comments);
    }
    let last = node.last_line();
    let comments = cx.state::<Shareable>().0.as_deref().unwrap_or_default();
    let before = comments.iter().rev().find(|(line, _)| *line <= last);
    before.is_some_and(|&(_, is_on)| is_on)
}
