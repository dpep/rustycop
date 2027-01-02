//! Adapted from RuboCop's `style/when_then.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/WhenThen", |_config| Ok(WhenThen))
}

struct WhenThen;

impl Cop for WhenThen {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::When])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let semicolon = node
            .loc(Part::Begin)
            .filter(|_| !node.is_multiline() && !node.has_then() && node.body().is_some());
        let Some(semicolon) = semicolon else {
            return;
        };
        let conditions: Vec<&str> = node.conditions().map(Node::source).collect();
        let conditions = conditions.join(", ");
        let message =
            format!("Do not use `when {conditions};`. Use `when {conditions} then` instead.");
        cx.offense_with_fix(semicolon, message, |fixer, _| {
            fixer.replace(semicolon, " then")
        });
    }
}
