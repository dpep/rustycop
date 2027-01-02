//! Adapted from RuboCop's `naming/class_and_module_camel_case.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/ClassAndModuleCamelCase", |config| {
        let allowed = config.names("AllowedNames").join("|");
        let allowed = RubyRegex::new(&allowed).map_err(ConfigError)?;
        Ok(ClassAndModuleCamelCase { allowed })
    })
}

struct ClassAndModuleCamelCase {
    allowed: RubyRegex,
}

impl Cop for ClassAndModuleCamelCase {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = node.identifier().filter(|name| name.source().contains('_')) else {
            return;
        };
        if without(&self.allowed, name.source()).contains('_') {
            cx.offense(name, "Use CamelCase for classes and modules.");
        }
    }
}

/// What the pattern doesn't match.
fn without(pattern: &RubyRegex, text: &str) -> String {
    let mut rest = String::new();
    let mut at = 0;
    while let Some((start, end)) = pattern.find_from(text, at) {
        rest.push_str(&text[at..start]);
        at = end;
        if start == end {
            let Some(next) = text[at..].chars().next() else {
                break;
            };
            rest.push(next);
            at += next.len_utf8();
        }
    }
    rest + &text[at..]
}
