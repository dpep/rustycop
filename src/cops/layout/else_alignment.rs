use crate::cops::support::alignment::Alignment;
use crate::cops::support::check_assignment::assignment_of;
use crate::cops::support::end_keyword_alignment::start_line_span;
use crate::cops::support::range_help::column_offset_between;
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ElseAlignment", |config| {
        let end = config.for_cop("Layout/EndAlignment");
        let style = end.get("EnforcedStyleAlignWith").and_then(Value::as_str);
        Ok(ElseAlignment {
            alignment: Alignment::new(config),
            aligns_with_assignment: style.is_some_and(|style| style != "keyword"),
        })
    })
}

struct ElseAlignment {
    alignment: Alignment,
    /// As `Layout/EndAlignment` does.
    aligns_with_assignment: bool,
}

impl Cop for ElseAlignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::Rescue, Kind::Case, Kind::CaseMatch])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(otherwise) = node.loc(Part::Else).filter(|&at| begins_its_line(cx, at)) else {
            return;
        };
        let base = match node.kind() {
            Kind::If => return self.check_if(node, cx),
            Kind::Rescue => base_of_rescue(node, cx),
            Kind::Case => last_keyword(node.when_branches()),
            _ => last_keyword(node.in_pattern_branches()),
        };
        if let Some(base) = base {
            self.check(base, otherwise, cx);
        }
    }
}

impl ElseAlignment {
    /// Checks each `elsif` as well, as what it lines up with is the same.
    fn check_if<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_done = |keyword| node.is_elsif() && begins_its_line(cx, keyword);
        if node.loc(Part::Keyword).is_none_or(is_done) {
            return;
        }
        let assigned = self.base_of_assigned(node);
        let mut next = Some(node);
        while let Some(branch) = next {
            let otherwise = branch.loc(Part::Else).filter(|&at| begins_its_line(cx, at));
            let Some(otherwise) = otherwise else {
                return;
            };
            if let Some(base) = assigned.or_else(|| first_keyword(branch)) {
                self.check(base, otherwise, cx);
            }
            next = branch.else_branch().filter(|branch| branch.is_elsif());
        }
    }

    /// Where the value of an assignment, or the last argument of a call, starts, or the
    /// assignment itself.
    fn base_of_assigned(&self, node: Node<'_>) -> Option<Span> {
        let outer = assignment_of(node).filter(|_| !node.is_elsif())?;
        let with_outer = self.aligns_with_assignment && node.first_line() <= outer.first_line();
        Some(if with_outer { outer } else { node }.span())
    }

    fn check<'a>(&self, base: Span, otherwise: Span, cx: &mut Cx<'a>) {
        let by = column_offset_between(cx, base, otherwise);
        if by == 0 {
            return;
        }
        let name = cx.text(base).split(is_space).next().unwrap_or_default();
        let message = format!("Align `{}` with `{name}`.", cx.text(otherwise));
        cx.offense_with_fix(otherwise, message, |fixer, cx| {
            self.alignment.shift_span(fixer, otherwise, by, cx);
        });
    }
}

/// The `if` or `unless` that an `elsif` belongs to.
fn first_keyword(node: Node<'_>) -> Option<Span> {
    let mut lineage = std::iter::once(node).chain(node.ancestors());
    let first = lineage.find(|node| node.is_if() || node.is_unless())?;
    first.loc(Part::Keyword)
}

fn last_keyword<'a>(branches: impl Iterator<Item = Node<'a>>) -> Option<Span> {
    branches.last()?.loc(Part::Keyword)
}

fn base_of_rescue(node: Node<'_>, cx: &Cx<'_>) -> Option<Span> {
    let parent = node.parent()?;
    let owner = match parent.kind() {
        Kind::Ensure => parent.parent()?,
        _ => parent,
    };
    match owner.kind() {
        Kind::Def | Kind::Defs => match owner.parent() {
            // `private def a`
            Some(call) if call.kind() == Kind::Send => call.loc(Part::Selector),
            _ => owner.loc(Part::Keyword),
        },
        Kind::Kwbegin => owner.loc(Part::Begin),
        Kind::Class | Kind::Module | Kind::Sclass => owner.loc(Part::Keyword),
        kind if kind.is_any_block() => Some(start_line_span(owner, cx)),
        _ => None,
    }
}
