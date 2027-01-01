//! Adapted from RuboCop's `lint/numbered_parameter_assignment.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NumberedParameterAssignment", |_| {
        Ok(NumberedParameterAssignment)
    })
}

struct NumberedParameterAssignment;

impl Cop for NumberedParameterAssignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Lvasgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let name = node.name().unwrap_or_default();
        let Some(number) = name.strip_prefix('_').filter(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        }) else {
            return;
        };
        let number = match number.trim_start_matches('0') {
            "" => "0",
            number => number,
        };
        let problem = match number.len() == 1 && number != "0" {
            true => "reserved for",
            false => "similar to",
        };
        let message =
            format!("`_{number}` is {problem} numbered parameter; consider another name.");
        cx.offense(node, message);
    }
}
