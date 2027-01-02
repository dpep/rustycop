//! Adapted from RuboCop's `style/unpack_first.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Literal, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/UnpackFirst", |_config| Ok(UnpackFirst)).min_ruby(2, 4)
}

struct UnpackFirst;

impl Cop for UnpackFirst {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["first", "[]", "slice", "at"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let takes_first = match (node.method_name(), arguments.next()) {
            (Some("first"), argument) => argument.is_none(),
            (_, Some(index)) => {
                matches!(index.value(), Some(Literal::Int(0))) && arguments.next().is_none()
            }
            _ => false,
        };
        let unpack = node.receiver().filter(|unpack| {
            takes_first
                && unpack.kind().is_call()
                && unpack.is_method("unpack")
                && unpack.receiver().is_some()
                && unpack.arguments().count() == 1
        });
        let Some(unpack) = unpack else {
            return;
        };
        let (Some(format), Some(selector)) = (unpack.first_argument(), unpack.selector()) else {
            return;
        };
        let at = Span::new(selector.start, node.span().end);
        let message = format!(
            "Use `unpack1({})` instead of `{}`.",
            format.source(),
            cx.text(at)
        );
        cx.offense_with_fix(at, message, |fixer, _| {
            fixer.remove(Span::new(unpack.span().end, node.span().end));
            fixer.replace(selector, "unpack1");
        });
    }
}
