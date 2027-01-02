//! Adapted from RuboCop's `style/array_join.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ArrayJoin", |_config| Ok(ArrayJoin))
}

struct ArrayJoin;

impl Cop for ArrayJoin {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["*"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let array = node.receiver().filter(|array| array.kind() == Kind::Array);
        let separator = node.first_argument().filter(|it| it.kind() == Kind::Str);
        let (Some(array), Some(separator), Some(selector)) = (array, separator, node.selector())
        else {
            return;
        };
        if node.arguments().count() == 1 {
            cx.offense_with_fix(
                selector,
                "Favor `Array#join` over `Array#*`.",
                |fixer, _| {
                    fixer.replace(
                        node,
                        format!("{}.join({})", array.source(), separator.source()),
                    );
                },
            );
        }
    }
}
