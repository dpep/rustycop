use crate::cops::support::trailing_comma::TrailingComma;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingCommaInHashLiteral", |config| {
        let comma = TrailingComma::new(config, "item of", "hash")?;
        Ok(TrailingCommaInHashLiteral { comma })
    })
}

struct TrailingCommaInHashLiteral {
    comma: TrailingComma,
}

impl Cop for TrailingCommaInHashLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.comma.check_literal(node, cx);
    }
}
