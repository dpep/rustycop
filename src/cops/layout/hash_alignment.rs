use crate::cops::support::alignment::arguments_have_fixed_indentation;
use crate::cops::support::duplication::ByCode;
use crate::cops::support::hash_alignment_styles::{Deltas, HashLayout, HashStyle, key_delta};
use crate::cops::support::range_help::offset_by;
use crate::cops::support::util::begins_its_line;
use crate::plugin::{ConfigError, Cop, CopConfig, CopDef, Cx, Fixer, Interests, Kind, Node, Part};
use crate::plugin::{Span, Value};

const SPLAT: &str =
    "Align keyword splats with the rest of the hash if it spans more than one line.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/HashAlignment", |config| {
        let last_argument = config.get("EnforcedLastArgumentHashStyle");
        let (ignores_braced, ignores_unbraced) = match last_argument.and_then(Value::as_str) {
            Some("always_ignore") => (true, true),
            Some("ignore_explicit") => (true, false),
            Some("ignore_implicit") => (false, true),
            _ => (false, false),
        };
        Ok(HashAlignment {
            rocket_styles: styles(config, "EnforcedHashRocketStyle")?,
            colon_styles: styles(config, "EnforcedColonStyle")?,
            ignores_braced,
            ignores_unbraced,
            others_are_fixed: arguments_have_fixed_indentation(config),
        })
    })
}

struct HashAlignment {
    rocket_styles: Vec<HashStyle>,
    colon_styles: Vec<HashStyle>,
    /// As the last argument.
    ignores_braced: bool,
    ignores_unbraced: bool,
    /// `Layout/ArgumentAlignment` indents by a fixed width.
    others_are_fixed: bool,
}

/// One or several.
fn styles(config: &CopConfig, option: &str) -> Result<Vec<HashStyle>, ConfigError> {
    let values = match config.get(option) {
        Some(Value::List(values)) => values.iter().collect(),
        Some(value) => vec![value],
        None => Vec::new(),
    };
    let mut styles = Vec::new();
    for value in values {
        let style = match value.as_str() {
            Some("key") => HashStyle::Key,
            Some("table") => HashStyle::Table,
            Some("separator") => HashStyle::Separator,
            _ => return Err(ConfigError(format!("{option}: {value:?} is not a style"))),
        };
        if !styles.contains(&style) {
            styles.push(style);
        }
    }
    Ok(styles)
}

/// What is wrong by one style.
struct Findings<'a> {
    style: HashStyle,
    layout: HashLayout<'a>,
    offenses: Vec<(Node<'a>, Deltas)>,
    /// A key would have to go past the start of its line.
    is_impossible: bool,
}

impl<'a> Findings<'a> {
    fn add(&mut self, pair: Node<'a>, deltas: Deltas, cx: &Cx<'a>) {
        if deltas == Deltas::default() {
            return;
        }
        if deltas.key < -i64::from(cx.column(pair.span().start)) {
            self.is_impossible = true;
        } else {
            self.offenses.push((pair, deltas));
        }
    }
}

impl Cop for HashAlignment {
    fn interests(&self) -> Interests {
        Interests::new().multiline().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, hash: Node<'a>, cx: &mut Cx<'a>) {
        let Some(first) = hash.pairs().next() else {
            return;
        };
        if self.is_ignored(hash) || self.is_fixed(hash, first, cx) {
            return;
        }
        let can_check = |styles: &[HashStyle]| styles.iter().any(|style| style.can_check(hash));
        if can_check(&self.rocket_styles) && can_check(&self.colon_styles) {
            self.check(hash, first, cx);
        }
    }
}

impl HashAlignment {
    fn is_ignored(&self, hash: Node<'_>) -> bool {
        let is_ignored = if hash.has_braces() {
            self.ignores_braced
        } else {
            self.ignores_unbraced
        };
        is_ignored
            && hash.parent().is_some_and(|call| {
                (call.kind().is_call() || matches!(call.kind(), Kind::Super | Kind::Yield))
                    && call.last_argument().is_some_and(|last| last.is(hash))
            })
    }

    /// `autocorrect_incompatible_with_other_cops?`: a hash that starts on the line of the
    /// method or of the argument before it belongs to `Layout/ArgumentAlignment`.
    fn is_fixed(&self, hash: Node<'_>, first: Node<'_>, cx: &Cx<'_>) -> bool {
        let call = hash.parent().filter(|parent| parent.kind().is_call());
        let Some(call) = call.filter(|_| self.others_are_fixed) else {
            return false;
        };
        let before = match hash.first_child() {
            Some(splat) if is_splat(splat) => splat.first_child(),
            // The method's name is what comes before the first argument.
            _ if call.first_argument().is_some_and(|a| a.is(hash)) => None,
            _ => hash.left_sibling(),
        };
        let before = before.map(Node::span).or(call.loc(Part::Selector));
        let before = before.unwrap_or(call.span());
        let line = first.first_line();
        cx.line(before.start) == line || cx.line(before.end) == line
    }

