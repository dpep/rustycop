//! Sets of node types, under the names patterns use for them.

use crate::tree::Kind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct KindSet(u128);

const _: () = assert!(Kind::ALL.len() <= 128);

impl KindSet {
    pub(super) const EMPTY: KindSet = KindSet(0);

    pub(super) const fn of(kinds: &[Kind]) -> Self {
        let mut bits = 0;
        let mut i = 0;
        while i < kinds.len() {
            bits |= 1 << kinds[i] as u32;
            i += 1;
        }
        Self(bits)
    }

    pub(super) const fn all() -> Self {
        Self::of(Kind::ALL)
    }

    pub(super) fn contains(self, kind: Kind) -> bool {
        self.0 & (1 << kind as u32) != 0
    }

    pub(super) fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(super) fn len(self) -> u32 {
        self.0.count_ones()
    }

    pub(super) fn or(self, other: KindSet) -> Self {
        Self(self.0 | other.0)
    }

    pub(super) fn and(self, other: KindSet) -> Self {
        Self(self.0 & other.0)
    }

    pub(super) fn without(self, other: KindSet) -> Self {
        Self(self.0 & !other.0)
    }

    pub(super) fn iter(self) -> impl Iterator<Item = Kind> {
        let kinds = Kind::ALL.iter().copied();
        kinds.filter(move |&kind| self.contains(kind))
    }

    pub(super) fn where_(test: impl Fn(Kind) -> bool) -> Self {
        let kinds = Kind::ALL.iter().filter(|&&kind| test(kind));
        kinds.fold(Self::EMPTY, |set, &kind| set.or(Self::of(&[kind])))
    }
}

/// The type names that stand for several types.
const GROUPS: [(&str, &[Kind]); 11] = [
    ("any_block", Kind::ANY_BLOCK),
    ("any_def", Kind::ANY_DEF),
    ("any_match_pattern", Kind::ANY_MATCH_PATTERN),
    ("any_str", Kind::ANY_STR),
    ("any_sym", Kind::ANY_SYM),
    ("argument", Kind::ARGUMENT),
    ("boolean", &[Kind::True, Kind::False]),
    ("call", Kind::CALL),
    // RuboCop's node class for both says so.
    ("kwsplat", &[Kind::Kwsplat, Kind::ForwardedKwrestarg]),
    ("numeric", Kind::NUMERIC),
    ("range", Kind::RANGE),
];

/// Types the parser gem knows that are in no tree RuboCop builds.
const NEVER: [&str; 21] = [
    "not",
    "arg_expr",
    "restarg_expr",
    "blockarg_expr",
    "ident",
    "lambda",
    "index",
    "indexasgn",
    "procarg0",
    "numargs",
    "itarg",
    "forward_args",
    "kwargs",
    "in_match",
    "match_with_trailing_comma",
    "objc_kwarg",
    "objc_restarg",
    "objc_varargs",
    "__FILE__",
    "__LINE__",
    "__ENCODING__",
];

/// The types a name in a pattern stands for, `-` or `_` between its words.
/// Empty for a type that no tree has, `None` for a name that is none.
pub(super) fn types_named(name: &str) -> Option<KindSet> {
    let name = name.replace('-', "_");
    if let Some((_, kinds)) = GROUPS.iter().find(|(group, _)| *group == name) {
        return Some(KindSet::of(kinds));
    }
    if NEVER.contains(&name.as_str()) {
        return Some(KindSet::EMPTY);
    }
    let name = if name == "defined" { "defined?" } else { &name };
    Kind::from_name(name).map(|kind| KindSet::of(&[kind]))
}

/// The names `types_named` knows, for suggestions.
pub(super) fn type_names() -> impl Iterator<Item = &'static str> {
    let kinds = Kind::ALL
        .iter()
        .map(|kind| kind.name().trim_end_matches('?'));
    let kinds = kinds.filter(|name| *name != "kwsplat");
    GROUPS.iter().map(|(name, _)| *name).chain(kinds)
}
