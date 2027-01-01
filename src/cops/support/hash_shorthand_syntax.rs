//! Leaving out the values of a hash, as in `{ a:, b: }`: RuboCop's
//! `HashShorthandSyntax`.

use super::parentheses::has_parentheses;
use crate::plugin::{CopConfig, Cx, Kind, Node, Part, Slot, Span};

const OMIT: &str = "Omit the hash value.";
const INCLUDE: &str = "Include the hash value.";
const OMIT_ALL: &str = "Do not mix explicit and implicit hash values. Omit the hash value.";
const INCLUDE_ALL: &str = "Do not mix explicit and implicit hash values. Include the hash value.";

/// `EnforcedShorthandSyntax`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashShorthandSyntax {
    Always,
    Never,
    Either,
    Consistent,
    EitherConsistent,
}

/// Whether a pair has its value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Has {
    Omitted,
    /// It could do without.
    Omittable,
    Needed,
}

impl HashShorthandSyntax {
    pub fn new(config: &CopConfig) -> Self {
        let style = config.get("EnforcedShorthandSyntax");
        match style.map(|style| style.as_str().unwrap_or_default()) {
            _ if config.target_ruby() <= (3, 0) => Self::Either,
            Some("either") => Self::Either,
            Some("consistent") => Self::Consistent,
            Some("either_consistent") => Self::EitherConsistent,
            Some("always") | None => Self::Always,
            Some(_) => Self::Never,
        }
    }

    pub fn is_enforced(self) -> bool {
        self != Self::Either
    }

    /// Checks the pairs of a hash that isn't written with hash rockets.
    pub fn check<'a>(self, hash: Node<'a>, cx: &mut Cx<'a>) {
        let in_modifier = !hash.has_braces() && is_in_modifier_without_parentheses(hash);
        let pairs = hash.pairs().map(|pair| {
            let omittable = || !in_modifier && is_omittable(pair);
            let has = if pair.is_value_omission() {
                Has::Omitted
            } else if omittable() {
                Has::Omittable
            } else {
                Has::Needed
            };
            (pair, has)
        });
        let pairs: Vec<_> = pairs.collect();
        let any = |kind| pairs.iter().any(|&(_, has)| has == kind);
        let with = |kind| pairs.iter().filter(move |&&(_, has)| has == kind);
        let (wrong, message) = match self {
            Self::Either => return,
            Self::Always => (Has::Omittable, OMIT),
            Self::Never => (Has::Omitted, INCLUDE),
            _ if any(Has::Needed) => (Has::Omitted, INCLUDE_ALL),
            _ if any(Has::Omitted) => (Has::Omittable, OMIT_ALL),
            Self::EitherConsistent => return,
            Self::Consistent => (Has::Omittable, OMIT),
        };
        for &(pair, _) in with(wrong) {
            if wrong == Has::Omitted && pair.key().is_some_and(is_keyword) {
                continue;
            }
            if self == Self::Always {
                cx.no_acceptable_style();
            }
            report(hash, pair, wrong == Has::Omitted, message, cx);
        }
    }
}

/// The key is a keyword, so there is nothing that the value could be written as.
pub fn is_keyword(key: Node<'_>) -> bool {
    const KEYWORDS: &str = " __ENCODING__ __FILE__ __LINE__ BEGIN END alias and begin break case \
        class def do else elsif end ensure false for if in module next nil not or redo rescue \
        retry return self super then true undef unless until when while yield ";
    key.kind() == Kind::Sym
        && key
            .name()
            .is_some_and(|name| !name.contains(' ') && KEYWORDS.contains(&format!(" {name} ")))
}

fn report<'a>(
    hash: Node<'a>,
    pair: Node<'a>,
    omitted: bool,
    message: &'static str,
    cx: &mut Cx<'a>,
) {
    let (Some(key), Some(value)) = (pair.key(), pair.pair_value()) else {
        return;
    };
    cx.offense_with_fix(value, message, |fixer, _| {
        let name = key.source();
        if omitted {
            return fixer.replace(pair, format!("{name}: {name}"));
        }
        fixer.replace(pair, format!("{name}:"));
        let Some(call) = needs_parentheses(hash, pair).filter(|_| !hash.has_braces()) else {
            return;
        };
        let word = call.selector().or_else(|| call.loc(Part::Keyword));
        let (Some(word), Some(first), Some(last)) =
            (word, call.first_argument(), call.last_argument())
        else {
            return;
        };
        if last.kind() != Kind::Hash {
            return;
        }
        fixer.replace(Span::new(word.end, first.span().start), "(");
        if last
            .pairs()
            .last()
            .is_some_and(|other| other.same_code(pair))
        {
            fixer.insert_after(last, ")");
        }
    });
}

fn is_omittable(pair: Node<'_>) -> bool {
    let (Some(key), Some(value)) = (pair.key(), pair.pair_value()) else {
        return false;
    };
    let name = key.source();
    key.kind() == Kind::Sym
        && value.is_any(&[Kind::Send, Kind::Lvar])
        && name == value.source()
        && !name.ends_with(['!', '?'])
}

/// The call that the hash is an argument or the receiver of.
fn call_of(hash: Node<'_>) -> Option<Node<'_>> {
    let call = hash.parent().filter(|call| is_call(*call))?;
    (!call.is_method("[]") && !call.is_method("[]=")).then_some(call)
}

fn is_call(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Send, Kind::Csend, Kind::Super, Kind::Yield])
}

/// `a b: b if c` would be `a(b: if c)`.
fn is_in_modifier_without_parentheses(hash: Node<'_>) -> bool {
    call_of(hash).is_some_and(|call| {
        let is_receiver = call.kind() == Kind::Send && call.receiver().is_some_and(|r| r.is(hash));
        !is_receiver && !call.is_parenthesized() && call.ancestors().any(Node::is_modifier_form)
    })
}

/// The call that needs parentheses once its last value is gone, as it would go on to the
/// next line.
fn needs_parentheses<'a>(hash: Node<'a>, pair: Node<'a>) -> Option<Node<'a>> {
    let last = hash.pairs().last()?;
    let call = call_of(hash)?;
    let may_take_more = call
        .parent()
        .is_some_and(|p| p.is_any(&[Kind::If, Kind::Until, Kind::While]) || is_call(p));
    if last.key()?.source() != last.pair_value()?.source()
        || call.is_assignment_method()
        || call.is_parenthesized()
        || call.parent().is_some_and(has_parentheses)
        || (is_last_expression(call) && !may_take_more)
    {
        return None;
    }
    let call = pair.ancestors().find(|a| is_call(*a))?;
    call.has_arguments().then_some(call)
}

fn is_last_expression(node: Node<'_>) -> bool {
    if has_right_sibling(node) {
        return false;
    }
    let Some(assignment) = node.ancestors().find(|a| a.is_assignment()) else {
        return true;
    };
    match assignment.parent() {
        Some(outer) if outer.is_assignment() => is_last_expression(outer),
        _ => !has_right_sibling(assignment),
    }
}

/// The names in a node are siblings as well, so the receiver of a call has one.
fn has_right_sibling(node: Node<'_>) -> bool {
    let index = node.sibling_index().zip(node.parent());
    let next = index.and_then(|(index, parent)| parent.slots().nth(index + 1));
    next.is_some_and(|next| !matches!(next, Slot::Nil))
}
