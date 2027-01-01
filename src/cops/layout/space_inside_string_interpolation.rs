use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::surrounding_space::{Delimiters, SurroundingSpace};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

const SPACE: SurroundingSpace = SurroundingSpace {
    place: "inside string interpolation",
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceInsideStringInterpolation", |config| {
        let styles = [("space", true), ("no_space", false)];
        Ok(SpaceInsideStringInterpolation {
            wants_space: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct SpaceInsideStringInterpolation {
    wants_space: bool,
}

impl Cop for SpaceInsideStringInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr, Kind::Xstr, Kind::Dsym, Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let parts = node.children();
        for interpolation in parts.filter(|part| part.kind() == Kind::Begin) {
            let Span { start, end } = interpolation.span();
            let at = Delimiters {
                left: Span::new(start, start + 2),
                right: Span::new(end - 1, end),
            };
            let inside = cx.text(Span::new(at.left.end, at.right.start));
            if inside.contains('\n') || inside.chars().all(is_space) {
                continue;
            }
            if self.wants_space {
                SPACE.space_offenses(interpolation, at, (false, false), cx);
            } else {
                SPACE.no_space_offenses(interpolation, at, (false, false), cx);
            }
        }
    }
}
