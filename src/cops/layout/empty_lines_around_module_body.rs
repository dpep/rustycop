use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::empty_lines_around_body::{BodyStyle, EmptyLinesAroundBody};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundModuleBody", |config| {
        let styles = [
            ("empty_lines", BodyStyle::EmptyLines),
            (
                "empty_lines_except_namespace",
                BodyStyle::EmptyLinesExceptNamespace,
            ),
            ("empty_lines_special", BodyStyle::EmptyLinesSpecial),
            ("no_empty_lines", BodyStyle::NoEmptyLines),
        ];
        Ok(EmptyLinesAroundModuleBody(EmptyLinesAroundBody {
            kind: "module",
            style: EnforcedStyle::new(config, &styles)?.chosen(),
        }))
    })
}

struct EmptyLinesAroundModuleBody(EmptyLinesAroundBody);

impl Cop for EmptyLinesAroundModuleBody {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        self.0.check(node, node.body(), node.span().start, cx);
    }
}
