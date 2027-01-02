//! Adapted from RuboCop's `style/min_max_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MinMaxComparison", |_| Ok(MinMaxComparison))
}

struct MinMaxComparison;

impl Cop for MinMaxComparison {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((is_greater, left, right)) = node.condition().and_then(comparison) else {
            return;
        };
        let (Some(yes), Some(no)) = (node.place(1), node.place(2)) else {
            return;
        };
        let takes_greater = if left.same_code(yes) && right.same_code(no) {
            is_greater
        } else if left.same_code(no) && right.same_code(yes) {
            !is_greater
        } else {
            return;
        };
        let method = if takes_greater { "max" } else { "min" };
        let prefer = format!("[{}, {}].{method}", left.source(), right.source());
        let message = format!("Use `{prefer}` instead.");
        cx.offense_with_fix(node, message, |fixer, _| {
            if !node.is_elsif() {
                fixer.replace(node, prefer);
                return;
            }
            let above = node.parent().and_then(|it| it.loc(Part::Else));
            if let (Some(above), Some(below), Some(last)) =
                (above, node.loc(Part::Else), node.else_branch())
            {
                fixer.remove(Span::new(above.start, below.start));
                fixer.replace(last, prefer);
            }
        });
    }
}

/// `comparison_condition`, and whether it asks for the greater one.
fn comparison(mut condition: Node<'_>) -> Option<(bool, Node<'_>, Node<'_>)> {
    if condition.kind() == Kind::Begin {
        let mut inside = condition.children();
        condition = inside.next()?;
        inside.next().is_none().then_some(())?;
    }
    let is_greater = match condition.method_name()? {
        ">" | ">=" => true,
        "<" | "<=" => false,
        _ => return None,
    };
    let mut arguments = condition.arguments();
    let right = arguments.next().filter(|_| arguments.is_empty())?;
    let left = condition.receiver()?;
    (condition.kind() == Kind::Send).then_some((is_greater, left, right))
}
