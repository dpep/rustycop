use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::empty_lines_around_body::{BodyStyle, EmptyLinesAroundBody};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundClassBody", |config| {
        let styles = [
            ("empty_lines", BodyStyle::EmptyLines),
            (
                "empty_lines_except_namespace",
                BodyStyle::EmptyLinesExceptNamespace,
            ),
            ("empty_lines_special", BodyStyle::EmptyLinesSpecial),
            ("no_empty_lines", BodyStyle::NoEmptyLines),
            ("beginning_only", BodyStyle::BeginningOnly),
            ("ending_only", BodyStyle::EndingOnly),
        ];
        Ok(EmptyLinesAroundClassBody(EmptyLinesAroundBody {
            kind: "class",
            style: EnforcedStyle::new(config, &styles)?.chosen(),
        }))
    })
}

struct EmptyLinesAroundClassBody(EmptyLinesAroundBody);

impl Cop for EmptyLinesAroundClassBody {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Sclass])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let parent = node.parent_class().filter(|_| node.kind() == Kind::Class);
        let opening = parent.map_or(node.span().start, |parent| parent.span().end);
        self.0.check(node, node.body(), opening, cx);
    }
}
