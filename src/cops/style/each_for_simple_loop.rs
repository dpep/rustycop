//! Adapted from RuboCop's `style/each_for_simple_loop.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EachForSimpleLoop", |_config| Ok(EachForSimpleLoop))
}

struct EachForSimpleLoop;

impl Cop for EachForSimpleLoop {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["each"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() != Kind::Block || node.has_arguments() {
            return;
        }
        let Some(call) = node.send_node().filter(|call| !call.has_arguments()) else {
            return;
        };
        let parentheses = call.receiver().filter(|it| it.kind() == Kind::Begin);
        let range = parentheses.and_then(|it| it.first_child().filter(|_| it.child(1).is_none()));
        let Some(range) = range.filter(|it| it.is_any(&[Kind::Irange, Kind::Erange])) else {
            return;
        };
        let integer = |it: Option<Node<'a>>| it.filter(|it| it.kind() == Kind::Int)?.value();
        let (Some(min), Some(max)) = (integer(range.range_begin()), integer(range.range_end()))
        else {
            return;
        };
        let (Literal::Int(min), Literal::Int(max)) = (min, max) else {
            return cx.hand_over("a range of very large integers");
        };
        let message =
            "Use `Integer#times` for a simple loop which iterates a fixed number of times.";
        cx.offense_with_fix(call, message, |fixer, _| {
            let last = i128::from(range.kind() == Kind::Irange);
            let times = i128::from(max) - i128::from(min) + last;
            fixer.replace(call, format!("{times}.times"));
        });
    }
}
