//! "Did you mean": RuboCop's `NameSimilarity`.
//!
//! Adapted from it (MIT, Copyright (c) Bozhidar Batsov) and
//! the did_you_mean gem's `SpellChecker` (MIT, Copyright (c) Yuki Nishijima).

use std::collections::BinaryHeap;

/// Names to look for a similar one in, ready to compare.
pub struct KnownNames<'a>(Vec<Known<'a>>);

struct Known<'a> {
    name: &'a str,
    normalized: Vec<char>,
    letters: u64,
}

impl<'a> KnownNames<'a> {
    pub fn new(names: impl IntoIterator<Item = &'a str>) -> Self {
        let known = names.into_iter().map(|name| {
            let normalized = normalize(name);
            let letters = letters(&normalized);
            Known {
                name,
                normalized,
                letters,
            }
        });
        Self(known.collect())
    }

    /// The one most like `name`, if any is close.
    pub fn most_like(&self, name: &str) -> Option<&'a str> {
        self.like(name).next()
    }

    /// `DidYouMean::SpellChecker#correct`: all that `name` may be a typing error for, or else
    /// one that is spelled much like it. The closest comes first.
    pub fn like(&self, name: &str) -> impl Iterator<Item = &'a str> {
        let input = normalize(name);
        let letters = letters(&input);
        let threshold = if input.len() > 3 { 0.834 } else { 0.77 };
        let mut jaro = Jaro::default();
        let mut close = BinaryHeap::new();
        for (index, other) in self.0.iter().enumerate() {
            let alone = (other.letters & !letters, letters & !other.letters);
            if other.name == name
                || !may_reach(threshold, &other.normalized, &input, alone)
                || jaro.winkler(&other.normalized, &input) < threshold
            {
                continue;
            }
            let similarity = jaro.winkler(&other.name.chars().collect::<Vec<_>>(), &input);
            // Of equals, the last comes first: Ruby sorts, then reverses. The bits of
            // numbers that aren't negative are in the order of the numbers.
            close.push((similarity.to_bits(), index));
        }
        let (mut misspelled, mut is_any_mistyped) = (None, false);
        std::iter::from_fn(move || {
            while let Some((_, index)) = close.pop() {
                let other = &self.0[index];
                let distance = distance(&other.normalized, &input);
                if distance <= input.len().div_ceil(4) {
                    is_any_mistyped = true;
                    return Some(other.name);
                }
                if distance < input.len().min(other.normalized.len()) {
                    misspelled.get_or_insert(other.name);
                }
            }
            misspelled.take().filter(|_| !is_any_mistyped)
        })
    }
}

fn normalize(name: &str) -> Vec<char> {
    let lower = name.to_lowercase();
    lower.chars().filter(|char| *char != '@').collect()
}

/// A bit for each letter. Some share one.
fn letters(name: &[char]) -> u64 {
    name.iter()
        .fold(0, |known, char| known | 1 << (*char as u32 % 64))
}

/// Whether the similarity can be as high, by how many letters only one of them has. Rules
/// out most names before the comparison.
fn may_reach(threshold: f64, a: &[char], b: &[char], alone: (u64, u64)) -> bool {
    let in_both = |name: &[char], alone: u64| name.len() - alone.count_ones() as usize;
    let matched = in_both(a, alone.0).min(in_both(b, alone.1)) as f64;
    let jaro = (matched / a.len() as f64 + matched / b.len() as f64 + 1.0) / 3.0;
    // As much as the same start can add, and some for rounding.
    jaro + 0.4 * (1.0 - jaro) + 1e-9 >= threshold
}

/// With room that is kept from one comparison to the next.
#[derive(Default)]
struct Jaro {
    is_matched: Vec<bool>,
    matched: Vec<char>,
}

impl Jaro {
    fn winkler(&mut self, a: &[char], b: &[char]) -> f64 {
        let similarity = self.similarity(a, b);
        if similarity <= 0.7 {
            return similarity;
        }
        let prefix = a.iter().zip(b).take(4).take_while(|(a, b)| a == b).count();
        similarity + prefix as f64 * 0.1 * (1.0 - similarity)
    }

    fn similarity(&mut self, a: &[char], b: &[char]) -> f64 {
        let (a, b) = if a.len() > b.len() { (b, a) } else { (a, b) };
        let reach = if b.len() > 3 { b.len() / 2 - 1 } else { 0 };
        let Self {
            is_matched,
            matched,
        } = self;
        is_matched.clear();
        is_matched.resize(b.len(), false);
        matched.clear();
        for (i, char) in a.iter().enumerate() {
            let mut near = i.saturating_sub(reach)..(i + reach + 1).min(b.len());
            if let Some(j) = near.find(|&j| !is_matched[j] && b[j] == *char) {
                is_matched[j] = true;
                matched.push(*char);
            }
        }
        if matched.is_empty() {
            return 0.0;
        }
        let in_b = b.iter().zip(is_matched).filter(|(_, matched)| **matched);
        let moved = matched.iter().zip(in_b).filter(|(a, (b, _))| a != b);
        let moved = (moved.count() / 2) as f64;
        let matched = matched.len() as f64;
        (matched / a.len() as f64 + matched / b.len() as f64 + (matched - moved) / matched) / 3.0
    }
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let chars = |text: &str| text.chars().collect::<Vec<_>>();
    distance(&chars(a), &chars(b))
}

/// `DidYouMean::Levenshtein.distance`
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, a) in a.iter().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(a != b);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::KnownNames;

    /// What `RuboCop::NameSimilarity.find_similar_name` answers.
    #[test]
    fn answers_as_did_you_mean_does() {
        let cases: &[(&str, &[&str], Option<&str>)] = &[
            ("environment", &["enviromnent", "env"], Some("enviromnent")),
            ("foo", &["bar", "foo"], None),
            ("fooo", &["foo", "food"], Some("foo")),
            ("enviromnent", &["environment", "foo"], Some("environment")),
            ("ab", &["a", "abc", "b"], Some("abc")),
            ("user", &["users", "Users", "used"], Some("users")),
            ("value1", &["value2", "value3"], Some("value3")),
        ];
        for (name, known, similar) in cases {
            let names = KnownNames::new(known.iter().copied());
            assert_eq!(names.most_like(name), *similar, "{name}");
        }
    }

    /// What `DidYouMean::SpellChecker#correct` answers.
    #[test]
    fn has_all_that_are_mistyped_or_else_one_that_is_misspelled() {
        let cases: &[(&str, &[&str], &[&str])] = &[
            ("tesst", &["tesr", "production", "test"], &["test", "tesr"]),
            ("developmint", &["deployment", "developed"], &["deployment"]),
            ("foo", &["bar"], &[]),
        ];
        for (name, known, similar) in cases {
            let names = KnownNames::new(known.iter().copied());
            assert_eq!(names.like(name).collect::<Vec<_>>(), *similar, "{name}");
        }
    }
}
