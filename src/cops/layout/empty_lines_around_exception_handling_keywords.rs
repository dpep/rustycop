use crate::cops::support::empty_lines_around_body::{end_of_block_opening, report_extra};
use crate::cops::support::lines::{is_empty_line, line_start, next_line};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new(
        "Layout/EmptyLinesAroundExceptionHandlingKeywords",
        |config| {
            let other = "Layout/EmptyLinesAroundBlockBody";
            let blocks = config.for_cop(other);
            let style = blocks.get("EnforcedStyle").and_then(Value::as_str);
            Ok(EmptyLinesAroundExceptionHandlingKeywords {
                blocks_want_lines: config.is_enabled(other) && style == Some("empty_lines"),
            })
        },
    )
}

struct EmptyLinesAroundExceptionHandlingKeywords {
    /// The lines at either end of a block are then `Layout/EmptyLinesAroundBlockBody`'s.
    blocks_want_lines: bool,
}

impl Cop for EmptyLinesAroundExceptionHandlingKeywords {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Rescue, Kind::Ensure])
    }

    fn on_node<'a>(&self, body: Node<'a>, cx: &mut Cx<'a>) {
        let Some(owner) = body.parent() else {
            return;
        };
        let is_body = match owner.kind() {
            Kind::Def | Kind::Defs => !owner.is_endless(),
            Kind::Kwbegin => body.left_sibling().is_none(),
            kind => kind.is_any_block(),
        };
        let Some(end) = owner.loc(Part::End).filter(|_| is_body) else {
            return;
        };
        let last_line = line_start(cx, end.start);
        if last_line <= last_part(body) {
            return;
        }
        let second = next_line(cx, owner.span().start);
        for keyword in keywords(body) {
            if second.is_none_or(|second| keyword.start < second) {
                continue;
            }
            let word = cx.text(keyword);
            let is_shared = self.blocks_want_lines && owner.kind().is_any_block();
            let message =
                |location: &str| format!("Extra empty line detected {location} the `{word}`.");
            if let Some(after) = next_line(cx, keyword.start)
                && is_empty_line(cx, after)
                && !(is_shared && is_blank(Span::new(after, last_line), cx))
            {
                report_extra(after, message("after"), cx);
            }
            let start = line_start(cx, keyword.start);
            let before = line_start(cx, start - 1);
            let is_first = || {
                let opening = end_of_block_opening(owner).and_then(|at| next_line(cx, at));
                opening.is_some_and(|opening| {
                    opening <= start && is_blank(Span::new(opening, start), cx)
                })
            };
            if is_empty_line(cx, before) && !(is_shared && is_first()) {
                report_extra(before, message("before"), cx);
            }
        }
    }
}

/// What must not be on the line of the `end`: the last branch of a `rescue`, as far as
/// it starts there, or the whole `ensure`.
fn last_part(body: Node<'_>) -> u32 {
    if body.kind() != Kind::Rescue {
        return body.span().end;
    }
    let last = body.resbody_branches().last().map(|branch| branch.span());
    let start = body.loc(Part::Else).or(last);
    start.map_or(0, |part| part.start)
}

/// `keyword_locations`, in RuboCop's order: two of them may have one line between them.
fn keywords(body: Node<'_>) -> Vec<Span> {
    let mut keywords = Vec::new();
    let mut rescue = Some(body);
    if body.kind() == Kind::Ensure {
        keywords.extend(body.loc(Part::Keyword));
        rescue = body.place(0);
    }
    if let Some(rescue) = rescue.filter(|node| node.kind() == Kind::Rescue) {
        keywords.extend(rescue.loc(Part::Else));
        let branches = rescue.resbody_branches();
        keywords.extend(branches.filter_map(|branch| branch.loc(Part::Keyword)));
    }
    keywords
}

fn is_blank(at: Span, cx: &Cx<'_>) -> bool {
    cx.text(at).chars().all(is_space)
}
