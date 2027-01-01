use crate::cops::support::util::byte_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/BooleanSymbol", |_config| Ok(BooleanSymbol))
}

struct BooleanSymbol;

impl Cop for BooleanSymbol {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Sym])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        // Cheaper than the name, which an escape could only spell between delimiters.
        let Span { start, end } = node.span();
        let last = byte_at(cx, end.saturating_sub(1));
        let can_be_boolean = last == Some(b'e') && end - start <= 6;
        if last.is_some_and(|last| last.is_ascii_alphanumeric()) && !can_be_boolean {
            return;
        }
        let Some(name @ ("true" | "false")) = node.name() else {
            return;
        };
        let parent = node.parent();
        if parent.is_some_and(Node::is_percent_symbol_array) {
            return;
        }
        let message = format!("Symbol with a boolean name - you probably meant to use `{name}`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            let label = parent.filter(|pair| {
                pair.kind() == Kind::Pair
                    && pair.has_colon()
                    && pair.key().is_some_and(|key| key.is(node))
            });
            if let Some(colon) = label.and_then(|pair| pair.loc(Part::Operator)) {
                fixer.remove(colon);
                fixer.replace(node, format!("{} =>", node.source()));
            } else {
                fixer.replace(node, node.source().replace(':', ""));
            }
        });
    }
}