    fn styles_for(&self, pair: Node<'_>) -> &[HashStyle] {
        if pair.has_hash_rocket() {
            &self.rocket_styles
        } else {
            &self.colon_styles
        }
    }

    fn check<'a>(&self, hash: Node<'a>, first: Node<'a>, cx: &mut Cx<'a>) {
        let mut by_style: Vec<Findings<'a>> = Vec::new();
        for &style in self.styles_for(first) {
            let layout = HashLayout::new(style, hash, first, cx);
            let deltas = layout.deltas_for_first_pair(cx);
            let mut findings = Findings {
                style,
                layout,
                offenses: Vec::new(),
                is_impossible: false,
            };
            findings.add(first, deltas, cx);
            by_style.push(findings);
        }
        let mut splats = Vec::new();
        for element in hash.children() {
            if is_splat(element) {
                let key = match begins_its_line(cx, element) {
                    true => key_delta(first, element, cx),
                    false => 0,
                };
                if key != 0 {
                    let deltas = Deltas {
                        key,
                        ..Deltas::default()
                    };
                    splats.push((element, deltas));
                }
                continue;
            }
            for &style in self.styles_for(element) {
                let known = by_style.iter().position(|findings| findings.style == style);
                let index = known.unwrap_or_else(|| {
                    by_style.push(Findings {
                        style,
                        layout: HashLayout::new(style, hash, first, cx),
                        offenses: Vec::new(),
                        is_impossible: false,
                    });
                    by_style.len() - 1
                });
                let findings = &mut by_style[index];
                let deltas = findings.layout.deltas(element, cx);
                findings.add(element, deltas, cx);
            }
        }
        // RuboCop looks them up by code, so the last of equal elements decides.
        let by_code: ByCode<'a, Deltas> = splats.iter().copied().collect();
        for &(splat, _) in &splats {
            cx.offense_with_fix(splat, SPLAT, |fixer, cx| {
                if let Some(deltas) = by_code.get(splat) {
                    shift(fixer, splat.span(), deltas.key, cx);
                }
            });
        }
        let possible = by_style.iter().filter(|findings| !findings.is_impossible);
        // The first of the styles with the fewest offenses.
        let fewest = possible.min_by_key(|findings| findings.offenses.len());
        let fewest = fewest.or(by_style
            .iter()
            .min_by_key(|findings| findings.offenses.len()));
        let Some(fewest) = fewest else {
            return;
        };
        if fewest.offenses.is_empty() {
            return;
        }
        let by_code = |findings: &Findings<'a>| {
            let deltas: ByCode<'a, Deltas> = findings.offenses.iter().copied().collect();
            (findings.style, deltas)
        };
        let by_code: Vec<_> = by_style.iter().map(by_code).collect();
        for &(pair, _) in &fewest.offenses {
            cx.offense_with_fix(pair, message(fewest.style), |fixer, cx| {
                // The fix is always the first style's.
                let style = self.styles_for(pair).first();
                let deltas = by_code.iter().find(|(known, _)| Some(known) == style);
                if let Some(deltas) = deltas.and_then(|(_, deltas)| deltas.get(pair)) {
                    correct(fixer, pair, *deltas, cx);
                }
            });
        }
    }
}

fn is_splat(node: Node<'_>) -> bool {
    matches!(node.kind(), Kind::Kwsplat | Kind::ForwardedKwrestarg)
}

fn message(style: HashStyle) -> &'static str {
    match style {
        HashStyle::Key => "Align the keys of a hash literal if they span more than one line.",
        HashStyle::Separator => {
            "Align the separators of a hash literal if they span more than one line."
        }
        HashStyle::Table => {
            "Align the keys and values of a hash literal if they span more than one line."
        }
    }
}

fn correct(fixer: &mut Fixer, pair: Node<'_>, deltas: Deltas, cx: &Cx<'_>) {
    let parts = (pair.key(), pair.loc(Part::Operator), pair.pair_value());
    match parts {
        (Some(key), Some(separator), Some(value)) if !pair.is_value_omission() => {
            shift(fixer, key.span(), deltas.key, cx);
            shift(fixer, separator, deltas.separator, cx);
            shift(fixer, value.span(), deltas.value, cx);
        }
        _ => shift(fixer, pair.span(), deltas.key, cx),
    }
}

/// Puts spaces in front of it, or takes away what is there.
fn shift(fixer: &mut Fixer, at: Span, by: i64, cx: &Cx<'_>) {
    if by > 0 {
        fixer.insert_before(at, " ".repeat(by as usize));
    } else if by < 0 {
        fixer.remove(Span::new(offset_by(cx, at.start, by), at.start));
    }
}
