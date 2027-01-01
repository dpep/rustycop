//! The variables that `/(?<name>...)/ =~ x` assigns.

use crate::tree::Node;

const RESERVED_WORDS: [&str; 40] = [
    "__ENCODING__",
    "__FILE__",
    "__LINE__",
    "BEGIN",
    "END",
    "alias",
    "and",
    "begin",
    "break",
    "case",
    "class",
    "def",
    "do",
    "else",
    "elsif",
    "end",
    "ensure",
    "false",
    "for",
    "if",
    "in",
    "module",
    "next",
    "nil",
    "not",
    "or",
    "redo",
    "rescue",
    "retry",
    "return",
    "self",
    "super",
    "then",
    "true",
    "undef",
    "unless",
    "until",
    "when",
    "while",
    "yield",
];

/// The named groups that become variables, in order and without repeats.
pub(super) fn captured_variables(regexp: Node<'_>) -> Vec<String> {
    let pattern: String = regexp.children().filter_map(Node::str_value).collect();
    let mut names = Vec::new();
    for name in group_names(&pattern, regexp.has_regexp_option('x')) {
        if is_variable_name(name) && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

fn is_variable_name(name: &str) -> bool {
    let starts_well = |c: char| match c {
        'a'..='z' | '_' => true,
        // Neither uppercase nor titlecase, such as `ǅ`.
        _ => !c.is_ascii() && (c.is_lowercase() || c.to_lowercase().eq([c])),
    };
    let goes_on = |c: char| c.is_ascii_alphanumeric() || c == '_' || !c.is_ascii();
    name.starts_with(starts_well) && name.chars().all(goes_on) && !RESERVED_WORDS.contains(&name)
}

/// Every `(?<name>` and `(?'name'`, leaving out what only looks like one in an
/// escape, a character class or a comment.
fn group_names(pattern: &str, extended: bool) -> Vec<&str> {
    let bytes = pattern.as_bytes();
    let mut names = Vec::new();
    // Whether `x` is on in each open group.
    let mut groups = vec![extended];
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => i = class_end(bytes, i),
            b'#' if groups.last() == Some(&true) => {
                i += memchr::memchr(b'\n', &bytes[i..]).unwrap_or(bytes.len());
            }
            b')' if groups.len() > 1 => {
                groups.pop();
            }
            b'(' => {
                let extended = groups.last() == Some(&true);
                let rest = &pattern[i + 1..];
                if rest.starts_with("?#") {
                    i = comment_end(bytes, i);
                } else if let Some((name, length)) = group_name(rest) {
                    names.push(name);
                    groups.push(extended);
                    i += length;
                } else if let Some((extended, own_group, length)) = inline_options(rest, extended) {
                    if own_group {
                        groups.push(extended);
                    } else if let Some(group) = groups.last_mut() {
                        *group = extended;
                    }
                    i += length;
                } else {
                    groups.push(extended);
                }
            }
            _ => {}
        }
        i += 1;
    }
    names
}

/// The name that follows a `(`, and how long its `?<name>` is.
fn group_name(rest: &str) -> Option<(&str, usize)> {
    let (after, close) = if let Some(after) = rest.strip_prefix("?<") {
        (after, '>')
    } else {
        (rest.strip_prefix("?'")?, '\'')
    };
    if after.starts_with(['=', '!']) {
        return None;
    }
    let name = &after[..after.find(close)?];
    Some((name, name.len() + 3))
}

/// For `?mix-mix)` or `?mix-mix:` after a `(`: whether `x` is on, whether it is a
/// group of its own, and the length.
fn inline_options(rest: &str, mut extended: bool) -> Option<(bool, bool, usize)> {
    let options = rest.strip_prefix('?')?;
    let mut on = true;
    for (i, c) in options.char_indices() {
        match c {
            '-' => on = false,
            'x' => extended = on,
            'm' | 'i' | 'a' | 'd' | 'u' => {}
            ':' => return Some((extended, true, i + 2)),
            ')' => return Some((extended, false, i + 2)),
            _ => return None,
        }
    }
    None
}

/// The index of the `)` that ends a `(?#...)`.
fn comment_end(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i] != b')' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i
}

/// The index of the `]` that ends a character class, which may hold others.
fn class_end(bytes: &[u8], mut i: usize) -> usize {
    let mut depth = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' => {
                depth += 1;
                if bytes.get(i + 1) == Some(&b'^') {
                    i += 1;
                }
                // `[]a]` holds a `]`.
                if bytes.get(i + 1) == Some(&b']') {
                    i += 1;
                }
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_groups_have_names() {
        let cases: &[(&str, bool, &[&str])] = &[
            ("(?<a>x)(?'b'y)(?<a>z)", false, &["a", "b", "a"]),
            ("(?<=a)(?<!b)(?:c)(?=d)(e)", false, &[]),
            (r"\(?<a>x)\\(?<b>y)", false, &["b"]),
            ("[(?<a>](?<b>.)", false, &["b"]),
            ("[]](?<b>.)[^]](?<c>x)", false, &["b", "c"]),
            ("[](?<a>](?<b>.)", false, &["b"]),
            ("[a[(?<b>]&&[:alpha:]](?<c>x)", false, &["c"]),
            (r"(?# (?<a>\) )(?<b>x)", false, &["b"]),
            ("# (?<a>x)\n(?<b>y)", false, &["a", "b"]),
            ("# (?<a>x)\n(?<b>y)", true, &["b"]),
            ("(?x: # (?<a>x)\n(?<b>y)) # (?<c>z)", false, &["b", "c"]),
            ("(z(?x) # (?<a>x)\n)y # (?<c>z)", false, &["c"]),
            ("(?-x: # (?<a>x)\n) # (?<c>z)", true, &["a"]),
            ("(?mi-x)(?<a>b)", true, &["a"]),
            ("(?<a", false, &[]),
        ];
        for (pattern, extended, names) in cases {
            assert_eq!(group_names(pattern, *extended), *names, "{pattern}");
        }
    }

    #[test]
    fn a_name_must_be_a_local_variables() {
        for name in ["a", "_", "a1", "\u{e9}t\u{e9}", "if_", "\u{5909}"] {
            assert!(is_variable_name(name), "{name}");
        }
        for name in ["", "A", "1a", "if", "\u{c9}t\u{e9}", "\u{1c5}a", "a-b"] {
            assert!(!is_variable_name(name), "{name}");
        }
    }
}
