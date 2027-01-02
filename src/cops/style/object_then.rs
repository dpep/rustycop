//! Adapted from RuboCop's `style/object_then.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const METHODS: [&str; 2] = ["then", "yield_self"];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ObjectThen", |config| {
        let styles = METHODS.map(|name| (name, name));
        Ok(ObjectThen {
            style: EnforcedStyle::new(config, &styles)?,
        })
    })
    .min_ruby(2, 6)
}

struct ObjectThen {
    style: EnforcedStyle<&'static str>,
}

impl Cop for ObjectThen {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&METHODS).calls(&METHODS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = match node.send_node() {
            Some(call) => call,
            None => {
                let mut arguments = node.arguments();
                let first = arguments.next();
                let is_given_block = first.is_some_and(|it| it.kind() == Kind::BlockPass);
                if !is_given_block || arguments.next().is_some() {
                    return;
                }
                node
            }
        };
        let style = self.style.chosen();
        if call.is_method(style) {
            self.style.correct_style_detected(cx);
            return;
        }
        let Some(selector) = call.selector() else {
            return;
        };
        self.style.opposite_style_detected(cx);
        let current = call.method_name().unwrap_or_default();
        let message = format!("Prefer `{style}` over `{current}`.");
        cx.offense_with_fix(selector, message, |fixer, _| {
            let is_bare = style == "then" && call.receiver().is_none();
            fixer.replace(selector, if is_bare { "self.then" } else { style });
        });
    }
}
