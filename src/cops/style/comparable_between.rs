//! Adapted from RuboCop's `style/comparable_between.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ComparableBetween", |_| Ok(ComparableBetween))
}

struct ComparableBetween;

impl Cop for ComparableBetween {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::And])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let sides = node.lhs().zip(node.rhs());
        let sides = sides.and_then(|(left, right)| Some((comparison(left)?, comparison(right)?)));
        let Some((left, right)) = sides else {
            return;
        };
        // The value is greater than one and less than the other, in the order they come.
        let (min, max) = if left.greater.same_code(right.less) {
            (left, right)
        } else if left.less.same_code(right.greater) {
            (right, left)
        } else {
            return;
        };
        let (min, max) = (min.written, max.written);
        // RuboCop takes what both have, and for a limit what the value isn't.
        let is_in_both = |it: &Node<'_>| max.iter().any(|other| other.same_code(*it));
        let Some(value) = min.into_iter().find(is_in_both) else {
            return;
        };
        let limit = |both: [Node<'a>; 2]| {
            let mut other = both.into_iter().filter(|it| !it.same_code(value));
            other.next().unwrap_or(value).source()
        };
        let prefer = format!(
            "{}.between?({}, {})",
            value.source(),
            limit(min),
            limit(max)
        );
        let message = format!("Prefer `{prefer}` over logical comparison.");
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, prefer));
    }
}

#[derive(Clone, Copy)]
struct Comparison<'a> {
    less: Node<'a>,
    greater: Node<'a>,
    written: [Node<'a>; 2],
}

fn comparison(node: Node<'_>) -> Option<Comparison<'_>> {
    let (name, left) = (node.method_name()?, node.receiver()?);
    let mut arguments = node.arguments();
    let right = arguments.next().filter(|_| arguments.is_empty())?;
    let (less, greater) = match name {
        "<=" => (left, right),
        ">=" => (right, left),
        _ => return None,
    };
    let written = [left, right];
    (node.kind() == Kind::Send).then_some(Comparison {
        less,
        greater,
        written,
    })
}
