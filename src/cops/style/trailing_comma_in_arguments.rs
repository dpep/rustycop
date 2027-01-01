use crate::cops::support::trailing_comma::TrailingComma;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingCommaInArguments", |config| {
        let comma = TrailingComma::new(config, "parameter of", "method call")?;
        Ok(TrailingCommaInArguments { comma })
    })
}

struct TrailingCommaInArguments {
    comma: TrailingComma,
}

impl Cop for TrailingCommaInArguments {
    fn interests(&self) -> Interests {
        Interests::new().every_call()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(last) = node.last_argument() else {
            return;
        };
        if node.is_parenthesized() || node.is_method("[]") {
            let after = Span::new(last.span().end, node.span().end);
            self.comma.check(node, node.arguments(), last, after, cx);
        }
    }
}
