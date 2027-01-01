//! Adapted from RuboCop's `layout/space_inside_array_percent_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_literal::percent_type;
use crate::cops::support::range_help::contents;
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideArrayPercentLiteral", |_| {
        let between = RubyRegex::new(r"[^\s\\](?:\\ )*( {2,})(?=\S)").map_err(ConfigError)?;
        Ok(SpaceInsideArrayPercentLiteral { between })
    })
}

struct SpaceInsideArrayPercentLiteral {
    between: RubyRegex,
}

impl Cop for SpaceInsideArrayPercentLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !matches!(percent_type(cx, node), Some("%i" | "%I" | "%w" | "%W")) {
            return;
        }
        let Some(inside) = contents(node) else { return };
        let text = cx.text(inside);
        let mut from = 0;
        while text[from..].contains("  ")
            && let Some(groups) = self.between.captures_from(text, from)
            && let Some((start, end)) = groups[1]
        {
            let space = Span::new(inside.start + start as u32, inside.start + end as u32);
            let message = "Use only a single space inside array percent literal.";
            cx.offense_with_fix(space, message, |fixer, _| fixer.replace(space, " "));
            from = end;
        }
    }
}
