//! Adapted from RuboCop's `lint/rescue_type.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RescueType", |_config| Ok(RescueType))
}

struct RescueType;

impl Cop for RescueType {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(rescued) = node.place(0) else {
            return;
        };
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let (invalid, valid): (Vec<Node<'_>>, Vec<Node<'_>>) =
            node.exceptions().partition(|it| it.is_any(&INVALID));
        if invalid.is_empty() {
            return;
        }
        let message = format!(
            "Rescuing from `{}` will raise a `TypeError` instead of catching the actual exception.",
            sources(&invalid)
        );
        cx.offense_with_fix(keyword.to(rescued.span()), message, |fixer, _| {
            let space = if valid.is_empty() { "" } else { " " };
            let at = Span::new(keyword.end, rescued.span().end);
            fixer.replace(at, format!("{space}{}", sources(&valid)));
        });
    }
}

const INVALID: [Kind; 12] = [
    Kind::Array,
    Kind::Complex,
    Kind::Dstr,
    Kind::False,
    Kind::Float,
    Kind::Hash,
    Kind::Nil,
    Kind::Int,
    Kind::Rational,
    Kind::Str,
    Kind::Sym,
    Kind::True,
];

fn sources(nodes: &[Node<'_>]) -> String {
    let sources: Vec<&str> = nodes.iter().map(|node| node.source()).collect();
    sources.join(", ")
}
