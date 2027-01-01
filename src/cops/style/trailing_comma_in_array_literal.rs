use crate::cops::support::trailing_comma::TrailingComma;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingCommaInArrayLiteral", |config| {
        let comma = TrailingComma::new(config, "item of", "array")?;
        Ok(TrailingCommaInArrayLiteral { comma })
    })
}

struct TrailingCommaInArrayLiteral {
    comma: TrailingComma,
}

impl Cop for TrailingCommaInArrayLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.has_square_brackets() {
            self.comma.check_literal(node, cx);
        }
    }
}
