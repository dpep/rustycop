//! Regular expressions written in config. They are Ruby's: lookaround,
//! `\h`, `\A`, `^` at every line.

use onig::{Regex, RegexOptions, Syntax};
use std::cell::Cell;
use std::sync::OnceLock;

/// In Ruby `\w`, `\d` and `\s` are ASCII, and `[[:alpha:]]` is not. These are
/// Oniguruma's WORD_IS_ASCII, DIGIT_IS_ASCII and SPACE_IS_ASCII, which the crate
/// does not name. They also change `[[:word:]]` and `\b`, so see `unicode`.
const ASCII_CLASSES: RegexOptions = RegexOptions::from_bits_retain(0x10000 | 0x20000 | 0x40000);

/// The byte range of a group, if it matched.
pub(crate) type Group = Option<(usize, usize)>;

/// A match took more backtracking than the limit. Ruby has none, so the answer
/// is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GaveUp;

/// What Ruby has in the classes that `ASCII_CLASSES` changes, and in the one
/// where Oniguruma counts all symbols.
const CLASSES: [(&str, &str); 4] = [
    ("word", r"[:alpha:]\p{M}\p{Nd}\p{Pc}"),
    ("digit", r"\p{Nd}"),
    ("space", r"[:blank:]\n\v\f\r\x{85}\x{2028}\x{2029}"),
    ("punct", r"\p{P}$+<=>\^`|~"),
];

/// One of these at the start of `text`, as `[:^word:]` or `\p{Word}`: its
/// length, and a set that is the same.
fn named_class(text: &str) -> Option<(usize, String)> {
    let (rest, end, negated) = match text.get(..3)? {
        r"\p{" => (&text[3..], "}", false),
        r"\P{" => (&text[3..], "}", true),
        _ => (text.strip_prefix("[:")?, ":]", false),
    };
    let name = &rest[..rest.find(end)?];
    let (bare, negated) = match name.strip_prefix('^') {
        Some(bare) => (bare, !negated),
        None => (name, negated),
    };
    let known = |(class, _): &&(&str, &str)| class.eq_ignore_ascii_case(bare);
    let (_, same) = CLASSES.iter().find(known)?;
    let length = text.len() - rest.len() + name.len() + end.len();
    let not = if negated { "^" } else { "" };
    Some((length, format!("[{not}{same}]")))
}

/// The same regexp with everything spelled out that differs from Ruby beyond
/// ASCII: named classes and word boundaries. `None` if it has none.
fn unicode(source: &str) -> Option<String> {
    // To `\b`, but not to `[[:word:]]`, Ruby counts `²³¹¼½¾` as letters.
    let word = format!(
        r"[{}\x{{b2}}\x{{b3}}\x{{b9}}\x{{bc}}-\x{{be}}]",
        CLASSES[0].1
    );
    let boundary = |before: bool| {
        let (same, other) = if before { ("=", "!") } else { ("!", "=") };
        format!("(?:(?<={word})(?{other}{word})|(?<!{word})(?{same}{word}))")
    };
    let mut text = String::new();
    let mut rest = source;
    let mut depth = 0;
    let mut differs = false;
    while let Some(c) = rest.chars().next() {
        // In brackets `\b` is a backspace.
        let same = match rest.get(..2) {
            Some(r"\b") if depth == 0 => Some((2, boundary(true))),
            Some(r"\B") if depth == 0 => Some((2, boundary(false))),
            _ => named_class(rest),
        };
        let mut taken = c.len_utf8();
        if let Some((length, same)) = same {
            differs = true;
            text.push_str(&same);
            taken = length;
        } else {
            match c {
                '\\' => taken += rest[1..].chars().next().map_or(0, char::len_utf8),
                '[' => depth += 1,
                ']' if depth > 0 => depth -= 1,
                _ => {}
            }
            text.push_str(&rest[..taken]);
        }
        rest = &rest[taken..];
    }
    differs.then_some(text)
}

thread_local! {
    static GAVE_UP: Cell<bool> = const { Cell::new(false) };
}

/// Whether any match on this thread gave up since this was last asked. For those
/// who can't see the matches themselves, as in a node pattern.
pub(crate) fn take_gave_up() -> bool {
    GAVE_UP.replace(false)
}

/// Ruby's `Regexp#to_s` for a literal: `/foo/i` is `(?i-mx:foo)`.
pub(crate) fn regexp_to_s(literal: &str) -> String {
    let (source, flags) = split_literal(literal).unwrap_or((literal, ""));
    let (on, off): (Vec<char>, Vec<char>) = "mix".chars().partition(|flag| flags.contains(*flag));
    let (on, off): (String, String) = (on.iter().collect(), off.iter().collect());
    let minus = if off.is_empty() { "" } else { "-" };
    format!("(?{on}{minus}{off}:{source})")
}

