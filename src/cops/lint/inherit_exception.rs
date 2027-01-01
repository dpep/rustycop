//! Adapted from RuboCop's `lint/inherit_exception.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/InheritException", |config| {
        let styles = [
            ("standard_error", "StandardError"),
            ("runtime_error", "RuntimeError"),
        ];
        Ok(InheritException {
            preferred: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct InheritException {
    preferred: &'static str,
}

impl Cop for InheritException {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class]).sends(&["new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let parent = match node.kind() {
            Kind::Class => node.parent_class(),
            _ => parent_of_new_class(node),
        };
        let Some(parent) = parent.filter(|parent| is_exception(*parent)) else {
            return;
        };
        if node.kind() == Kind::Class && is_another_exception(node, parent) {
            return;
        }
        let message = format!("Inherit from `{}` instead of `Exception`.", self.preferred);
        cx.offense_with_fix(parent, message, |fixer, _| {
            fixer.replace(parent, self.preferred);
        });
    }
}

/// `Exception` in `Class.new(Exception)`
fn parent_of_new_class(call: Node<'_>) -> Option<Node<'_>> {
    let mut arguments = call.arguments();
    let parent = arguments.next()?;
    let is_one = arguments.next().is_none() && call.receiver()?.is_global_const("Class");
    is_one.then_some(parent)
}

fn is_exception(node: Node<'_>) -> bool {
    node.const_name().as_deref() == Some("Exception")
}

/// A module above has an `Exception` of its own.
fn is_another_exception(class: Node<'_>, parent: Node<'_>) -> bool {
    parent.namespace().is_none()
        && class.left_siblings().any(|sibling| {
            sibling.is_any(&[Kind::Class, Kind::Module, Kind::Sclass])
                && sibling.identifier().is_some_and(is_exception)
        })
}
