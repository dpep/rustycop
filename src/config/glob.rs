//! Ruby's `File.fnmatch?` and `Dir.glob`, following `dir.c`, and RuboCop's
//! `PathUtil.match_path?` on top. Adapted from Ruby; see NOTICE.md.

use super::paths::{Env, basename, dirname};
use super::regexp::RubyRegex;
use super::value::Value;
use memchr::memmem;
use std::fs::DirEntry;

/// `FNM_PATHNAME | FNM_EXTGLOB`, with `FNM_DOTMATCH` if `dots`.
pub(crate) fn fnmatch(pattern: &str, path: &str, dots: bool) -> bool {
    if !pattern.contains(['{', '}']) {
        return match_pathname(pattern.as_bytes(), path.as_bytes(), dots);
    }
    expand_braces(pattern)
        .iter()
        .any(|p| match_pathname(p.as_bytes(), path.as_bytes(), dots))
}

/// `FNM_PATHNAME` alone, as `--show-cops` matches names.
pub(crate) fn fnmatch_plain(pattern: &str, name: &str) -> bool {
    match_pathname(pattern.as_bytes(), name.as_bytes(), false)
}

/// Every alternative of `a{b,c}d`. Nothing at all if a brace is unbalanced.
pub(crate) fn expand_braces(pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    expand_into(pattern, &mut out);
    out
}

fn expand_into(pattern: &str, out: &mut Vec<String>) {
    let bytes = pattern.as_bytes();
    let (mut open, mut close, mut depth, mut i) = (None, None, 0, 0);
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                if depth == 0 {
                    open = Some(i);
                }
                depth += 1;
            }
            b'}' if open.is_some() => {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
            b'\\' => i += 1,
            _ => {}
        }
        i += 1;
    }
    let (open, close) = match (open, close) {
        (Some(open), Some(close)) => (open, close),
        (None, _) => return out.push(pattern.into()),
        (Some(_), None) => return,
    };
    let mut p = open;
    while p < close {
        p += 1;
        let start = p;
        let mut depth = 0;
        while p < close && !(bytes[p] == b',' && depth == 0) {
            match bytes[p] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                b'\\' => {
                    p += 1;
                    if p == close {
                        break;
                    }
                }
                _ => {}
            }
            p += 1;
        }
        let alternative = format!(
            "{}{}{}",
            &pattern[..open],
            &pattern[start..p],
            &pattern[close + 1..]
        );
        expand_into(&alternative, out);
    }
}

fn at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// The length of the character at `i`.
fn char_len(s: &[u8], i: usize) -> usize {
    let len = match at(s, i) {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xFF => 4,
        _ => 1,
    };
    len.min(s.len().saturating_sub(i)).max(1)
}

fn code_point(s: &[u8], i: usize) -> u32 {
    let end = (i + char_len(s, i)).min(s.len());
    std::str::from_utf8(&s[i..end])
        .ok()
        .and_then(|s| s.chars().next())
        .map_or(u32::from(at(s, i)), u32::from)
}

fn unescape(p: &[u8], i: usize) -> usize {
    if at(p, i) == b'\\' && at(p, i + 1) != 0 {
        i + 1
    } else {
        i
    }
}

fn is_end(s: &[u8], i: usize) -> bool {
    i >= s.len() || s[i] == b'/'
}

/// The position after `]` if the set starting after `[` holds the character.
fn bracket(p: &[u8], mut i: usize, s: &[u8], at_s: usize) -> Option<usize> {
    let negated = matches!(at(p, i), b'!' | b'^');
    if negated {
        i += 1;
    }
    let c = code_point(s, at_s);
    let mut found = false;
    while i < p.len() {
        if p[i] == b']' {
            return (found != negated).then_some(i + 1);
        }
        let low = if p[i] == b'\\' { i + 1 } else { i };
        if low >= p.len() {
            return None;
        }
        i = low + char_len(p, low);
        if i >= p.len() {
            return None;
        }
        if p[i] == b'-' && at(p, i + 1) != b']' {
            let high = if at(p, i + 1) == b'\\' { i + 2 } else { i + 1 };
            if high >= p.len() {
                return None;
            }
            i = high + char_len(p, high);
            found |= (code_point(p, low)..=code_point(p, high)).contains(&c);
        } else {
            found |= code_point(p, low) == c;
        }
    }
    None
}