/// A Ruby regular expression, run by Oniguruma, which Ruby's own engine is a
/// fork of. Its backtracking limit counts the steps of one match, so a result
/// never depends on load or on what else ran.
pub struct RubyRegex {
    regex: Regex,
    /// For text that isn't ASCII, if that makes a difference.
    unicode: Option<(String, RegexOptions, OnceLock<Option<Regex>>)>,
}

impl RubyRegex {
    /// Ruby's `Regexp.new(source)`.
    pub fn new(source: &str) -> Result<Self, String> {
        Self::with_options(source, RegexOptions::REGEX_OPTION_NONE)
    }

    /// Ruby's `Regexp.escape`: a pattern for just this text.
    pub fn escape(text: &str) -> String {
        let mut pattern = String::with_capacity(text.len());
        for c in text.chars() {
            let (is_special, c) = match c {
                '\n' => (true, 'n'),
                '\t' => (true, 't'),
                '\r' => (true, 'r'),
                '\x0c' => (true, 'f'),
                '\x0b' => (true, 'v'),
                _ => (" #$()*+-.?[\\]^{|}".contains(c), c),
            };
            if is_special {
                pattern.push('\\');
            }
            pattern.push(c);
        }
        pattern
    }

    /// A literal as written, `/foo/i`.
    pub fn from_literal(literal: &str) -> Result<Self, String> {
        let (source, flags) = split_literal(literal).ok_or("not a regexp literal")?;
        Self::with_flags(source, flags)
    }

    /// What follows the literal's last slash is `flags`. Unknown ones don't count.
    pub(crate) fn with_flags(source: &str, flags: &str) -> Result<Self, String> {
        let mut options = RegexOptions::REGEX_OPTION_NONE;
        for flag in flags.chars() {
            options |= match flag {
                'i' => RegexOptions::REGEX_OPTION_IGNORECASE,
                'x' => RegexOptions::REGEX_OPTION_EXTEND,
                'm' => RegexOptions::REGEX_OPTION_MULTILINE,
                _ => RegexOptions::REGEX_OPTION_NONE,
            };
        }
        Self::with_options(source, options)
    }

    fn with_options(source: &str, options: RegexOptions) -> Result<Self, String> {
        let options = options | ASCII_CLASSES;
        let regex = Regex::with_options(source, options, Syntax::ruby())
            .map_err(|e| format!("{}: /{source}/", e.description()))?;
        let unicode = unicode(source).map(|source| (source, options, OnceLock::new()));
        Ok(Self { regex, unicode })
    }

    /// Its named groups with their numbers.
    pub(crate) fn names(&self) -> Vec<(String, usize)> {
        let mut names = Vec::new();
        self.regex.foreach_name(|name, groups| {
            names.extend(
                groups
                    .iter()
                    .map(|group| (name.to_owned(), *group as usize)),
            );
            true
        });
        names
    }

    /// Whether it matches anywhere in `text`. A match that exceeds the
    /// backtracking limit counts as no match.
    pub fn is_match(&self, text: &str) -> bool {
        self.try_is_match(text).unwrap_or(false)
    }

    pub(crate) fn try_is_match(&self, text: &str) -> Result<bool, GaveUp> {
        self.search(text, 0, None)
    }

    fn search(
        &self,
        text: &str,
        from: usize,
        region: Option<&mut onig::Region>,
    ) -> Result<bool, GaveUp> {
        let regex = match &self.unicode {
            Some((source, options, regex)) if !text.is_ascii() => {
                let compile = || Regex::with_options(source, *options, Syntax::ruby()).ok();
                let Some(regex) = regex.get_or_init(compile) else {
                    GAVE_UP.set(true);
                    return Err(GaveUp);
                };
                regex
            }
            _ => &self.regex,
        };
        let found = regex.search_with_param(
            text,
            from,
            text.len(),
            onig::SearchOptions::SEARCH_OPTION_NONE,
            region,
            onig::MatchParam::default(),
        );
        match found {
            Ok(found) => Ok(found.is_some()),
            Err(_) => {
                GAVE_UP.set(true);
                Err(GaveUp)
            }
        }
    }

    /// The byte range of the first match.
    pub fn find(&self, text: &str) -> Option<(usize, usize)> {
        self.find_from(text, 0)
    }

