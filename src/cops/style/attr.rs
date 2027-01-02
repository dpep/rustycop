//! Adapted from RuboCop's `style/attr.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Attr", |_config| Ok(Attr))
}

struct Attr;

impl Cop for Attr {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["attr"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(name), Some(last)) = (node.first_argument(), node.last_argument()) else {
            return;
        };
        let Some(selector) = node.selector().filter(|_| node.receiver().is_none()) else {
            return;
        };
        let around = node
            .ancestors()
            .find(|it| it.is_any(&[Kind::Class, Kind::Block]));
        let defines_attr = |around: Node<'_>| {
            around
                .descendants()
                .any(|it| it.kind() == Kind::Def && it.is_method("attr"))
        };
        if around.is_some_and(|it| !defines_methods(it) || defines_attr(it)) {
            return;
        }
        let better = match last.kind() {
            Kind::True => "attr_accessor",
            _ => "attr_reader",
        };
        let message = format!("Do not use `attr`. Use `{better}` instead.");
        cx.offense_with_fix(selector, message, |fixer, _| {
            fixer.replace(selector, better);
            let setter = node.arguments().nth(1);
            if let Some(setter) = setter.filter(|it| it.is_any(&[Kind::True, Kind::False])) {
                fixer.remove(Span::new(name.span().end, setter.span().end));
            }
        });
    }
}

/// A `class`, or the block of a `class_eval`.
fn defines_methods(around: Node<'_>) -> bool {
    around.kind() == Kind::Class
        || around.send_node().is_some_and(|call| {
            call.kind() == Kind::Send
                && matches!(call.method_name(), Some("class_eval" | "module_eval"))
                && !call.has_arguments()
        })
}
