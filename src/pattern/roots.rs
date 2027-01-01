//! Which nodes a pattern can match, read off its outermost term, so that the
//! scan calls a cop for those alone.

use super::compile::{Sequence, Step, Test};
use super::kinds::KindSet;
use super::parse::Literal;
use crate::cop::Interests;
use crate::tree::Kind;

const CALLS: KindSet = KindSet::of(Kind::CALL);
const CONST: KindSet = KindSet::of(&[Kind::Const]);
const BLOCKS: KindSet = KindSet::of(Kind::ANY_BLOCK);

/// Nodes that may match: at least all that do.
#[derive(Clone, Debug, Default)]
pub(super) struct Roots {
    /// Types of which any node may match.
    kinds: KindSet,
    sends: Vec<String>,
    csends: Vec<String>,
    /// Blocks whose call has one of these names.
    blocks_of: Vec<String>,
    consts: Vec<String>,
}

impl Roots {
    pub(super) fn of(test: &Test) -> Self {
        match test {
            Test::Kinds(kinds) => Self::kinds(*kinds),
            Test::Capture(_, test) => Self::of(test),
            Test::Any(tests) => {
                let roots = tests.iter().map(Self::of);
                roots.reduce(Self::or).unwrap_or_default()
            }
            // Each alone is enough, so the rarest will do.
            Test::All(tests) => {
                let roots = tests.iter().map(Self::of);
                roots.min_by_key(Self::cost).unwrap_or_else(Self::all)
            }
            Test::Sequence(sequence) => Self::of_sequence(sequence),
            Test::Nil | Test::Literal(_) | Test::OneOf(_) | Test::Regex(_) => Self::default(),
            _ => Self::all(),
        }
    }

    fn all() -> Self {
        Self::kinds(KindSet::all())
    }

    fn kinds(kinds: KindSet) -> Self {
        Self {
            kinds,
            ..Self::default()
        }
    }

    fn of_sequence(sequence: &Sequence) -> Self {
        let Some(head) = &sequence.head else {
            return Self::all();
        };
        let kinds = Self::of_head(head);
        let child = |n: usize| {
            let items = sequence.items.items.get(..=n)?;
            let ones = items.iter().map(|item| match &item.step {
                Step::One(test) => Some(test),
                _ => None,
            });
            ones.collect::<Option<Vec<_>>>()?.pop()
        };
        let mut roots = Self::kinds(kinds);
        if let Some(names) = child(1).and_then(names) {
            roots.kinds = kinds.without(CALLS).without(CONST);
            if kinds.contains(Kind::Const) {
                roots.consts.clone_from(&names);
            }
            if kinds.contains(Kind::Send) {
                roots.sends.clone_from(&names);
            }
            if kinds.contains(Kind::Csend) {
                roots.csends = names;
            }
        }
        if !kinds.and(BLOCKS).is_empty()
            && let Some(call) = child(0).map(Self::of)
            && call.kinds.is_empty()
        {
            roots.kinds = roots.kinds.without(BLOCKS);
            roots.blocks_of = union(call.sends, call.csends);
        }
        roots
    }

    /// What the first term of a sequence, which sees the type, lets through.
    fn of_head(head: &Test) -> KindSet {
        let named = |literal: &Literal| match literal {
            Literal::Symbol(name) => Kind::from_name(name).map(|kind| KindSet::of(&[kind])),
            _ => None,
        };
        match head {
            Test::Kinds(kinds) => *kinds,
            Test::Literal(literal) => named(literal).unwrap_or_default(),
            Test::OneOf(literals) => {
                let kinds = literals.iter().filter_map(named);
                kinds.fold(KindSet::EMPTY, KindSet::or)
            }
            Test::Capture(_, test) => Self::of_head(test),
            Test::Any(tests) => tests
                .iter()
                .map(Self::of_head)
                .fold(KindSet::EMPTY, KindSet::or),
            Test::All(tests) => tests
                .iter()
                .map(Self::of_head)
                .fold(KindSet::all(), KindSet::and),
            Test::Not(test) => match &**test {
                Test::Kinds(kinds) => KindSet::all().without(*kinds),
                _ => KindSet::all(),
            },
            Test::Regex(regex) => KindSet::where_(|kind| regex.is_match(kind.name())),
            _ => KindSet::all(),
        }
    }

