//! Adapted from RuboCop's `style/redundant_conditional.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantConditional", |config| {
        let alignment = Alignment::new(config);
        Ok(RedundantConditional { alignment })
    })
}

struct RedundantConditional {
    alignment: Alignment,
}

impl Cop for RedundantConditional {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(condition) = node.condition().filter(|it| {
            it.kind() == Kind::Send && it.is_comparison_method() && it.arguments().count() == 1
        }) else {
            return;
        };
        let source = condition.source();
        let mut better = match (node.place(1).map(Node::kind), node.place(2).map(Node::kind)) {
            (Some(Kind::True), Some(Kind::False)) => source.to_owned(),
            (Some(Kind::False), Some(Kind::True)) => format!("!({source})"),
            _ => return,
        };
        let mut line = "";
        if node.is_elsif() {
            better = format!("else\n{}{better}", self.alignment.indentation(node, cx));
            line = "\n";
        }
        let message =
            format!("This conditional expression can just be replaced by `{line}{better}`.");
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, better));
    }
}
