//! Adapted from RuboCop's `naming/block_parameter_name.rb` and
//! `mixin/uncommunicative_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Slot, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/BlockParameterName", |config| {
        let names = |option| {
            let names = config.get(option).and_then(Value::as_list);
            let names = names.unwrap_or_default().iter();
            names.filter_map(Value::as_str).map(str::to_owned).collect()
        };
        Ok(BlockParameterName {
            min_length: config
                .get("MinNameLength")
                .and_then(Value::as_int)
                .unwrap_or(0),
            allows_numbers: config
                .get("AllowNamesEndingInNumbers")
                .is_some_and(Value::is_truthy),
            allowed: names("AllowedNames"),
            forbidden: names("ForbiddenNames"),
        })
    })
}

struct BlockParameterName {
    min_length: i64,
    allows_numbers: bool,
    allowed: Vec<String>,
    forbidden: Vec<String>,
}

impl Cop for BlockParameterName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Block])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for parameter in node.arguments() {
            match parameter.slots().next() {
                Some(Slot::Name(name)) => self.check(parameter, name, cx),
                // RuboCop goes by how it prints the first part of `(a, b)`.
                Some(Slot::Node(part)) => {
                    let has_uppercase = part.source().contains(char::is_uppercase);
                    if has_uppercase || self.min_length > 8 {
                        cx.hand_over("the name of a parameter with parts");
                    }
                }
                _ => {}
            }
        }
    }
}

impl BlockParameterName {
    fn check<'a>(&self, parameter: Node<'a>, full_name: &str, cx: &mut Cx<'a>) {
        let name = full_name.trim_start_matches('_');
        if full_name == "_" || self.allowed.iter().any(|allowed| allowed == name) {
            return;
        }
        let sigil = match parameter.kind() {
            Kind::Restarg => 1,
            Kind::Kwrestarg => 2,
            _ => 0,
        };
        let start = parameter.span().start;
        let length = full_name.chars().count() + sigil;
        let rest = cx.source().text()[start as usize..].char_indices();
        let end = rest.map(|(at, c)| at + c.len_utf8()).nth(length - 1);
        let at = Span::new(start, start + end.unwrap_or(0) as u32);
        if self.forbidden.iter().any(|forbidden| forbidden == name) {
            let message = format!("Do not use {name} as a name for a block parameter.");
            cx.offense(at, message);
        }
        if name.contains(char::is_uppercase) {
            cx.offense(at, "Only use lowercase characters for block parameter.");
        }
        if (name.chars().count() as i64) < self.min_length {
            let message = format!(
                "Block parameter must be at least {} characters long.",
                self.min_length
            );
            cx.offense(at, message);
        }
        if !self.allows_numbers && name.ends_with(|c: char| c.is_ascii_digit()) {
            cx.offense(at, "Do not end block parameter with a number.");
        }
    }
}
