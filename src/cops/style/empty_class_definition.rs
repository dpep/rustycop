//! Adapted from RuboCop's `style/empty_class_definition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyClassDefinition", |config| {
        let styles = [
            ("class_keyword", false),
            ("class_new", true),
            ("class_definition", false),
        ];
        Ok(EmptyClassDefinition {
            prefers_call: EnforcedStyle::new(config, &styles)?.chosen(),
            allowed_parents: config.names("AllowedParentClasses"),
        })
    })
}

struct EmptyClassDefinition {
    /// `Class.new` rather than `class`
    prefers_call: bool,
    allowed_parents: Vec<String>,
}

impl Cop for EmptyClassDefinition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(if self.prefers_call {
            &[Kind::Class]
        } else {
            &[Kind::Casgn]
        })
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if self.prefers_call {
            self.check_class(node, cx);
        } else {
            self.check_assignment(node, cx);
        }
    }
}

impl EmptyClassDefinition {
    fn check_assignment<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parent) = node.rhs().and_then(parent_of_new_class) else {
            return;
        };
        let Some(name) = node.loc(Part::Name) else {
            return;
        };
        if parent.kind() != Kind::Const || self.is_allowed(parent) {
            return;
        }
        let message = "Use the `class` keyword instead of `Class.new` to define an empty class.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            let indentation = " ".repeat(cx.column(node.span().start) as usize);
            let name = cx.text(Span::new(node.span().start, name.end));
            let parent = parent.source();
            fixer.replace(node, format!("class {name} < {parent}\n{indentation}end"));
        });
    }

    fn check_class<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(name), Some(parent)) = (node.identifier(), node.parent_class()) else {
            return;
        };
        // `nil` and the like have no parts, and count as nothing.
        let is_empty = node.body().is_none_or(|it| it.slots().next().is_none());
        if !is_empty || self.is_allowed(parent) || has_do_block_of_command(parent) {
            return;
        }
        let message = "Use `Class.new` instead of the `class` keyword to define an empty class.";
        cx.offense_with_fix(node, message, |fixer, _| {
            let (name, parent) = (name.source(), parent.source());
            fixer.replace(node, format!("{name} = Class.new({parent})"));
        });
    }

    fn is_allowed(&self, parent: Node<'_>) -> bool {
        self.allowed_parents.iter().any(|it| it == parent.source())
    }
}

/// `a` in `Class.new(a)`
fn parent_of_new_class(node: Node<'_>) -> Option<Node<'_>> {
    let class = node
        .receiver()
        .filter(|_| node.kind() == Kind::Send && node.is_method("new"))?;
    let mut arguments = node.arguments();
    let parent = arguments.next()?;
    (class.is_global_const("Class") && arguments.next().is_none()).then_some(parent)
}

/// `do_end_block_with_command_call?`: in parentheses, `a b do end` is another thing.
fn has_do_block_of_command(node: Node<'_>) -> bool {
    use Kind::*;
    let statements = [
        Begin, Kwbegin, If, Case, CaseMatch, While, Until, For, Def, Defs, Class, Module, Sclass,
    ];
    if node.is_any(&statements) {
        return false;
    }
    match node.send_node() {
        Some(call) => {
            node.has_keywords() && call.has_arguments() && !call.is_parenthesized()
                || has_do_block_of_command(call)
        }
        None => node.children().any(has_do_block_of_command),
    }
}