/// One path element. Returns whether it matched and how far both sides got.
fn match_element(p: &[u8], s: &[u8], dots: bool) -> (bool, usize, usize) {
    let (mut i, mut j) = (0, 0);
    let mut retry: Option<(usize, usize)> = None;
    if !dots && at(s, 0) == b'.' && at(p, unescape(p, 0)) != b'.' {
        return (false, i, j);
    }
    loop {
        let mut failed = false;
        match at(p, i) {
            b'*' => {
                while at(p, i) == b'*' {
                    i += 1;
                }
                if is_end(p, unescape(p, i)) {
                    return (true, unescape(p, i), j);
                }
                if is_end(s, j) {
                    return (false, i, j);
                }
                retry = Some((i, j));
                continue;
            }
            b'?' => {
                if is_end(s, j) {
                    return (false, i, j);
                }
                i += 1;
                j += char_len(s, j);
                continue;
            }
            b'[' => {
                if is_end(s, j) {
                    return (false, i, j);
                }
                if let Some(next) = bracket(p, i + 1, s, j) {
                    i = next;
                    j += char_len(s, j);
                    continue;
                }
                failed = true;
            }
            _ => {}
        }
        if !failed {
            i = unescape(p, i);
            if is_end(s, j) {
                return (is_end(p, i), i, j);
            }
            if is_end(p, i) {
                failed = true;
            } else {
                let len = char_len(p, i);
                if s.len() >= j + len && p[i..i + len] == s[j..j + len] {
                    i += len;
                    j += len;
                    continue;
                }
                failed = true;
            }
        }
        if failed {
            let Some((pattern, subject)) = retry else {
                return (false, i, j);
            };
            j = subject + char_len(s, subject);
            i = pattern;
            retry = Some((pattern, j));
        }
    }
}

fn match_pathname(p: &[u8], s: &[u8], dots: bool) -> bool {
    let (mut i, mut j) = (0, 0);
    let mut retry: Option<(usize, usize)> = None;
    loop {
        if p[i..].starts_with(b"**/") {
            while p[i..].starts_with(b"**/") {
                i += 3;
            }
            retry = Some((i, j));
        }
        let (matched, used_p, used_s) = match_element(&p[i..], &s[j..], dots);
        if matched {
            i += used_p;
            j += used_s;
            while !is_end(s, j) {
                j += 1;
            }
            if i < p.len() && j < s.len() {
                i += 1;
                j += 1;
                continue;
            }
            if i >= p.len() && j >= s.len() {
                return true;
            }
        }
        let Some((pattern, mut subject)) = retry else {
            return false;
        };
        if !dots && at(s, subject) == b'.' {
            return false;
        }
        while !is_end(s, subject) {
            subject += 1;
        }
        if subject >= s.len() {
            return false;
        }
        i = pattern;
        j = subject + 1;
        retry = Some((pattern, j));
    }
}

pub(crate) fn is_glob(pattern: &str) -> bool {
    pattern.contains(['*', '{', '[', '?'])
}

/// One Include or Exclude entry, matched as `PathUtil.match_path?` does.
#[derive(Debug)]
pub(crate) enum PathPattern {
    Exact(String),
    Glob(Glob),
    Regexp(RubyRegex),
    /// Not a string or regexp: matches nothing.
    Never,
}

#[derive(Debug)]
pub(crate) struct Glob {
    /// As written, which decides what it is matched against.
    written: String,
    alternatives: Vec<Alternative>,
    /// What every match must start and end with: most paths fail here.
    head: String,
    tail: String,
}

/// A glob without braces.
#[derive(Debug)]
struct Alternative {
    pattern: String,
    /// The longest text that it has between two wildcards, and every match too.
    inner: memmem::Finder<'static>,
}

impl Alternative {
    fn new(pattern: String) -> Self {
        let is_plain = !pattern.contains(['[', '\\']);
        let mut parts = if is_plain { pattern.as_str() } else { "" }.split(['*', '?']);
        // The pattern's head and tail are compared first.
        parts.next();
        parts.next_back();
        // `**/` also matches nothing, slash included.
        let parts = parts.map(|part| part.trim_start_matches('/'));
        let inner = parts.max_by_key(|part| part.len()).unwrap_or("");
        Self {
            inner: memmem::Finder::new(inner).into_owned(),
            pattern,
        }
    }

    fn matches(&self, path: &str, dots: bool) -> bool {
        match_pathname(self.pattern.as_bytes(), path.as_bytes(), dots)
    }
}

