//! Adapted from RuboCop's `style/time_now.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TimeNow", |_| Ok(TimeNow))
}

struct TimeNow;

impl Cop for TimeNow {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Time"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_global_const("Time") || !node.is_chained() {
            return;
        }
        let call = node.parent();
        let call = call.filter(|it| it.is_method("new") && !it.has_arguments());
        if let Some(call) = call
            && let Some(name) = call.selector()
        {
            let message = "Prefer `Time.now` over `Time.new` to retrieve the current time.";
            cx.offense_with_fix(call, message, |fixer, _| {
                fixer.replace(Span::new(name.start, call.span().end), "now");
            });
        }
    }
}
