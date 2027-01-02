//! Adapted from RuboCop's `style/redundant_capital_w.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_literal::percent_type;
use crate::cops::support::util::double_quotes_required;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantCapitalW", |_config| Ok(RedundantCapitalW))
}

struct RedundantCapitalW;

impl Cop for RedundantCapitalW {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let needs_interpolation =
            |it: Node<'_>| it.kind() == Kind::Dstr || double_quotes_required(it.source());
        let Some(begin) = node.loc(Part::Begin) else {
            return;
        };
        if percent_type(cx, node) != Some("%W") || node.children().any(needs_interpolation) {
            return;
        }
        let message = "Do not use `%W` unless interpolation is needed. If not, use `%w`.";
        cx.offense_with_fix(node, message, |fixer, cx| {
            fixer.replace(begin, cx.text(begin).replace('W', "w"));
        });
    }
}
