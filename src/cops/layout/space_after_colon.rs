use crate::cops::support::util::{byte_at, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAfterColon", |_config| Ok(SpaceAfterColon))
}

struct SpaceAfterColon;

impl Cop for SpaceAfterColon {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Pair, Kind::Kwoptarg])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let colon = if node.kind() == Kind::Kwoptarg {
            let name = node.loc(Part::Name);
            name.map(|name| Span::new(name.end, name.end + 1))
        } else {
            node.loc(Part::Operator)
        };
        let Some(colon) = colon else {
            return;
        };
        let has_space = byte_at(cx, colon.end).is_some_and(|byte| is_space(byte.into()));
        if !has_space && byte_at(cx, colon.start) == Some(b':') && !node.is_value_omission() {
            cx.offense_with_fix(colon, "Space missing after colon.", |fixer, _| {
                fixer.insert_after(colon, " ");
            });
        }
    }
}
