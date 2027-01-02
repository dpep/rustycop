//! Adapted from RuboCop's `style/random_with_offset.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RandomWithOffset", |_config| Ok(RandomWithOffset))
}

struct RandomWithOffset;

impl Cop for RandomWithOffset {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["+", "-", "succ", "pred", "next"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(receiver) = node.receiver() else {
            return;
        };
        let method = node.method_name().unwrap_or_default();
        let mut arguments = node.arguments();
        let is_operator = matches!(method, "+" | "-");
        let (rand, offset) = match (arguments.next(), arguments.next()) {
            (Some(argument), None) if is_operator => match receiver.kind() {
                Kind::Int => (argument, Some(receiver)),
                _ => (receiver, Some(argument)),
            },
            (None, None) if !is_operator => (receiver, None),
            _ => return,
        };
        let Some((first, last)) = bounds(rand) else {
            return;
        };
        if offset.is_some_and(|offset| offset.kind() != Kind::Int) {
            return;
        }
        let message =
            "Prefer ranges when generating random numbers instead of integers with offsets.";
        let better = || {
            let (first, last) = (first?, last?);
            let offset = match offset {
                Some(offset) => int(offset)?,
                None => 1,
            };
            let (first, last) = match method {
                "-" if receiver.kind() == Kind::Int => {
                    (offset.checked_sub(last)?, offset.checked_sub(first)?)
                }
                "-" | "pred" => (first.checked_sub(offset)?, last.checked_sub(offset)?),
                _ => (first.checked_add(offset)?, last.checked_add(offset)?),
            };
            let prefix = rand.receiver().map(|it| format!("{}.", it.source()));
            Some(format!(
                "{}rand({first}..{last})",
                prefix.unwrap_or_default()
            ))
        };
        let Some(better) = better() else {
            cx.hand_over("an integer that takes more than 64 bits");
            return;
        };
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, better));
    }
}

/// The least and the greatest number that a `rand` gives, `None` for one that is too large.
fn bounds(rand: Node<'_>) -> Option<(Option<i64>, Option<i64>)> {
    let receives = rand.receiver().is_none_or(|receiver| {
        receiver.is_global_const("Random") || receiver.is_global_const("Kernel")
    });
    if rand.kind() != Kind::Send || !rand.is_method("rand") || !receives {
        return None;
    }
    let mut arguments = rand.arguments();
    let argument = arguments.next().filter(|_| arguments.next().is_none())?;
    let before = |number: Option<i64>| number.and_then(|number| number.checked_sub(1));
    if argument.kind() == Kind::Int {
        return Some((Some(0), before(int(argument))));
    }
    let (first, last) = (argument.range_begin()?, argument.range_end()?);
    if first.kind() != Kind::Int || last.kind() != Kind::Int {
        return None;
    }
    match argument.kind() {
        Kind::Irange => Some((int(first), int(last))),
        Kind::Erange => Some((int(first), before(int(last)))),
        _ => None,
    }
}

fn int(node: Node<'_>) -> Option<i64> {
    match node.value() {
        Some(Literal::Int(number)) => Some(number),
        _ => None,
    }
}