    /// The same for matches that start at `from` or later.
    pub fn find_from(&self, text: &str, from: usize) -> Option<(usize, usize)> {
        self.captures_from(text, from)?[0]
    }

    /// The byte ranges of the first match and its groups.
    pub fn captures(&self, text: &str) -> Option<Vec<Option<(usize, usize)>>> {
        self.captures_from(text, 0)
    }

    /// The same for matches that start at `from` or later.
    pub fn captures_from(&self, text: &str, from: usize) -> Option<Vec<Option<(usize, usize)>>> {
        self.try_captures_from(text, from).unwrap_or(None)
    }

    /// The byte ranges of the first match from `from` on, and of its groups.
    pub(crate) fn try_captures_from(
        &self,
        text: &str,
        from: usize,
    ) -> Result<Option<Vec<Group>>, GaveUp> {
        let mut region = onig::Region::new();
        let found = self.search(text, from, Some(&mut region))?;
        let groups = 0..region.len();
        Ok(found.then(|| groups.map(|group| region.pos(group)).collect()))
    }
}

impl std::fmt::Debug for RubyRegex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RubyRegex")
    }
}

/// `/source/flags` into its parts.
pub(crate) fn split_literal(literal: &str) -> Option<(&str, &str)> {
    let rest = literal.strip_prefix('/')?;
    let end = rest.rfind('/')?;
    Some((&rest[..end], &rest[end + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_ruby() {
        assert!(!RubyRegex::new(r"\w|\d").unwrap().is_match("é١"));
        assert!(RubyRegex::new(r"^[[:alpha:]]$|x").unwrap().is_match("é"));
        let re = |s| RubyRegex::new(s).unwrap();
        assert!(re(r"(?<!foo)bar").is_match("a bar"));
        assert!(!re(r"(?<!foo)bar").is_match("foobar"));
        assert!(re(r"\A\h+\z").is_match("dead42"));
        assert!(re(r"^b$").is_match("a\nb\nc"));
        assert!(!re(r"\Ab").is_match("a\nb"));
        assert!(re(r"(?<x>a)\k<x>").is_match("aa"));
        assert!(
            RubyRegex::from_literal("/FOO.bar/im")
                .unwrap()
                .is_match("foo\nBAR")
        );
        assert!(RubyRegex::new("(").is_err());
    }

    /// Same answer every time, and it comes back.
    #[test]
    fn runaway_backtracking_is_bounded_and_repeatable() {
        let re = RubyRegex::new(r"^(a|a?)+\1?b$").unwrap();
        let text = "a".repeat(40);
        let first = re.is_match(&text);
        assert_eq!(re.is_match(&text), first);
        assert!(re.is_match("aab"));

        let re = RubyRegex::new(r"^(a|aa)+$").unwrap();
        let text = text + "!";
        take_gave_up();
        assert_eq!(re.try_is_match("aa"), Ok(true));
        assert!(!take_gave_up());
        assert_eq!(re.try_is_match(&text), Err(GaveUp));
        assert_eq!(re.try_captures_from(&text, 0), Err(GaveUp));
        assert!(!re.is_match(&text) && take_gave_up() && !take_gave_up());
    }

    /// Ruby's answers, recorded by `tests/config/regexp.rb`.
    #[test]
    fn classes_and_boundaries_are_those_of_ruby() {
        let texts = ["xé", "é x", "é\u{8}", "b é", "x", "日本 1"];
        let others = [
            0x661, 0x1680, 0x2028, 0x203f, 0x3000, 0x3042, 0xff10, 0xff44,
        ];
        let all = || (0..=0x300).chain(others).filter_map(char::from_u32);
        for line in include_str!("../../tests/config/regexp.tsv").lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            let regex = RubyRegex::new(fields[0]).unwrap();
            let mut expected = Vec::new();
            for range in fields[1].split_whitespace() {
                let (from, to) = range.split_once('-').unwrap_or((range, range));
                let [from, to] = [from, to].map(|code| u32::from_str_radix(code, 16).unwrap());
                expected.extend((from..=to).filter_map(char::from_u32));
            }
            let found = all().filter(|c| regex.is_match(&c.to_string()));
            let found: Vec<char> = found.collect();
            let differ = all().filter(|c| found.contains(c) != expected.contains(c));
            assert_eq!(differ.collect::<String>(), "", "{}", fields[0]);
            let places = texts.map(|text| match regex.find(text) {
                Some((at, _)) => at.to_string(),
                None => "-".to_owned(),
            });
            assert_eq!(places.join(" "), fields[2], "{}", fields[0]);
        }
    }
}
