use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::parser_tokens::token_at;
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
        Interests::new()
            .kinds(&[Kind::Dstr, Kind::Xstr, Kind::Dsym, Kind::Regexp])
            .tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let parts = node.children();
        for interpolation in parts.filter(|part| part.kind() == Kind::Begin) {
            let Some(at) = delimiters(interpolation.span(), cx) else {
                continue;
            };
            if self.wants_space {
                SPACE.space_offenses(interpolation, at, (false, false), cx);
            } else {
                SPACE.no_space_offenses(interpolation, at, (false, false), cx);
            }
        }
    }
}

/// `None` for an interpolation on more than one line, and an empty one.
fn delimiters(at: Span, cx: &Cx<'_>) -> Option<Delimiters> {
    let Span { start, end } = at;
    let (left, right) = (Span::new(start, start + 2), Span::new(end - 1, end));
    let inside = cx.text(Span::new(left.end, right.start));
    if inside.contains('\n') {
        return None;
    }
    let is_continued = cx.source().text()[..start as usize].ends_with("\\\n");
    if is_continued && let Some(swallowed) = delimiters_without_opener(at, cx) {
        return swallowed;
    }
    (!inside.chars().all(is_space)).then_some(Delimiters { left, right })
}

/// RuboCop goes by tokens, and after a line that ends in `\` it has none for `#{`. Then
/// the next one counts as the opener. `None` if there is one.
fn delimiters_without_opener(at: Span, cx: &Cx<'_>) -> Option<Option<Delimiters>> {
    let tokens = cx.tokens();
    let first = tokens.partition_point(|token| token.span.start < at.start);
    if tokens.get(first)?.span.start == at.start {
        return None;
    }
    let (left, after) = token_at(cx, tokens, first);
    let last = first + tokens[first..].iter().position(|t| t.span.end >= at.end)?;
    let right = tokens[last].span;
    Some((after != last).then_some(Delimiters { left, right }))
}
