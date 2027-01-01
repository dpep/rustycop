use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::hash_shorthand_syntax::{HashShorthandSyntax, is_keyword};
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

const USE_19: &str = "Use the new Ruby 1.9 hash syntax.";
const NO_MIXED_KEYS: &str = "Don't mix styles in the same hash.";
const USE_ROCKETS: &str = "Use hash rockets syntax.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashSyntax", |config| {
        let styles = [
            ("ruby19", Style::Ruby19),
            ("hash_rockets", Style::HashRockets),
            ("no_mixed_keys", Style::NoMixedKeys),
            ("ruby19_no_mixed_keys", Style::Ruby19NoMixedKeys),
        ];
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        Ok(HashSyntax {
            style: EnforcedStyle::new(config, &styles)?,
            shorthand: HashShorthandSyntax::new(config),
            rockets_for_symbols: is_on("UseHashRocketsWithSymbolValues"),
            rockets_for_signs: is_on("PreferHashRocketsForNonAlnumEndingSymbols"),
            quoted_keys: config.target_ruby() > (2, 1),
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Ruby19,
    HashRockets,
    NoMixedKeys,
    Ruby19NoMixedKeys,
}

struct HashSyntax {
    style: EnforcedStyle<Style>,
    shorthand: HashShorthandSyntax,
    /// For a hash with a symbol among its values.
    rockets_for_symbols: bool,
    /// For a key such as `a?`.
    rockets_for_signs: bool,
    /// `"a b": 1` is valid.
    quoted_keys: bool,
}

impl Cop for HashSyntax {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, hash: Node<'a>, cx: &mut Cx<'a>) {
        let Some(first) = hash.pairs().next() else {
            return;
        };
        if self.shorthand.is_enforced() && !self.enforces_rockets(hash, first) {
            self.shorthand.check(hash, cx);
        }
        let style = self.style.chosen();
        let (rockets, message) = if style == Style::HashRockets || self.forces_rockets(hash) {
            (false, USE_ROCKETS)
        } else {
            match (style, self.all_fit_19(hash)) {
                (Style::NoMixedKeys, true) => (!first.has_hash_rocket(), NO_MIXED_KEYS),
                (Style::Ruby19 | Style::Ruby19NoMixedKeys, true) => (true, USE_19),
                (Style::Ruby19, false) => return,
                _ => (false, NO_MIXED_KEYS),
            }
        };
        for pair in hash.pairs() {
            self.check_pair(hash, pair, rockets, message, cx);
        }
    }
}

impl HashSyntax {
    /// `rockets` are wrong, or else colons are.
    fn check_pair<'a>(
        &self,
        hash: Node<'a>,
        pair: Node<'a>,
        rockets: bool,
        message: &'static str,
        cx: &mut Cx<'a>,
    ) {
        let (Some(key), Some(operator)) = (pair.key(), pair.loc(Part::Operator)) else {
            return;
        };
        if pair.has_hash_rocket() != rockets {
            return self.style.correct_style_detected(cx);
        }
        if pair.is_value_omission() && is_keyword(key) {
            return;
        }
        let at = pair.span().at_start().join(operator);
        cx.offense_with_fix(at, message, |fixer, cx| {
            if rockets {
                use_colon(fixer, hash, pair, cx);
            } else {
                use_rocket(fixer, pair, cx);
            }
            let other = match self.style.chosen() {
                Style::HashRockets => &[Style::Ruby19][..],
                Style::Ruby19 | Style::Ruby19NoMixedKeys => &[Style::HashRockets],
                Style::NoMixedKeys => &[],
            };
            self.style.ambiguous_style_detected(other, cx);
        });
    }

    fn forces_rockets(&self, hash: Node<'_>) -> bool {
        let is_symbol = |pair: Node<'_>| pair.pair_value().is_some_and(|v| v.kind() == Kind::Sym);
        self.rockets_for_symbols && hash.pairs().any(is_symbol)
    }

    fn enforces_rockets(&self, hash: Node<'_>, first: Node<'_>) -> bool {
        self.forces_rockets(hash)
            || match self.style.chosen() {
                Style::Ruby19 => false,
                Style::HashRockets => true,
                Style::NoMixedKeys => first.has_hash_rocket() || !self.all_fit_19(hash),
                Style::Ruby19NoMixedKeys => !self.all_fit_19(hash),
            }
    }

    /// Whether every key could be written with a colon after it.
    fn all_fit_19(&self, hash: Node<'_>) -> bool {
        hash.pairs().all(|pair| {
            pair.key()
                .is_some_and(|key| key.is_any(&[Kind::Sym, Kind::Dsym]) && self.fits_19(key))
        })
    }

    fn fits_19(&self, key: Node<'_>) -> bool {
        let name = key.source();
        let name = name.strip_prefix(':').unwrap_or(name);
        let is_end = |c: char| c.is_alphanumeric() || matches!(c, '"' | '\'');
        if self.rockets_for_signs && !name.ends_with(is_end) {
            return false;
        }
        let word = name.strip_suffix(['?', '!']).unwrap_or(name).as_bytes();
        let is_word = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_';
        if word.first().is_some_and(|byte| !byte.is_ascii_digit()) && word.iter().all(is_word) {
            return true;
        }
        let is_quoted = |quote: char| name.starts_with(quote) && name.ends_with(quote);
        self.quoted_keys && (is_quoted('"') || is_quoted('\''))
    }
}

/// `a: 1` for `:a => 1`
fn use_colon<'a>(fixer: &mut Fixer, hash: Node<'a>, pair: Node<'a>, cx: &Cx<'a>) {
    let (Some(key), Some(operator)) = (pair.key(), pair.loc(Part::Operator)) else {
        return;
    };
    let space = Space {
        side: Side::Right,
        ..Space::default()
    };
    let at = with_surrounding_space(cx, key.span().join(operator), space);
    let before = match hash.parent().and_then(Node::selector) {
        Some(selector) if hash.is_argument() && selector.end == hash.span().start => " ",
        _ => "",
    };
    // The Ruby's `/^:(.*\S)\s*=>\s*$/` takes along what else the line has, and nothing of
    // a symbol with line breaks.
    let code = cx.text(Span::new(key.span().start, operator.start));
    let code = code.trim_end_matches(is_space);
    let (above, line) = code.split_at(code.rfind('\n').map_or(0, |newline| newline + 1));
    let text = match line.strip_prefix(':').filter(|name| !name.is_empty()) {
        Some(name) => format!("{above}{before}{name}: "),
        None => cx.text(at).to_owned(),
    };
    fixer.replace(at, text);
    let is_returned = hash
        .parent()
        .is_some_and(|parent| parent.kind() == Kind::Return);
    let is_first = hash.pairs().next().is_some_and(|first| first.is(pair));
    if is_returned && is_first && !hash.has_braces() {
        fixer.wrap(hash, "{", "}");
    }
}

/// `:a => 1` for `a: 1`
fn use_rocket<'a>(fixer: &mut Fixer, pair: Node<'a>, cx: &Cx<'a>) {
    let (Some(key), Some(operator)) = (pair.key(), pair.loc(Part::Operator)) else {
        return;
    };
    let name = key.source();
    let omitted = pair.is_value_omission();
    let value = if omitted { name } else { "" };
    fixer.replace(key, format!(":{name} => {value}"));
    let space = Space {
        newlines: !omitted,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, operator, space));
}
