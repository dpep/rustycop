//! Adapted from RuboCop's `style/trailing_method_end_statement.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingMethodEndStatement", |_config| {
        Ok(TrailingMethodEndStatement)
    })
}

struct TrailingMethodEndStatement;

impl Cop for TrailingMethodEndStatement {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(body), Some(end)) = (node.body(), node.loc(Part::End)) else {
            return;
        };
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        if node.is_endless() || body.last_line() != cx.line(end.start) {
            return;
        }
        let message = "Place the end statement of a multi-line method on its own line.";
        cx.offense_with_fix(end, message, |fixer, cx| {
            let indentation = " ".repeat(cx.column(keyword.start) as usize);
            fixer.insert_before(end, format!("\n{indentation}"));
        });
    }
}
