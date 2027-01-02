//! Adapted from RuboCop's `style/collection_querying.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CollectionQuerying", |config| {
        let active_support = config.all_cops("ActiveSupportExtensionsEnabled");
        Ok(CollectionQuerying {
            has_active_support: active_support.is_some_and(Value::is_truthy),
        })
    })
}

struct CollectionQuerying {
    has_active_support: bool,
}

impl Cop for CollectionQuerying {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["count"])
    }

    fn on_node<'a>(&self, count: Node<'a>, cx: &mut Cx<'a>) {
        let block = count.block_node();
        let Some(question) = sent_to(block.unwrap_or(count)) else {
            return;
        };
        let mut arguments = count.arguments();
        let argument = arguments.next();
        let takes_block = argument.is_some_and(|it| it.kind() == Kind::BlockPass);
        if count.receiver().is_none()
            || argument.is_some() && (block.is_some() || !takes_block)
            || !arguments.is_empty()
        {
            return;
        }
        let Some(prefer) = self.replacement(question, block.is_some() || takes_block) else {
            return;
        };
        let (Some(name), Some(operator)) = (count.selector(), question.selector()) else {
            return;
        };
        let at = Span::new(name.start, question.span().end);
        cx.offense_with_fix(at, format!("Use `{prefer}` instead."), |fixer, cx| {
            if prefer == "!empty?" {
                fixer.insert_before(count, "!");
                fixer.replace(name, "empty?");
            } else {
                fixer.replace(name, prefer);
            }
            let rest = question.loc(Part::Dot).unwrap_or(operator);
            let left = Space {
                side: Side::Left,
                ..Space::default()
            };
            let rest = Span::new(rest.start, question.span().end);
            fixer.remove(with_surrounding_space(cx, rest, left));
        });
    }
}

impl CollectionQuerying {
    /// `replacement_method`, if it can stand there
    fn replacement(&self, question: Node<'_>, has_block: bool) -> Option<&'static str> {
        let mut arguments = question.arguments();
        let number = match arguments.next() {
            None => None,
            Some(number) => match number.value()? {
                Literal::Int(number) => Some(number),
                _ => return None,
            },
        };
        if !arguments.is_empty() {
            return None;
        }
        match (question.method_name()?, number, has_block) {
            ("positive?", None, true) | (">" | "!=", Some(0), true) => Some("any?"),
            ("zero?", None, true) | ("==", Some(0), true) => Some("none?"),
            ("==", Some(1), true) => Some("one?"),
            (">", Some(1), true) => self.has_active_support.then_some("many?"),
            ("positive?", None, false) | (">" | "!=", Some(0), false) => {
                (!is_receiver_with_dot(question)).then_some("!empty?")
            }
            ("zero?", None, false) | ("==", Some(0), false) => Some("empty?"),
            _ => None,
        }
    }
}

/// `receiver_of_call?`, which compares code
fn is_receiver_with_dot(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind().is_call()
            && parent.loc(Part::Dot).is_some()
            && parent.receiver().is_some_and(|it| it.same_code(node))
    })
}
