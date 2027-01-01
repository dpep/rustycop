//! Which settings would have allowed what a cop found, for todo files.
//!
//! RuboCop keeps this in one place for the whole run, and the result depends on
//! the order of the files. So a file's part is kept as what the cop noted there,
//! shortened as far as the result allows, and `Settings` goes through the files
//! in order.

use std::borrow::Cow;

type Text = Cow<'static, str>;

/// One cop's notes on one file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Allowed {
    /// The largest value of each limit that was exceeded.
    limits: Vec<(Text, i64)>,
    notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq)]
enum Note {
    /// No setting would do. Nothing that follows changes that.
    None,
    /// The code fits all of these styles, in the order RuboCop lists them. The
    /// name is empty where RuboCop has `nil`.
    Styles { option: Text, styles: Vec<Text> },
    /// An array in percent syntax or in brackets, and its size.
    Array { percent: bool, size: u32 },
    /// The style of a pair of empty braces, and whether it is the enforced one.
    EmptyBraces { used: Text, enforced: bool },
    /// Only RuboCop can tell.
    Unknown,
}

impl Allowed {
    pub(crate) fn is_empty(&self) -> bool {
        self.limits.is_empty() && self.notes.is_empty()
    }

    pub(crate) fn is_known(&self) -> bool {
        !self.notes.contains(&Note::Unknown)
    }

    pub(crate) fn limit(&mut self, option: impl Into<Text>, value: i64) {
        let option = option.into();
        match self.limits.iter_mut().find(|(known, _)| *known == option) {
            Some((_, largest)) => *largest = value.max(*largest),
            None => self.limits.push((option, value)),
        }
    }

    pub(crate) fn none(&mut self) {
        if self.is_known() {
            self.notes = vec![Note::None];
        }
    }

    pub(crate) fn unknown(&mut self) {
        self.notes = vec![Note::Unknown];
    }

    /// Whether more notes can't change anything.
    #[inline]
    fn is_settled(&self) -> bool {
        matches!(self.notes[..], [Note::None | Note::Unknown])
    }

    /// Whether the cop noted this very style, and no other, and so adds nothing.
    /// Cops say this of every piece of code in the right style. It compares
    /// addresses, so it may miss one that `styles` then finds.
    #[inline]
    pub(crate) fn is_just(&self, option: &str, style: &str) -> bool {
        match &self.notes[..] {
            [
                Note::Styles {
                    option: known,
                    styles,
                },
            ] => {
                std::ptr::eq(&**known, option)
                    && matches!(&styles[..], [known] if std::ptr::eq(&**known, style))
            }
            _ => false,
        }
    }

    pub(crate) fn styles<S: Into<Text> + AsRef<str>>(
        &mut self,
        option: impl Into<Text> + AsRef<str>,
        detected: impl Iterator<Item = S> + Clone,
    ) {
        if self.is_settled() {
            return;
        }
        for note in &mut self.notes {
            let Note::Styles {
                option: known,
                styles,
            } = note
            else {
                continue;
            };
            if known != option.as_ref() {
                return self.unknown();
            }
            styles.retain(|style| detected.clone().any(|new| style == new.as_ref()));
            if styles.is_empty() {
                self.none();
            }
            return;
        }
        let styles: Vec<Text> = detected.map(Into::into).collect();
        match styles.is_empty() {
            true => self.none(),
            false => self.notes.push(Note::Styles {
                option: option.into(),
                styles,
            }),
        }
    }

    pub(crate) fn array(&mut self, percent: bool, size: u32) {
        if self.is_settled() {
            return;
        }
        // All that matters of the arrays so far is the largest in brackets, the
        // smallest in percent syntax, and which syntaxes came since these changed.
        let (mut largest, mut smallest) = (None, None);
        let mut since = [false; 2];
        let mut adds = true;
        let known = self.notes.iter().filter_map(|note| match note {
            Note::Array { percent, size } => Some((*percent, *size)),
            _ => None,
        });
        for (percent, size) in known.chain([(percent, size)]) {
            let changes = match percent {
                true => smallest.is_none_or(|smallest| size < smallest),
                false => largest.is_none_or(|largest| size > largest),
            };
            adds = changes || !since[usize::from(percent)];
            if changes {
                *(if percent { &mut smallest } else { &mut largest }) = Some(size);
                since = [false; 2];
            }
            since[usize::from(percent)] = true;
        }
        if !adds {
            return;
        }
        self.notes.push(Note::Array { percent, size });
    }

    pub(crate) fn empty_braces(&mut self, used: impl Into<Text>, enforced: bool) {
        if self.is_settled() {
            return;
        }
        let note = Note::EmptyBraces {
            used: used.into(),
            enforced,
        };
        let is_braces = |note: &&Note| matches!(note, Note::EmptyBraces { .. });
        if self.notes.iter().rfind(is_braces) != Some(&note) {
            self.notes.push(note);
        }
    }

