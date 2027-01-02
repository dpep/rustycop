//! Adapted from rubocop-performance's `performance/count.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, from_selector, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Pattern, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Count", |_| Ok(Count))
}

static CANDIDATE: Pattern = Pattern::new(
    "{(block $(call _ {:select :filter :find_all :reject}) ...)
      $(call _ {:select :filter :find_all :reject} (block_pass _))}",
);

struct Count;

impl Cop for Count {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["count", "length", "size"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver().filter(|_| !node.has_arguments()) else {
            return;
        };
        let Some(selection) = CANDIDATE.captures::<Node>(receiver) else {
            return;
        };
        if node.parent().is_some_and(|it| it.kind() == Kind::Block)
            || receiver.kind() == Kind::Block && receiver.body().is_none()
        {
            return;
        }
        let (Some(at), Some(selector)) = (from_selector(selection, node), selection.selector())
        else {
            return;
        };
        let (name, counter) = (selection.method_name(), node.method_name());
        let (name, counter) = (name.unwrap_or_default(), counter.unwrap_or_default());
        let message = format!("Use `count` instead of `{name}...{counter}`.");
        cx.offense_with_fix(at, message, |fixer, cx| {
            let Some(dot) = node.loc(Part::Dot) else {
                return;
            };
            let space = Space {
                side: Side::Left,
                ..Space::default()
            };
            let call = Span::new(dot.start, node.span().end);
            fixer.remove(with_surrounding_space(cx, call, space));
            fixer.replace(selector, "count");
            if name == "reject" && negate(fixer, receiver).is_none() {
                cx.hand_over("RuboCop fails to negate this `reject`");
            }
        });
    }
}

/// `negate_reject`
fn negate(fixer: &mut Fixer, rejected: Node<'_>) -> Option<()> {
    if rejected.kind() == Kind::Block {
        let body = rejected.body()?;
        let last = match body.kind() {
            Kind::Begin => body.children().last()?,
            _ => body,
        };
        fixer.replace(last, format!("!({})", last.source()));
        return Some(());
    }
    let begin = rejected.loc(Part::Begin)?;
    let block = rejected.last_argument()?.first_child()?;
    let text = match block.name().filter(|_| block.kind() == Kind::Sym) {
        Some(method) => format!(" {{ |element| !element.{method} }}"),
        None => format!(" {{ !{}.call }}", block.source()),
    };
    fixer.replace(Span::new(begin.start, rejected.span().end), text);
    Some(())
}