impl PathPattern {
    pub(crate) fn new(value: &Value, env: &Env) -> Result<Self, String> {
        Ok(match value {
            Value::Str(s) if !is_glob(s) => Self::Exact(s.clone()),
            Value::Str(s) => {
                let pattern = if s.starts_with("..") {
                    env.expand(s)
                } else {
                    s.clone()
                };
                let special = ['*', '{', '[', '?', '\\', ']', '}'];
                let head = pattern.find(special).unwrap_or(pattern.len());
                let tail = pattern.rfind(special).map_or(0, |i| i + 1);
                Self::Glob(Glob {
                    written: s.clone(),
                    alternatives: expand_braces(&pattern)
                        .into_iter()
                        .map(Alternative::new)
                        .collect(),
                    head: pattern[..head].into(),
                    // `**/` also matches nothing, slash included.
                    tail: pattern[tail..].trim_start_matches('/').into(),
                })
            }
            Value::Regexp(literal) => Self::Regexp(RubyRegex::from_literal(literal)?),
            _ => Self::Never,
        })
    }

    pub(crate) fn matches(&self, path: &str) -> bool {
        match self {
            Self::Exact(pattern) => pattern == path,
            Self::Regexp(re) => re.is_match(path),
            Self::Glob(glob) => glob.matches(path),
            Self::Never => false,
        }
    }

    /// Whether the pattern is written as an absolute or parent-relative path.
    pub(crate) fn is_anchored(&self) -> bool {
        match self {
            Self::Exact(s) | Self::Glob(Glob { written: s, .. }) => {
                s.starts_with('/') || s.starts_with("..")
            }
            // Ruby asks `to_s`, which starts with `(?`.
            Self::Regexp(_) | Self::Never => false,
        }
    }

    /// Whether it could name a hidden file.
    pub(crate) fn may_be_hidden(&self) -> bool {
        match self {
            Self::Exact(s) | Self::Glob(Glob { written: s, .. }) => {
                s.starts_with('.') || s.contains("/.")
            }
            Self::Regexp(_) => true,
            Self::Never => false,
        }
    }
}

impl Glob {
    fn matches(&self, path: &str) -> bool {
        if self.written == path {
            return true;
        }
        if !path.starts_with(&self.head) || !path.ends_with(&self.tail) {
            return false;
        }
        let mut left = self
            .alternatives
            .iter()
            .filter(|alternative| alternative.inner.find(path.as_bytes()).is_some())
            .peekable();
        let as_visible = left.peek().is_some() && is_hidden_in_visible_dir(path);
        left.any(|one| one.matches(path, false) || (as_visible && one.matches(path, true)))
    }
}

/// Patterns match a hidden file as if it weren't, unless its directory is
/// hidden too. Without a `/` in the path RuboCop never looks.
fn is_hidden_in_visible_dir(path: &str) -> bool {
    path.contains('/')
        && basename(path).starts_with('.')
        && !dirname(path).split('/').any(|dir| dir.starts_with('.'))
}

/// `Dir.glob(pattern)`, sorted, relative patterns against `cwd`. Hidden
/// entries need a written dot, and `**/` does not follow symlinks.
pub(crate) fn dir_glob(pattern: &str, cwd: &str) -> Vec<String> {
    let mut found = Vec::new();
    for alternative in expand_braces(pattern) {
        let (root, rest) = match alternative.strip_prefix('/') {
            Some(rest) => ("/".to_string(), rest.to_string()),
            None => (String::new(), alternative),
        };
        let parts: Vec<&str> = rest.split('/').collect();
        glob_into(cwd, &root, &parts, &mut found);
    }
    found
}

fn glob_into(cwd: &str, base: &str, parts: &[&str], found: &mut Vec<String>) {
    let Some((&part, rest)) = parts.split_first() else {
        return;
    };
    let on_disk = |path: &str| {
        if path.starts_with('/') {
            path.to_string()
        } else {
            format!("{cwd}/{path}")
        }
    };
    if part == "**" && !rest.is_empty() {
        glob_into(cwd, base, rest, found);
        let is_entered = |entry: &DirEntry| {
            let name = entry.file_name();
            let is_real_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            is_real_dir && !name.as_encoded_bytes().starts_with(b".")
        };
        for name in entries_where(&on_disk(base), is_entered) {
            glob_into(cwd, &format!("{base}{name}/"), parts, found);
        }
        return;
    }
    if part.is_empty() {
        // A trailing slash: directories only, and keep the slash.
        if rest.is_empty() {
            found.push(base.into());
        } else {
            glob_into(cwd, base, rest, found);
        }
        return;
    }
    let names = if is_glob(part) || part.contains('\\') {
        let tail = literal_tail(part);
        let mut names = entries(&on_disk(base));
        names.retain(|name| name.ends_with(tail) && fnmatch_plain(part, name));
        names
    } else {
        vec![part.to_string()]
    };
    for name in names {
        let path = format!("{base}{name}");
        let on_disk = on_disk(&path);
        if rest.is_empty() {
            if std::fs::symlink_metadata(&on_disk).is_ok() {
                found.push(path);
            }
        } else if std::path::Path::new(&on_disk).is_dir() {
            glob_into(cwd, &format!("{path}/"), rest, found);
        }
    }
}

