use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::byte_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAroundBlockParameters", |config| {
        let styles = [("space", true), ("no_space", false)];
        let style = EnforcedStyle::of(config, "EnforcedStyleInsidePipes", &styles)?;
        Ok(SpaceAroundBlockParameters {
            wants_space: style.chosen(),
            leaves_parentheses: config.is_enabled("Layout/SpaceInsideParens"),
        })
    })
}

struct SpaceAroundBlockParameters {
    wants_space: bool,
    /// Another cop checks inside those of a lambda.
    leaves_parentheses: bool,
}

impl Cop for SpaceAroundBlockParameters {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Block])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(parameters) = node.args() else {
            return;
        };
        let (Some(open), Some(close)) = (parameters.loc(Part::Begin), parameters.loc(Part::End))
        else {
            return;
        };
        let (Some(first), Some(last)) = (parameters.first_child(), parameters.children().last())
        else {
            return;
        };
        let is_tight = open.end == first.span().start && close.start == last.span().end;
        let is_fine = is_tight && !self.wants_space;
        if !is_fine && !(self.leaves_parentheses && cx.text(open) == "(") {
            let end = end_of_last(parameters, last, cx);
            self.check_inside(Span::new(open.end, close.start), first, last, end, cx);
        }
        if let Some(body) = node.body()
            && body.span().start == close.end
        {
            let message = "Space after closing `|` missing.";
            cx.offense_with_fix(close, message, |fixer, _| {
                fixer.insert_after(close.at_end(), " ");
            });
        }
        for parameter in parameters.children() {
            check_before(parameter, cx);
        }
    }
}

impl SpaceAroundBlockParameters {
    fn check_inside<'a>(
        &self,
        inside: Span,
        first: Node<'a>,
        last: Node<'a>,
        end: u32,
        cx: &mut Cx<'a>,
    ) {
        let start = first.span().start;
        if !self.wants_space {
            avoid_space(inside.start, start, "Space before first", cx);
            avoid_space(end, inside.end, "Space after last", cx);
            return;
        }
        if inside.start == start {
            let message = "Space before first block parameter missing.";
            cx.offense_with_fix(first, message, |fixer, _| fixer.insert_before(first, " "));
        } else {
            avoid_space(inside.start, start - 1, "Extra space before first", cx);
        }
        if end == inside.end {
            let message = "Space after last block parameter missing.";
            cx.offense_with_fix(last, message, |fixer, _| {
                fixer.insert_after(Span::new(end, end), " ");
            });
        } else {
            avoid_space(end + 1, inside.end, "Extra space after last", cx);
        }
    }
}

/// Where the last parameter ends, with the comma of `|a,|`.
fn end_of_last(parameters: Node<'_>, last: Node<'_>, cx: &Cx<'_>) -> u32 {
    let end = last.span().end;
    let after = cx.text(Span::new(end, parameters.span().end));
    after.find(',').map_or(end, |comma| end + comma as u32 + 1)
}

fn check_before<'a>(parameter: Node<'a>, cx: &mut Cx<'a>) {
    if parameter.kind() == Kind::Mlhs {
        for nested in parameter.children() {
            check_before(nested, cx);
        }
    }
    let start = parameter.span().start;
    // One space is fine, and is what nearly all have.
    let before = byte_at(cx, start.saturating_sub(2));
    if !matches!(before, Some(b' ' | b'\t' | b'\n')) {
        return;
    }
    let side = Space {
        side: Side::Left,
        ..Space::default()
    };
    let spaced = with_surrounding_space(cx, parameter, side);
    avoid_space(
        spaced.start,
        start.saturating_sub(1),
        "Extra space before",
        cx,
    );
}

fn avoid_space(start: u32, end: u32, what: &str, cx: &mut Cx<'_>) {
    if start >= end {
        return;
    }
    let space = Span::new(start, end);
    if !cx.text(space).contains('\n') {
        let message = format!("{what} block parameter detected.");
        cx.offense_with_fix(space, message, |fixer, _| fixer.remove(space));
    }
}
