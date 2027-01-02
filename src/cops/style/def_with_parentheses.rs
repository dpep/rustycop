//! Adapted from RuboCop's `style/def_with_parentheses.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DefWithParentheses", |_config| Ok(DefWithParentheses))
}

struct DefWithParentheses;

impl Cop for DefWithParentheses {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let args = node.args();
        let args = args.filter(|args| args.has_span() && args.first_child().is_none());
        let Some(Span { start, end }) = args.map(Node::span) else {
            return;
        };
        let has_semicolon = cx.source().text()[end as usize..].starts_with(';');
        let separates = match node.loc(Part::Assignment) {
            Some(sign) => {
                let space = cx.text(Span::new(end, sign.start)).replace("\\\n", " ");
                space.is_empty() || space.contains(|c| c != ' ' && c != '\t')
            }
            None => node.is_single_line(),
        };
        if has_semicolon || !separates {
            let message =
                "Omit the parentheses in defs when the method doesn't accept any arguments.";
            let parentheses = Span::new(start, end);
            cx.offense_with_fix(parentheses, message, |fixer, _| fixer.remove(parentheses));
        }
    }
}
