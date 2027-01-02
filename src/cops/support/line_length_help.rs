//! What `Layout/LineLength` accepts: RuboCop's `LineLengthHelp`. Lengths are in
//! characters, with a tab as wide as a level of indentation.

use super::alignment::Alignment;
use super::allowed_pattern::AllowedPatterns;
use super::util::is_space;
use crate::plugin::{ConfigError, CopConfig, Cx, RubyRegex, Value, WrittenDirective};
use std::sync::{LazyLock, OnceLock};

pub struct LineLength {
    /// `Max`. `None` when the cop is off, and lines may have any length.
    pub max: Option<i64>,
    tab_width: i64,
    allowed: AllowedPatterns,
    pub allows_directives: bool,
    pub allows_uris: bool,
    pub allows_qualified_names: bool,
    pub allows_rbs_annotations: bool,
    /// `None` for any.
    schemes: Option<Vec<String>>,
    uris: OnceLock<Option<RubyRegex>>,
}

/// What may run over the end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unbreakable {
    Uri,
    QualifiedName,
}

/// `max_line_length`: none if that cop is off.
///
/// # Errors
/// If `Max` is not a number.
pub fn max_line_length(config: &CopConfig) -> Result<Option<i64>, ConfigError> {
    let is_enabled = config.is_enabled("Layout/LineLength");
    let max = || config.for_cop("Layout/LineLength").limit_or("Max", 120);
    is_enabled.then(max).transpose()
}

impl LineLength {
    /// # Errors
    /// On an invalid `Max` or `AllowedPatterns`.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        let options = config.for_cop("Layout/LineLength");
        let max = options.limit_or("Max", 120)?;
        let style = config.for_cop("Layout/IndentationStyle");
        let tab_width = style.get("IndentationWidth").and_then(Value::as_int);
        let old_name = options.get("IgnoreCopDirectives").and_then(Value::as_bool);
        let schemes = options.get("URISchemes").and_then(Value::as_list);
        let names = |list: &[Value]| {
            let names = list.iter().filter_map(Value::as_str);
            names.map(str::to_owned).collect()
        };
        Ok(Self {
            max: config.is_enabled("Layout/LineLength").then_some(max),
            tab_width: tab_width.unwrap_or(Alignment::new(config).width),
            allowed: AllowedPatterns::new(&options)?,
            allows_directives: old_name.unwrap_or_else(|| options.is_on("AllowCopDirectives")),
            allows_uris: options.is_on("AllowURI"),
            allows_qualified_names: options.is_on("AllowQualifiedName"),
            allows_rbs_annotations: options.is_on("AllowRBSInlineAnnotation"),
            schemes: schemes.map(names),
            uris: OnceLock::new(),
        })
    }

    /// `line_length`
    pub fn of(&self, line: &str) -> i64 {
        line.chars().count() as i64 + self.extra_width(line)
    }

    /// `indentation_difference`: what the tabs at the start add.
    pub fn extra_width(&self, line: &str) -> i64 {
        let code = line.trim_start_matches('\t');
        let tabs = if code.is_empty() {
            0
        } else {
            line.len() - code.len()
        };
        tabs as i64 * (self.tab_width - 1)
    }

    /// `matches_allowed_pattern?`
    pub fn matches_allowed_pattern(&self, line: &str) -> bool {
        self.allowed.allow(line)
    }

    /// `acceptable_line_length?`, for a 1-based line: it isn't too long, or has an
    /// excuse. Code a fix would write has to fit in `max`.
    pub fn is_acceptable(&self, cx: &Cx<'_>, line: u32) -> bool {
        let text = cx.line_text(line);
        let Some(max) = self.max.filter(|&max| self.of(text) > max) else {
            return true;
        };
        if cx.is_disabled_at("Layout/LineLength", line) || self.allowed.allow(text) {
            return true;
        }
        if self.allows_directives
            && let Some(code) = code_before_directive(cx, line)
        {
            return code.chars().count() as i64 <= max;
        }
        self.allows_uris && self.ends_with(Unbreakable::Uri, text)
    }

    /// The line goes too far only because of what ends it.
    pub fn ends_with(&self, what: Unbreakable, line: &str) -> bool {
        let range = self.excessive_range(what, line);
        let is_allowed =
            |(start, end)| self.max.is_some_and(|max| start < max) && end == self.of(line);
        range.is_some_and(is_allowed)
    }

    /// `find_excessive_range`: the columns of the last one on the line, with the
    /// rest of its word, if it ends past the maximum.
    pub fn excessive_range(&self, what: Unbreakable, line: &str) -> Option<(i64, i64)> {
        let max = self.max?;
        let (start, end) = self.last_match(what, line)?;
        let end = end_of_word(line, end);
        let column = |at: usize| self.extra_width(line) + line[..at].chars().count() as i64;
        let range = (column(start), column(end));
        (range.0 >= max || range.1 >= max).then_some(range)
    }

    fn last_match(&self, what: Unbreakable, line: &str) -> Option<(usize, usize)> {
        static QUALIFIED_NAME: LazyLock<RubyRegex> = LazyLock::new(|| {
            RubyRegex::new(r"\b(?:[A-Z][A-Za-z0-9_]*::)+[A-Za-z_][A-Za-z0-9_]*\b")
                .expect("the pattern is fixed")
        });
        // Most lines have neither, and a regexp takes long to say so.
        let has_scheme = |name: &String| {
            let mut colons = line.match_indices(':');
            colons.any(|(at, _)| line[..at].ends_with(name.as_str()))
        };
        let may_match = match (what, &self.schemes) {
            (Unbreakable::QualifiedName, _) => line.contains("::"),
            (Unbreakable::Uri, None) => line.contains(':'),
            (Unbreakable::Uri, Some(schemes)) => schemes.iter().any(has_scheme),
        };
        if !may_match {
            return None;
        }
        let regex = match what {
            Unbreakable::Uri => self
                .uris
                .get_or_init(|| uris(self.schemes.as_deref()))
                .as_ref()?,
            Unbreakable::QualifiedName => &QUALIFIED_NAME,
        };
        let mut last = None;
        let mut from = 0;
        while let Some(found) = regex.find_from(line, from) {
            if what == Unbreakable::QualifiedName || is_valid_uri(&line[found.0..found.1]) {
                last = Some(found);
            }
            from = found.1;
        }
        last
    }
}

