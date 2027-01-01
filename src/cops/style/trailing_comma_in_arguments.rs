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
        // Most calls don't end with a bracket, which is cheaper to see.
        let end = node.span().end;
        let text = cx.source().text().as_bytes();
        if !matches!(text[..end as usize], [.., b')' | b']']) {
            return;
        }
        let Some(last) = node.last_argument() else {
            return;
        };
        let after = Span::new(last.span().end, end);
        if !after.is_empty() && (node.is_parenthesized() || node.is_method("[]")) {
            self.comma.check(node, node.arguments(), last, after, cx);
        }
    }
}
