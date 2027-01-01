use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/NestedParenthesizedCalls", |config| {
        Ok(NestedParenthesizedCalls(AllowedMethods::new(config)))
    })
}

struct NestedParenthesizedCalls(AllowedMethods);

impl Cop for NestedParenthesizedCalls {
    fn interests(&self) -> Interests {
        Interests::new().every_call()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_parenthesized() {
            return;
        }
        for nested in node.children().filter(|child| child.kind().is_call()) {
            let (Some(first), Some(last)) = (nested.first_argument(), nested.last_argument())
            else {
                continue;
            };
            if nested.is_parenthesized()
                || nested.is_setter_method()
                || nested.is_operator_method()
                || self.is_allowed(node, nested)
            {
                continue;
            }
            let message = format!(
                "Add parentheses to nested method call `{}`.",
                nested.source()
            );
            cx.offense_with_fix(nested, message, |fixer, cx| {
                let space = Space {
                    side: Side::Left,
                    whitespace: true,
                    continuations: true,
                    ..Space::default()
                };
                let space = with_surrounding_space(cx, first.span().at_start(), space);
                fixer.replace(space, "(");
                fixer.insert_after(last, ")");
            });
        }
    }
}

impl NestedParenthesizedCalls {
    fn is_allowed(&self, outer: Node<'_>, nested: Node<'_>) -> bool {
        outer.arguments().count() == 1
            && nested.arguments().count() == 1
            && nested.method_name().is_some_and(|name| self.0.allow(name))
    }
}