/// `line_length_without_directive`, as text. `None` without a directive.
pub fn code_before_directive<'a>(cx: &Cx<'a>, line: u32) -> Option<&'a str> {
    cx.directive(cx.comment_on_line(line)?)?;
    // A string in the line may have the first one, and another line of `=begin` the only one.
    let text = cx.line_text(line);
    let first = WrittenDirective::each(text).next();
    let before = first.map_or(text, |first| &text[..first.at.0]);
    Some(before.trim_end_matches(is_space))
}

/// To the end of a `{<uri> title}`, and of what follows without a space, such as
/// a closing quote.
fn end_of_word(line: &str, mut end: usize) -> usize {
    if line.ends_with('}')
        && line.contains('{')
        && let Some(last) = line[end..].rfind('}')
    {
        end += last + 1;
    }
    let rest = &line[end..];
    end + rest.find(is_space).unwrap_or(rest.len())
}

/// URIs as RFC 2396 has them, which is what `make_regexp` of Ruby's `uri` finds.
/// Every scheme starts with a letter, and ends in `:`.
fn uris(schemes: Option<&[String]>) -> Option<RubyRegex> {
    let scheme = match schemes {
        Some(names) => names
            .iter()
            .map(|name| escape(name))
            .collect::<Vec<_>>()
            .join("|"),
        None => r"[A-Za-z][A-Za-z\d+.\-]*".to_owned(),
    };
    let unreserved = r"A-Za-z\d\-_.!~*'()";
    let any = format!(r"(?:[{unreserved};/?:@&=+$,\[\]]|%\h\h)*");
    let opaque = format!(r"(?:[{unreserved};?:@&=+$,]|%\h\h){any}");
    let user = format!(r"(?:[{unreserved};:&=+$,]|%\h\h)*@");
    let host = r"(?:(?:[A-Za-z\d\-.]|%\h\h)+|\[[\h:.]+\])(?::\d*)?";
    let path = format!(r"/(?:[{unreserved}:@&=+$,;/]|%\h\h)*");
    let hierarchical = format!(r"(?://(?:{user})?(?:{host})?|(?!//))(?:{path})?(?:\?{any})?");
    RubyRegex::new(&format!(
        "(?:{scheme}):(?:{opaque}|{hierarchical})(?:#{any})?"
    ))
    .ok()
}

