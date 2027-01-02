//! Adapted from rubocop-rspec's `rspec/shared_examples.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::cops::support::util::{inspect, inspect_symbol};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/SharedExamples", |config| {
        let styles = [("string", Kind::Str), ("symbol", Kind::Sym)];
        Ok(SharedExamples {
            language: Language::new(config)?,
            style: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct SharedExamples {
    language: Language,
    style: Kind,
}

impl Cop for SharedExamples {
    fn interests(&self) -> Interests {
        let names = self.language.shared_groups.iter();
        let names: Vec<&str> = names.chain(self.language.includes.iter()).collect();
        Interests::new().sends(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(title) = node.first_argument() else {
            return;
        };
        if title.kind() == self.style || !title.is_any(&[Kind::Str, Kind::Sym]) {
            return;
        }
        let shared = &self.language.shared_groups;
        let is_shared = node.method_name().is_some_and(|name| shared.has(name));
        if node.receiver().is_some() && !(is_shared && is_on_rspec(node)) {
            return;
        }
        let name = match title.kind() {
            Kind::Str => title.str_value(),
            _ => title.name(),
        };
        let Some(name) = name else {
            return cx.hand_over("a name that isn't valid UTF-8");
        };
        let (preferred, current, aim) = match self.style {
            Kind::Str => (string(name), inspect_symbol(name), "titleize"),
            _ => (symbol(name), inspect(name), "symbolize"),
        };
        let message = format!("Prefer {preferred} over `{current}` to {aim} shared examples.");
        cx.offense_with_fix(title, message, |fixer, _| fixer.replace(title, preferred));
    }
}

fn string(name: &str) -> String {
    let name = name.replace('_', " ");
    match name.contains(['\'', '\\']) {
        true => inspect(&name),
        false => format!("'{name}'"),
    }
}

fn symbol(name: &str) -> String {
    let name = name.to_lowercase().replace(' ', "_");
    let word = name.strip_suffix(['!', '?']).unwrap_or(&name);
    let is_plain = word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    match is_plain {
        true => format!(":{name}"),
        false => format!(":{}", inspect(&name)),
    }
}
