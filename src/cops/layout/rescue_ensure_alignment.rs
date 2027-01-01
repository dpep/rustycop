use crate::cops::support::alignment::Alignment;
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::cops::support::util::{begins_its_line, is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/RescueEnsureAlignment", |config| {
        let begin_end = config.for_cop("Layout/BeginEndAlignment");
        let style = begin_end.get("EnforcedStyleAlignWith");
        Ok(RescueEnsureAlignment {
            aligns_with_line: begin_end.get("Enabled").is_some_and(Value::is_truthy)
                && style.and_then(Value::as_str) == Some("start_of_line"),
            uses_tabs: Alignment::new(config).uses_tabs,
        })
    })
}

struct RescueEnsureAlignment {
    aligns_with_line: bool,
    uses_tabs: bool,
}

impl Cop for RescueEnsureAlignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody, Kind::Ensure])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Resbody && is_rescue_modifier(cx, node) {
            return;
        }
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        let Some(other) = alignment_node(keyword, node, cx) else {
            return;
        };
        let start = self.alignment_start(other, cx);
        let (column, own_column) = (cx.column(start), cx.column(keyword.start));
        if column == own_column || cx.line(start) == cx.line(keyword.start) {
            return;
        }
        let end = end_of_beginning(other).map_or(start, |span| span.end);
        let message = format!(
            "`{}` at {}, {} is not aligned with `{}` at {}, {}.",
            cx.text(keyword),
            cx.line(keyword.start),
            own_column,
            cx.text(Span::new(start, end.max(start))),
            cx.line(start),
            column,
        );
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            let line = cx.source().line_span(cx.line(keyword.start));
            let space = Span::new(line.start, keyword.start);
            let is_first = cx.text(space).chars().all(is_space);
            if is_first && let Some(indentation) = self.indentation(start, cx) {
                fixer.replace(space, indentation);
            }
        });
    }
}

impl RescueEnsureAlignment {
    /// `alignment_location`
    fn alignment_start(&self, node: Node<'_>, cx: &Cx<'_>) -> u32 {
        let line = if self.aligns_with_line {
            node.first_line()
        } else if let Some(send) = node.send_node().filter(|_| node.kind().is_any_block()) {
            send.last_line()
        } else {
            return node.span().start;
        };
        let at = cx.source().line_span(line);
        let text = cx.text(at);
        at.start + (text.len() - text.trim_start_matches(is_space).len()) as u32
    }

    /// Spaces would be turned into tabs again in a project that indents with tabs, and
    /// land on another column.
    fn indentation(&self, start: u32, cx: &Cx<'_>) -> Option<String> {
        if !self.uses_tabs {
            return Some(" ".repeat(cx.column(start) as usize));
        }
        let line = cx.source().line_span(cx.line(start));
        begins_its_line(cx, Span::new(start, start))
            .then(|| cx.text(Span::new(line.start, start)).to_owned())
    }
}

/// What the keyword should line up with.
fn alignment_node<'a>(keyword: Span, node: Node<'a>, cx: &Cx<'a>) -> Option<Node<'a>> {
    let owner = node.ancestors().find(|ancestor| {
        let kind = ancestor.kind();
        let others = [Kind::Kwbegin, Kind::Class, Kind::Module, Kind::Sclass];
        others.contains(&kind) || kind.is_any_def() || kind.is_any_block()
    })?;
    if owner.kind() == Kind::Kwbegin {
        return Some(owner);
    }
    if owner.kind().is_any_block() && is_aligned_with_method(keyword, owner, cx) {
        return None;
    }
    let parent = owner.parent();
    let is_assigned =
        |parent: &Node<'a>| parent.is_assignment() && same_line(cx, owner.span(), parent.span());
    let is_modifier = |parent: &Node<'a>| {
        let alternatives = ["public_class_method", "private_class_method"];
        owner.kind().is_any_def()
            && (parent.is_access_modifier()
                || parent
                    .method_name()
                    .is_some_and(|name| alternatives.contains(&name)))
    };
    let wrapper = parent.filter(|parent| is_assigned(parent) || is_modifier(parent));
    Some(wrapper.unwrap_or(owner))
}

/// `aligned_with_line_break_method?`: with the name of the block's method or the dot
/// before it, on the line of `do`.
fn is_aligned_with_method(keyword: Span, block: Node<'_>, cx: &Cx<'_>) -> bool {
    let (Some(send), Some(begin)) = (block.send_node(), block.loc(Part::Begin)) else {
        return false;
    };
    let name = match send.kind() {
        Kind::Send | Kind::Csend => send.loc(Part::Selector),
        _ => Some(send.span()),
    };
    [send.loc(Part::Dot), name]
        .into_iter()
        .flatten()
        .any(|at| same_line(cx, begin, at) && cx.column(keyword.start) == cx.column(at.start))
}

/// The last part of a node that the message quotes.
fn end_of_beginning(node: Node<'_>) -> Option<Span> {
    match node.kind() {
        Kind::Block | Kind::Numblock | Kind::Itblock | Kind::Kwbegin => node.loc(Part::Begin),
        Kind::Sclass => node.identifier().map(Node::span),
        Kind::Masgn | Kind::OpAsgn | Kind::OrAsgn | Kind::AndAsgn => node.lhs().map(Node::span),
        kind if kind.is_any_def() || Kind::ASSIGNMENTS.contains(&kind) => node.loc(Part::Name),
        _ => match node.receiver() {
            Some(receiver) => Some(receiver.span()),
            None => node.first_child()?.loc(Part::Name),
        },
    }
}