    /// Adds a note as `src/fallback/allowed.rb` writes it. `None` if it makes no
    /// sense.
    pub fn read(&mut self, fields: &[String]) -> Option<()> {
        let (kind, rest) = fields.split_first()?;
        match (kind.as_str(), rest) {
            ("limit", [option, value]) => self.limit(option.clone(), value.parse().ok()?),
            ("none", []) => self.none(),
            ("unknown", []) => self.unknown(),
            ("style", [option, styles @ ..]) => {
                self.styles(option.clone(), styles.iter().cloned());
            }
            ("array", [style, size]) => match style.as_str() {
                "percent" => self.array(true, size.parse().ok()?),
                "brackets" => self.array(false, size.parse().ok()?),
                _ => return None,
            },
            ("empty_braces", [used, enforced]) => {
                self.empty_braces(used.clone(), enforced.parse().ok()?);
            }
            _ => return None,
        }
        Some(())
    }

    /// Lines for `read`.
    pub fn lines(&self) -> Vec<Vec<String>> {
        let line = |fields: &[&str]| fields.iter().map(|field| field.to_string()).collect();
        let limits = self.limits.iter();
        let limits = limits.map(|(option, value)| line(&["limit", option, &value.to_string()]));
        let notes = self.notes.iter().map(|note| match note {
            Note::None => line(&["none"]),
            Note::Unknown => line(&["unknown"]),
            Note::Styles { option, styles } => {
                let mut fields: Vec<String> = line(&["style", option]);
                fields.extend(styles.iter().map(Text::to_string));
                fields
            }
            Note::Array { percent, size } => {
                let style = if *percent { "percent" } else { "brackets" };
                line(&["array", style, &size.to_string()])
            }
            Note::EmptyBraces { used, enforced } => {
                line(&["empty_braces", used, &enforced.to_string()])
            }
        });
        limits.chain(notes).collect()
    }
}

/// What a cop's notes on all files come to: RuboCop's `config_to_allow_offenses`
/// and its exclude limits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Options that allow everything, in RuboCop's order. None if `is_none`.
    pub options: Vec<(String, String)>,
    /// RuboCop has `Enabled: false` for this.
    pub is_none: bool,
    pub limits: Vec<(String, i64)>,
    styles: Option<Vec<Text>>,
    largest_brackets: u32,
}

impl Settings {
    /// Adds a file's notes. Files come in the order that RuboCop inspects them.
    pub fn add(&mut self, file: &Allowed) {
        for (option, value) in &file.limits {
            match self.limits.iter_mut().find(|(known, _)| known == option) {
                Some((_, largest)) => *largest = *value.max(largest),
                None => self.limits.push((option.to_string(), *value)),
            }
        }
        // RuboCop keeps the other extreme of `ArrayMinSize` for the whole run.
        let mut smallest_percent = u32::MAX;
        for note in &file.notes {
            if self.is_none {
                return;
            }
            match note {
                Note::None | Note::Unknown => self.nothing_will_do(),
                Note::Styles { option, styles } => self.detect(option, styles),
                Note::Array { percent, size } => {
                    match percent {
                        true => smallest_percent = smallest_percent.min(*size),
                        false => self.largest_brackets = self.largest_brackets.max(*size),
                    }
                    self.detect_array(*percent, smallest_percent);
                }
                Note::EmptyBraces { used, enforced } => {
                    const OPTION: &str = "EnforcedStyleForEmptyBraces";
                    let differs = self.get(OPTION).is_some_and(|known| known != used);
                    match enforced {
                        true if differs => self.nothing_will_do(),
                        true => {}
                        false => self.set(OPTION, used),
                    }
                }
            }
        }
    }

    /// Makes the limits options too. RuboCop takes them as a directory lists them,
    /// which is up to the disk. This is what macOS gives for the one core cop with
    /// two: `MaxOptionalParameters`, then `Max`.
    pub(crate) fn use_limits(&mut self) {
        let mut limits = self.limits.clone();
        limits.sort_by(|a, b| b.0.cmp(&a.0));
        for (option, value) in limits {
            self.set(&option, &value.to_string());
        }
    }

    fn nothing_will_do(&mut self) {
        self.options.clear();
        self.is_none = true;
    }

    /// `ConfigurableEnforcedStyle#style_detected`
    fn detect(&mut self, option: &str, detected: &[Text]) {
        let styles = match self.styles.take() {
            Some(mut styles) => {
                styles.retain(|style| detected.contains(style));
                styles
            }
            None => detected.to_vec(),
        };
        match styles.first() {
            Some(first) => self.set(option, first),
            None => self.nothing_will_do(),
        }
        self.styles = Some(styles);
    }

    /// `ArrayMinSize#array_style_detected`
    fn detect_array(&mut self, percent: bool, smallest_percent: u32) {
        let style = if percent { "percent" } else { "brackets" };
        match self.get("EnforcedStyle") {
            Some(known) if known == style => {}
            None => self.set("EnforcedStyle", style),
            Some(_) if smallest_percent <= self.largest_brackets => self.nothing_will_do(),
            Some(_) => {
                self.set("EnforcedStyle", "percent");
                self.set("MinSize", &(self.largest_brackets + 1).to_string());
            }
        }
    }

    fn get(&self, option: &str) -> Option<&str> {
        let set = self.options.iter().find(|(known, _)| known == option);
        set.map(|(_, value)| value.as_str())
    }

    fn set(&mut self, option: &str, value: &str) {
        match self.options.iter_mut().find(|(known, _)| known == option) {
            Some((_, known)) => value.clone_into(known),
            None => self.options.push((option.into(), value.into())),
        }
    }
}