/// Ruby then parses it as RFC 3986 says, which has brackets in fewer places, and some
/// schemes need a path.
fn is_valid_uri(uri: &str) -> bool {
    let (scheme, rest) = uri.split_once(':').unwrap_or((uri, ""));
    let needs_path = ["ftp", "ldap", "ldaps"];
    let needs_path = needs_path
        .iter()
        .any(|known| scheme.eq_ignore_ascii_case(known));
    if needs_path && !rest.starts_with('/') {
        return false;
    }
    let (uri, fragment) = uri.split_once('#').unwrap_or((uri, ""));
    let (before_query, _) = uri.split_once('?').unwrap_or((uri, ""));
    let has_brackets = |part: &str| part.contains(['[', ']']);
    let has_host = before_query.contains("://");
    !has_brackets(fragment) && (has_host || !has_brackets(before_query))
}

fn escape(name: &str) -> String {
    let escape = |c: char| {
        if c.is_ascii_alphanumeric() {
            c.to_string()
        } else {
            format!("\\{c}")
        }
    };
    name.chars().map(escape).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::Map;

    /// Recorded from RuboCop 1.93.0 on Ruby 3.4.
    #[test]
    fn a_line_may_end_in_a_uri_or_a_name() {
        let schemes = ["http", "https", "LDAP"].map(|scheme| Value::Str(scheme.into()));
        let options = [
            ("Enabled", Value::Bool(true)),
            ("Max", Value::Int(20)),
            ("URISchemes", Value::List(schemes.into())),
        ];
        let sections = [(
            "Layout/LineLength",
            Value::Map(options.into_iter().collect()),
        )];
        let config = CopConfig::from_sections("Layout/LineLength", Map::from_iter(sections));
        let lengths = LineLength::new(&config).unwrap();

        use Unbreakable::{QualifiedName, Uri};
        for (what, line, expected) in [
            (Uri, "# see http://example.com/a/long/path", Some((6, 36))),
            (Uri, "# see http://example.com/a and more", Some((6, 26))),
            (Uri, "\t\t# http://example.com/abcdefg", Some((6, 32))),
            (Uri, "x = 'http://example.com/a[0]/b'", Some((5, 31))),
            (Uri, "# {http://example.com/a title here}", Some((3, 35))),
            (Uri, "# Http://example.com/aaaaaaaaaaaa", None),
            (Uri, "# http://example.com/a?b[]=1#c", Some((2, 30))),
            (Uri, "# http://example.com/a#b[1]cccccc", None),
            (Uri, "# http:[a]bbbbbbbbbbbbbbbbbbbbb", Some((2, 31))),
            (Uri, "# http://[::1]:80/abcdefghijk", Some((2, 29))),
            (Uri, "# é http://foo_bar.com/é/aaaaa", Some((4, 30))),
            (
                Uri,
                "http://example.com:1/x;y=1 https://b.example.com",
                Some((27, 48)),
            ),
            (Uri, "# http:", None),
            (Uri, "aaaaaaaaaaa = LDAP::DEFAULT_KEY", None),
            (QualifiedName, "# see Foo::Bar::Baz::Quux", Some((6, 25))),
            (QualifiedName, "Foo::bar::Baz aaaaaaaaaaaa", None),
            (
                QualifiedName,
                "aaaaaaaaaaaaaaa Foo::Bar#baz, x",
                Some((16, 29)),
            ),
        ] {
            assert_eq!(lengths.excessive_range(what, line), expected, "{line}");
        }
    }
}
