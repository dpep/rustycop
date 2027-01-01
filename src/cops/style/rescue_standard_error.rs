//! Adapted from RuboCop's `style/rescue_standard_error.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RescueStandardError", |config| {
        let styles = [("implicit", false), ("explicit", true)];
        Ok(RescueStandardError {
            is_explicit: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct RescueStandardError {
    is_explicit: bool,
}

impl Cop for RescueStandardError {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let list = node.place(0);
        if self.is_explicit {
            if list.is_none() && !is_rescue_modifier(cx, node) {
                let message = "Avoid rescuing without specifying an error class.";
                cx.offense_with_fix(keyword, message, |fixer, _| {
                    fixer.insert_after(keyword, " StandardError");
                });
            }
            return;
        }
        let is_standard = |list: &Node<'_>| {
            let mut classes = list.children();
            list.kind() == Kind::Array
                && classes
                    .next()
                    .is_some_and(|class| class.is_global_const("StandardError"))
                && classes.next().is_none()
        };
        let Some(list) = list.filter(is_standard) else {
            return;
        };
        let message = "Omit the error class when rescuing `StandardError` by itself.";
        cx.offense_with_fix(keyword.join(list.span()), message, |fixer, _| {
            fixer.remove(Span::new(keyword.end, list.span().end));
        });
    }
}