/// What every match must end with.
fn literal_tail(pattern: &str) -> &str {
    let end = pattern.rfind(['*', '?', ']', '}', '\\']);
    match end {
        Some(at) if pattern.as_bytes()[at] == b'\\' => "",
        Some(at) => &pattern[at + 1..],
        None => "",
    }
}

/// Names in a directory, sorted, without `.` and `..`.
pub(crate) fn entries(dir: &str) -> Vec<String> {
    entries_where(dir, |_| true)
}

fn entries_where(dir: &str, keep: impl Fn(&DirEntry) -> bool) -> Vec<String> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = read
        .filter_map(|entry| entry.ok().filter(&keep)?.file_name().into_string().ok())
        .collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers recorded by `tests/config/fnmatch.rb`.
    #[test]
    fn fnmatch_agrees_with_ruby() {
        let recorded = include_str!("../../tests/config/fnmatch.tsv");
        let mut count = 0;
        for line in recorded.lines() {
            let [pattern, path, plain, dots] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("bad line: {line}");
            };
            assert_eq!(fnmatch(pattern, path, false), plain == "1", "{line}");
            assert_eq!(fnmatch(pattern, path, true), dots == "1", "{line}");
            count += 1;
        }
        assert!(count > 1000, "only {count} cases");
    }

    #[test]
    fn a_match_has_the_longest_text_between_wildcards() {
        let inner = |pattern: &str| {
            let alternative = Alternative::new(pattern.into());
            String::from_utf8(alternative.inner.needle().to_vec()).unwrap()
        };
        assert_eq!(inner("/project/**/spec/models/**/*.rb"), "spec/models/");
        assert_eq!(inner("**/a/**/long/*.rb"), "long/");
        assert_eq!(inner("**/*_spec.rb"), "");
        assert_eq!(inner("lib/**/*"), "");
        assert_eq!(inner("*x[abc]long*"), "");
        assert_eq!(inner(r"*x\*long*"), "");
    }

    /// The shortcuts must never change an answer.
    #[test]
    fn shortcut_is_sound() {
        let env = Env::default();
        for line in include_str!("../../tests/config/fnmatch.tsv").lines() {
            let mut fields = line.split('\t');
            let (pattern, path) = (fields.next().unwrap(), fields.next().unwrap());
            if pattern.starts_with("..") {
                continue;
            }
            let slow = pattern == path
                || (is_glob(pattern) && fnmatch(pattern, path, false))
                || (is_hidden_in_visible_dir(path) && fnmatch(pattern, path, true));
            let fast = PathPattern::new(&Value::Str(pattern.into()), &env)
                .unwrap()
                .matches(path);
            assert_eq!(fast, slow, "{pattern} {path}");
        }
        let parts = [
            "**/", "a/", "ab/", "*b/", ".a/", "a", "*a", "*", "**", "?a*", "{a,*b/a}", "a*b.*",
        ];
        let names = ["a", "ab", ".a", "b.a", "aab.b"];
        let mut paths: Vec<String> = names.map(str::to_owned).to_vec();
        for depth in 0..2 {
            let longer = paths
                .iter()
                .flat_map(|path| names.map(|n| format!("{n}/{path}")));
            let longer: Vec<String> = longer.collect();
            paths.extend(
                longer
                    .into_iter()
                    .filter(|path| path.matches('/').count() > depth),
            );
        }
        let mut matched = 0;
        for (a, b, c) in parts.iter().flat_map(|a| {
            let pairs = parts.iter().flat_map(|b| parts.iter().map(move |c| (b, c)));
            pairs.map(move |(b, c)| (a, b, c))
        }) {
            let pattern = format!("{a}{b}{c}");
            let fast = PathPattern::new(&Value::Str(pattern.clone()), &env).unwrap();
            for path in &paths {
                let slow = pattern == *path
                    || fnmatch(&pattern, path, false) && is_glob(&pattern)
                    || (is_glob(&pattern)
                        && is_hidden_in_visible_dir(path)
                        && fnmatch(&pattern, path, true));
                assert_eq!(fast.matches(path), slow, "{pattern} {path}");
                matched += usize::from(slow);
            }
        }
        assert!(matched > 1000, "{matched}");
    }
}
