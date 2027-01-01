//! What RuboCop's classes are like, as recorded by script/rubycop/facts.rb.

use crate::tree::Kind;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::LazyLock;

/// A set of node types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Kinds(u128);

const _: () = assert!(Kind::ALL.len() <= 128);

impl Kinds {
    pub(super) fn of(kinds: &[Kind]) -> Self {
        Self(kinds.iter().fold(0, |bits, &kind| bits | 1 << kind as u32))
    }

    pub(super) fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(super) fn contains(self, kind: Kind) -> bool {
        self.0 & (1 << kind as u32) != 0
    }
}

#[derive(Default)]
struct Facts {
    methods: FxHashMap<&'static str, Kinds>,
    locations: FxHashMap<&'static str, Kinds>,
    base: FxHashSet<&'static str>,
}

static FACTS: LazyLock<Facts> = LazyLock::new(|| {
    let mut facts = Facts::default();
    for line in include_str!("facts.txt").lines() {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        if what == "base" {
            facts.base.insert(rest);
            continue;
        }
        // A method name may end in a colon only here.
        let (name, kinds) = rest.split_once(": ").unwrap_or((rest, ""));
        let kinds = match kinds {
            "*" => Kinds::of(Kind::ALL),
            kinds => Kinds::of(
                &kinds
                    .split(' ')
                    .filter_map(Kind::from_name)
                    .collect::<Vec<_>>(),
            ),
        };
        let table = match what {
            "node" => &mut facts.methods,
            _ => &mut facts.locations,
        };
        table.insert(name, kinds);
    }
    facts
});

/// The nodes that have this public method, beyond those every object has.
pub(super) fn nodes_with(method: &str) -> Kinds {
    FACTS.methods.get(method).copied().unwrap_or_default()
}

/// The nodes whose `loc` has this method.
pub(super) fn locations_with(method: &str) -> Kinds {
    FACTS.locations.get(method).copied().unwrap_or_default()
}

/// The names that stand for several types.
const GROUPS: [(&str, &[Kind]); 10] = [
    ("any_block", Kind::ANY_BLOCK),
    ("any_def", Kind::ANY_DEF),
    ("any_match_pattern", Kind::ANY_MATCH_PATTERN),
    ("any_str", Kind::ANY_STR),
    ("any_sym", Kind::ANY_SYM),
    ("argument", Kind::ARGUMENT),
    ("boolean", &[Kind::True, Kind::False]),
    ("call", &[Kind::Send, Kind::Csend]),
    (
        "numeric",
        &[Kind::Int, Kind::Float, Kind::Rational, Kind::Complex],
    ),
    ("range", &[Kind::Irange, Kind::Erange]),
];

/// The nodes that `type?` with this name is true for. Ruby takes any name, so
/// one that nothing has is no mistake.
pub(super) fn nodes_of_type(name: &str) -> Kinds {
    if let Some(kind) = Kind::from_name(name) {
        return Kinds::of(&[kind]);
    }
    let group = GROUPS.iter().find(|(known, _)| *known == name);
    Kinds::of(group.map_or(&[], |(_, kinds)| kinds))
}

/// The nodes that a method such as `send_type?` is true for, or `None` for
/// another method.
pub(super) fn asked_type(method: &str) -> Option<Kinds> {
    let name = method.strip_suffix("_type?")?;
    if nodes_with(method) == Kinds::default() {
        return None;
    }
    // The only type whose name isn't a word.
    Some(nodes_of_type(if name == "defined" {
        "defined?"
    } else {
        name
    }))
}

/// Whether a cop inherits this method from RuboCop.
pub(super) fn is_inherited(method: &str) -> bool {
    FACTS.base.contains(method)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recorded_facts_are_read() {
        let sends = Kinds::of(&[Kind::Send]);
        assert!(nodes_with("command?").contains(Kind::Send));
        assert!(!nodes_with("command?").contains(Kind::Block));
        assert!(nodes_with("parent").contains(Kind::Nil));
        assert!(locations_with("heredoc_body") == Kinds::default());
        assert!(is_inherited("add_offense"));
        assert_eq!(asked_type("send_type?"), Some(sends));
        assert_eq!(asked_type("odd_type?"), None);
        assert!(asked_type("defined_type?").unwrap().contains(Kind::Defined));
    }
}
