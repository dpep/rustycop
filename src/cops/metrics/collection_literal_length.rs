use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Avoid hard coding large quantities of data in code. \
                       Prefer reading the data from an external source.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Metrics/CollectionLiteralLength", |config| {
        Ok(CollectionLiteralLength {
            max: match config.get("Max") {
                None => None,
                Some(_) => Some(usize::try_from(config.minimum("Max")?).unwrap_or(0)),
            },
        })
    })
}

struct CollectionLiteralLength {
    /// It is an offense to reach it.
    max: Option<usize>,
}

impl Cop for CollectionLiteralLength {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Array, Kind::Hash])
            .sends(&["[]"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(max) = self.max.filter(|&max| node.span().len() as usize >= max) else {
            return;
        };
        let elements = if node.kind() == Kind::Send {
            if !node.receiver().is_some_and(|on| on.is_global_const("Set")) {
                return;
            }
            node.arguments()
        } else {
            node.children()
        };
        if elements.take(max).count() == max {
            cx.offense(node, MESSAGE);
        }
    }
}