    pub(super) fn or(self, other: Roots) -> Self {
        Self {
            kinds: self.kinds.or(other.kinds),
            sends: union(self.sends, other.sends),
            csends: union(self.csends, other.csends),
            blocks_of: union(self.blocks_of, other.blocks_of),
            consts: union(self.consts, other.consts),
        }
    }

    /// Roughly how many nodes have to be tried. Calls are most of a tree.
    fn cost(&self) -> u32 {
        self.kinds.len() * 10 + if self.every_call() { 1_000 } else { 0 }
    }

    fn every_call(&self) -> bool {
        !self.kinds.and(CALLS).is_empty()
    }

    /// What makes it slow, if something does.
    pub(super) fn complaint(&self) -> Option<&'static str> {
        if self.kinds == KindSet::all() {
            Some(
                "this is tried on every node of every file: start with a sequence, such as `(send ...)`",
            )
        } else if self.every_call() {
            Some(
                "this is tried on every method call: name the methods, as in `(send _ {:foo :bar} ...)`",
            )
        } else {
            None
        }
    }

    pub(super) fn interests(&self) -> Interests {
        let mut interests = Interests::new();
        if self.every_call() {
            interests = interests.every_call();
        } else {
            // A name in both lists is asked for once.
            let (both, sends): (Vec<&String>, Vec<&String>) = self
                .sends
                .iter()
                .partition(|name| self.csends.contains(name));
            let csends = self.csends.iter().filter(|name| !self.sends.contains(name));
            interests = interests.sends(&sends).calls(&both);
            interests = interests.calls(&csends.collect::<Vec<_>>());
        }
        let kinds = self.kinds.without(CALLS);
        // Asking for every constant, and for some by name, would call twice.
        if !kinds.contains(Kind::Const) {
            interests = interests.consts(&self.consts);
        }
        if kinds.and(BLOCKS).is_empty() {
            interests = interests.blocks_of(&self.blocks_of);
        } else {
            // Any block of some type: asking by name too would call twice.
            let blocks = if self.blocks_of.is_empty() {
                KindSet::EMPTY
            } else {
                BLOCKS
            };
            let kinds: Vec<Kind> = kinds.or(blocks).iter().collect();
            return interests.kinds(&kinds);
        }
        interests.kinds(&kinds.iter().collect::<Vec<_>>())
    }
}

/// The names a method's name has to be one of, if the test says.
fn names(test: &Test) -> Option<Vec<String>> {
    let symbol = |literal: &Literal| match literal {
        Literal::Symbol(name) => Some(name.to_string()),
        _ => None,
    };
    match test {
        Test::Literal(literal) => symbol(literal).map(|name| vec![name]),
        Test::OneOf(literals) => Some(literals.iter().filter_map(symbol).collect()),
        Test::Capture(_, test) => names(test),
        Test::All(tests) => tests.iter().find_map(names),
        Test::Any(tests) => {
            let all: Option<Vec<_>> = tests.iter().map(names).collect();
            Some(all?.concat())
        }
        _ => None,
    }
}

fn union(mut names: Vec<String>, more: Vec<String>) -> Vec<String> {
    for name in more {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// For cops made of patterns.
impl Interests {
    /// The nodes that any of these patterns may match.
    ///
    /// # Panics
    /// On a pattern that has to be tried on every call or every node: make it narrow, or say
    /// `every_call` and `kinds`.
    #[track_caller]
    pub fn patterns(patterns: &[&super::Pattern]) -> Self {
        for pattern in patterns {
            if let Some(complaint) = pattern.is_broad() {
                panic!(
                    "`{}`: {complaint}. A cop that needs them all says so, with every_call() and \
                     kinds() instead of patterns()",
                    pattern.text()
                );
            }
        }
        Self::of_any_patterns(patterns)
    }

    /// The same for patterns that someone else wrote, which may be broad.
    #[doc(hidden)]
    pub fn of_any_patterns(patterns: &[&super::Pattern]) -> Self {
        let roots = patterns
            .iter()
            .map(|pattern| pattern.compiled().roots.clone());
        roots.reduce(Roots::or).unwrap_or_default().interests()
    }
}
