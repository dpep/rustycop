//! Adapted from RuboCop's `style/redundant_sort_by.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantSortBy", |_config| Ok(RedundantSortBy))
}

struct RedundantSortBy;

impl Cop for RedundantSortBy {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["sort_by"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let variable = node.body().filter(|body| body.kind() == Kind::Lvar);
        let Some(name) = variable.and_then(Node::name) else {
            return;
        };
        let block = match node.kind() {
            Kind::Block => {
                let first = node.first_argument().filter(|it| it.kind() == Kind::Arg);
                let first = first.filter(|it| it.right_sibling().is_none());
                if first.and_then(Node::name) != Some(name) {
                    return;
                }
                format!("|{name}| {name}")
            }
            Kind::Numblock if name == "_1" => name.to_owned(),
            Kind::Itblock if name == "it" => name.to_owned(),
            _ => return,
        };
        let call = node.send_node().filter(|call| !call.has_arguments());
        let (Some(selector), Some(end)) = (call.and_then(Node::selector), node.loc(Part::End))
        else {
            return;
        };
        let at = Span::new(selector.start, end.end);
        let message = format!("Use `sort` instead of `sort_by {{ {block} }}`.");
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, "sort"));
    }
}
