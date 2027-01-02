//! Adapted from rubocop-performance's `performance/squeeze.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::regexp_metacharacter::{is_literal, only_text, without_escapes};
use crate::cops::support::util::to_string_literal;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Squeeze", |_| Ok(Squeeze))
}

struct Squeeze;

impl Cop for Squeeze {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["gsub", "gsub!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let (Some(regexp), Some(by), None) = (arguments.next(), arguments.next(), arguments.next())
        else {
            return;
        };
        let (Some(string), Some(repeated)) = (node.receiver(), repeated_character(regexp)) else {
            return;
        };
        if by.kind() != Kind::Str || by.str_value() != Some(repeated.as_str()) {
            return;
        }
        let (Some(selector), Some(dot)) = (node.selector(), node.loc(Part::Dot)) else {
            return;
        };
        let (prefer, current) = match node.is_method("gsub!") {
            true => ("squeeze!", "gsub!"),
            false => ("squeeze", "gsub"),
        };
        let message = format!("Use `{prefer}` instead of `{current}`.");
        cx.offense_with_fix(selector, message, |fixer, cx| {
            let (string, dot) = (string.source(), cx.text(dot));
            let literal = to_string_literal(&repeated);
            fixer.replace(node, format!("{string}{dot}{prefer}({literal})"));
        });
    }
}

/// `a` of `/a+/`
fn repeated_character(regexp: Node<'_>) -> Option<String> {
    let code = only_text(regexp)?.strip_suffix('+')?;
    let character = code.strip_prefix('\\').unwrap_or(code);
    let is_one = is_literal(code) && character.chars().count() == 1;
    without_escapes(code).filter(|_| is_one)
}
