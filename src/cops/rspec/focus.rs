//! Adapted from rubocop-rspec's `rspec/focus.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::range_help::{
    Side, Space, with_surrounding_comma, with_surrounding_space,
};
use crate::cops::support::rspec::{Language, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MSG: &str = "Focused spec found.";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/Focus", |config| {
        let language = Language::new(config)?;
        let groups = language.example_groups.of_kind("Focused");
        let focused = groups.chain(language.examples.of_kind("Focused"));
        Ok(Focus {
            focused: focused.map(str::to_owned).collect(),
            language,
        })
    })
}

struct Focus {
    focused: Vec<String>,
    language: Language,
}

impl Cop for Focus {
    fn interests(&self) -> Interests {
        let language = &self.language;
        let names = language.example_groups.iter();
        let names = names.chain(language.examples.iter());
        let names: Vec<&str> = names.chain(language.shared_groups.iter()).collect();
        Interests::new().sends(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(name) = node.method_name() else {
            return;
        };
        let is_focused = self.focused.iter().any(|focused| focused == name);
        let offense = match is_focused {
            true => Some(node),
            false => metadata(node).filter(|_| self.is_focusable(name)),
        };
        let Some(offense) = offense.filter(|_| is_on_rspec(node)) else {
            return;
        };
        if node.is_chained() || node.ancestors().any(|it| it.kind().is_any_def()) {
            return;
        }
        cx.offense_with_fix(offense, MSG, |fixer, cx| {
            if !is_focused {
                let left = Space {
                    side: Side::Left,
                    ..Space::default()
                };
                let focus = with_surrounding_space(cx, offense, left);
                fixer.remove(with_surrounding_comma(cx, focus, Side::Left));
            } else if let Some(selector) = node.selector() {
                let unfocused = name.strip_prefix('f').unwrap_or(name);
                if self.is_regular(unfocused) {
                    fixer.replace(selector, unfocused);
                }
            }
        });
    }
}

impl Focus {
    fn is_focusable(&self, name: &str) -> bool {
        let language = &self.language;
        let examples = ["Regular", "Skipped", "Pending"];
        language.shared_groups.has(name)
            || language.examples.has_of(&examples, name)
            || language.example_groups.has_of(&examples, name)
    }

    fn is_regular(&self, name: &str) -> bool {
        let language = &self.language;
        language.examples.has_of(&["Regular"], name)
            || language.example_groups.has_of(&["Regular"], name)
    }
}

/// `:focus` among the arguments, or `focus: true` at the end.
fn metadata(call: Node<'_>) -> Option<Node<'_>> {
    let is_focus = |node: Node<'_>| node.kind() == Kind::Sym && node.name() == Some("focus");
    if let Some(symbol) = call.arguments().find(|argument| is_focus(*argument)) {
        return Some(symbol);
    }
    let options = call.last_argument().filter(|it| it.kind() == Kind::Hash)?;
    options.pairs().find(|pair| {
        pair.key().is_some_and(is_focus)
            && pair
                .pair_value()
                .is_some_and(|value| value.kind() == Kind::True)
    })
}
