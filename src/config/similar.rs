//! Ruby's `DidYouMean::SpellChecker`, for "Did you mean" messages.
//! Adapted from the did_you_mean gem; see NOTICE.md.

/// Names from `dictionary` close to `input`, best first.
pub(crate) fn similar<'a>(
    input: &str,
    dictionary: impl IntoIterator<Item = &'a str>,
) -> Vec<&'a str> {
    let normalized = normalize(input);
    let length = normalized.chars().count();
    let threshold = if length > 3 { 0.834 } else { 0.77 };
    let mut words: Vec<(f64, &str)> = dictionary
        .into_iter()
        .filter(|word| *word != input && jaro_winkler(&normalize(word), &normalized) >= threshold)
        .map(|word| (jaro_winkler(word, &normalized), word))
        .collect();
    words.sort_by(|a, b| b.0.total_cmp(&a.0));

    let distance = |word: &str| levenshtein(&normalize(word), &normalized);
    let limit = (length as f64 * 0.25).ceil() as usize;
    let close: Vec<&str> = words
        .iter()
        .map(|(_, word)| *word)
        .filter(|word| distance(word) <= limit)
        .collect();
    if !close.is_empty() {
        return close;
    }
    words
        .iter()
        .map(|(_, word)| *word)
        .find(|word| distance(word) < length.min(word.chars().count()))
        .into_iter()
        .collect()
}

fn normalize(word: &str) -> String {
    word.to_lowercase().replace('@', "")
}

fn jaro(a: &[char], b: &[char]) -> f64 {
    let (a, b) = if a.len() > b.len() { (b, a) } else { (a, b) };
    let range = if b.len() > 3 { b.len() / 2 - 1 } else { 0 };
    let mut matched_a = vec![false; a.len()];
    let mut matched_b = vec![false; b.len()];
    for (i, c) in a.iter().enumerate() {
        for j in i.saturating_sub(range)..=(i + range).min(b.len().saturating_sub(1)) {
            if !matched_b[j] && *c == b[j] {
                matched_a[i] = true;
                matched_b[j] = true;
                break;
            }
        }
    }
    let pick = |chars: &[char], matched: &[bool]| -> Vec<char> {
        let pairs = chars.iter().zip(matched);
        pairs.filter(|(_, m)| **m).map(|(c, _)| *c).collect()
    };
    let (in_a, in_b) = (pick(a, &matched_a), pick(b, &matched_b));
    if in_a.is_empty() {
        return 0.0;
    }
    let m = in_a.len() as f64;
    let moved = in_a.iter().zip(&in_b).filter(|(x, y)| x != y).count();
    let t = (moved / 2) as f64;
    (m / a.len() as f64 + m / b.len() as f64 + (m - t) / m) / 3.0
}

fn jaro_winkler(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let distance = jaro(&a, &b);
    if distance <= 0.7 {
        return distance;
    }
    let prefix = a.iter().zip(&b).take(4).take_while(|(x, y)| x == y).count();
    distance + prefix as f64 * 0.1 * (1.0 - distance)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let substituted = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = substituted.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
