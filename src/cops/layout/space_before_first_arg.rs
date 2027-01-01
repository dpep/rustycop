use crate::cops::support::preceding_following_alignment::is_aligned_with_something;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::{is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceBeforeFirstArg", |config| {
        let alignment = config.get("AllowForAlignment");
        Ok(SpaceBeforeFirstArg {
            allows_alignment: alignment.is_some_and(Value::is_truthy),
        })
    })
}

struct SpaceBeforeFirstArg {
    allows_alignment: bool,
}

impl Cop for SpaceBeforeFirstArg {
    fn interests(&self) -> Interests {
        Interests::new().every_call().tokens()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(first) = node.first_argument() else {
            return;
        };
        let argument = first.span();
        let before = &cx.source().text().as_bytes()[..argument.start as usize];
        let is_single_space =
            matches!(before, [.., code, b' '] if !is_space((*code).into()) && *code != b'\\');
        if is_single_space
            || before.last() == Some(&b'(')
            || node.is_parenthesized()
            || node.is_operator_method()
            || node.is_setter_method()
        {
            return;
        }
        let side = Space {
            side: Side::Left,
            ..Space::default()
        };
        let space = Span::new(
            with_surrounding_space(cx, argument, side).start,
            argument.start,
        );
        if space.len() == 1 {
            return;
        }
        let Some(name) = node.loc(Part::Selector) else {
            return;
        };
        let is_wrong = name.end == argument.start
            || same_line(cx, argument, node)
                && !(self.allows_alignment && is_aligned_with_something(cx, argument));
        if is_wrong {
            let message = "Put one space between the method name and the first argument.";
            cx.offense_with_fix(space, message, |fixer, _| fixer.replace(space, " "));
        }
    }
}
