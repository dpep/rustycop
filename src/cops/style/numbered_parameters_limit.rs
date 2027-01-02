//! Adapted from RuboCop's `style/numbered_parameters_limit.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NumberedParametersLimit", |config| {
        let max = config.limit("Max")?.min(9);
        Ok(NumberedParametersLimit { max })
    })
    .min_ruby(2, 7)
}

struct NumberedParametersLimit {
    max: i64,
}

impl Cop for NumberedParametersLimit {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Numblock])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let variables = node.descendants().filter(|it| it.kind() == Kind::Lvar);
        let mut names: Vec<&str> = variables.map(Node::source).filter(is_numbered).collect();
        names.sort_unstable();
        names.dedup();
        let (max, count) = (self.max, names.len() as i64);
        if count <= max {
            return;
        }
        let parameters = if max > 1 { "parameters" } else { "parameter" };
        let message =
            format!("Avoid using more than {max} numbered {parameters}; {count} detected.");
        cx.offense_with_fix(node, message, |_, cx| cx.exclude_limit("Max", count));
    }
}

fn is_numbered(name: &&str) -> bool {
    matches!(name.as_bytes(), [b'_', b'1'..=b'9'])
}
