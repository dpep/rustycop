//! RuboCop's `AnnotationComment`: `# TODO: ...`.

use crate::plugin::{ConfigError, CopConfig, RubyRegex, Value};

pub struct Annotations {
    pattern: RubyRegex,
    /// In lower case.
    keywords: Vec<String>,
}

impl Annotations {
    /// With the `Keywords` of `Style/CommentAnnotation`.
    ///
    /// # Errors
    /// Unless that is a list of strings.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        let config = config.for_cop("Style/CommentAnnotation");
        let keywords = config.get("Keywords").and_then(Value::as_list);
        let keywords = keywords.ok_or_else(|| ConfigError("Keywords is not a list".into()))?;
        let keywords = keywords.iter().map(|keyword| keyword.as_str());
        let keywords: Option<Vec<&str>> = keywords.collect();
        let mut keywords =
            keywords.ok_or_else(|| ConfigError("Keywords has more than strings".into()))?;
        keywords.sort_by_key(|keyword| std::cmp::Reverse(keyword.chars().count()));
        let escaped: Vec<String> = keywords
            .iter()
            .map(|keyword| RubyRegex::escape(keyword))
            .collect();
        // `Regexp.union` of nothing matches nothing.
        let any = match escaped.is_empty() {
            true => "(?!)".into(),
            false => escaped.join("|"),
        };
        let pattern = format!(r"/^(# ?)(\b(?i-mx:{any})\b)(\s*:)?(\s+)?(\S+)?/i");
        Ok(Self {
            pattern: RubyRegex::from_literal(&pattern).map_err(ConfigError)?,
            keywords: keywords.into_iter().map(str::to_lowercase).collect(),
        })
    }

    /// The margin, the keyword, the colon, the space and the note in an annotation, which is
    /// `None` for other comments: `annotation?`.
    pub fn parts(&self, text: &str) -> Option<[Option<(usize, usize)>; 5]> {
        if !self.may_match(text) {
            return None;
        }
        let groups = self.pattern.captures(text)?;
        let parts: [_; 5] = groups.get(1..6)?.try_into().ok()?;
        let [_, keyword, colon, space, note] = parts;
        let (start, end) = keyword?;
        let is_just_a_word = is_capitalized(&text[start..end]) && colon.is_none() && note.is_some();
        (colon.or(space).is_some() && !is_just_a_word).then_some(parts)
    }

    /// Cheaper than the pattern, and true for all that it matches.
    fn may_match(&self, text: &str) -> bool {
        let Some(rest) = text.strip_prefix('#') else {
            return true;
        };
        let rest = rest.strip_prefix(' ').unwrap_or(rest).as_bytes();
        let starts = |keyword: &String| {
            let start = rest.get(..keyword.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(keyword.as_bytes()))
        };
        !text.is_ascii() || self.keywords.iter().any(starts)
    }
}

/// `keyword == keyword.capitalize`
fn is_capitalized(keyword: &str) -> bool {
    let mut chars = keyword.chars();
    let Some(first) = chars.next() else {
        return true;
    };
    let rest = chars.as_str();
    first.to_uppercase().eq([first]) && rest.to_lowercase() == rest
}
