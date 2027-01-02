//! "Did you mean": RuboCop's `NameSimilarity`.
//!
//! Adapted from it (MIT, Copyright (c) Bozhidar Batsov) and
//! the did_you_mean gem's `SpellChecker` (MIT, Copyright (c) Yuki Nishijima).

/// The name most like `name`, if any is close.
pub fn find_similar_name<'a>(name: &str, known: &[&'a str]) -> Option<&'a str> {
    similar_names(name, known).first().copied()
}

/// `DidYouMean::SpellChecker#correct`: all names that `name` may be a typing error for, or else
/// one that is spelled much like it. The closest comes first.
pub fn similar_names<'a>(name: &str, known: &[&'a str]) -> Vec<&'a str> {
    let input = normalize(name);
    let length = input.chars().count();
    let threshold = if length > 3 { 0.834 } else { 0.77 };
    let others = known.iter().filter(|other| **other != name);
    let mut close: Vec<(f64, &str)> = others
        .filter(|other| jaro_winkler(&normalize(other), &input) >= threshold)
        .map(|other| (jaro_winkler(other, &input), *other))
        .collect();
    // Of equals, the last comes first: Ruby sorts, then reverses.
    close.sort_by(|a, b| a.0.total_cmp(&b.0));
    close.reverse();

    let distance = |other: &str| levenshtein(&normalize(other), &input);
    let misspelled = |other: &str| length.min(normalize(other).chars().count());
    let names = || close.iter().map(|(_, other)| *other);
    let mistyped: Vec<&str> = names()
        .filter(|other| distance(other) <= length.div_ceil(4))
        .collect();
    if !mistyped.is_empty() {
        return mistyped;
    }
    let similar = names().find(|other| distance(other) < misspelled(other));
    similar.into_iter().collect()
}

fn normalize(name: &str) -> String {
    name.to_lowercase().replace('@', "")
}

fn jaro_winkler(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let similarity = jaro(&a, &b);
    if similarity <= 0.7 {
        return similarity;
    }
    let prefix = a.iter().zip(&b).take(4).take_while(|(a, b)| a == b).count();
    similarity + prefix as f64 * 0.1 * (1.0 - similarity)
}

fn jaro(a: &[char], b: &[char]) -> f64 {
    let (a, b) = if a.len() > b.len() { (b, a) } else { (a, b) };
    let reach = if b.len() > 3 { b.len() / 2 - 1 } else { 0 };
    let mut in_b = vec![false; b.len()];
    let mut from_a = Vec::new();
    for (i, char) in a.iter().enumerate() {
        let near = i.saturating_sub(reach)..(i + reach + 1).min(b.len());
        if let Some(j) = near.into_iter().find(|&j| !in_b[j] && b[j] == *char) {
            in_b[j] = true;
            from_a.push(char);
        }
    }
    if from_a.is_empty() {
        return 0.0;
    }
    let from_b = b.iter().zip(&in_b).filter(|(_, matched)| **matched);
    let moved = from_a.iter().zip(from_b).filter(|(a, (b, _))| *a != b);
    let moved = (moved.count() / 2) as f64;
    let matched = from_a.len() as f64;
    (matched / a.len() as f64 + matched / b.len() as f64 + (matched - moved) / matched) / 3.0
}

/// `DidYouMean::Levenshtein.distance`
pub fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, a) in a.chars().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(a != *b);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::find_similar_name;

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
            assert_eq!(find_similar_name(name, known), *similar, "{name}");
        }
    }
}
