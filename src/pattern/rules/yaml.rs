//! A rule file's values together with where each was written.

use crate::config::{Map, Value, yaml};
use libyaml_safer::{EventData, Mark, Parser, ScalarStyle};

/// A place in a rule file: line and column, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    pub(super) line: u32,
    pub(super) column: u32,
}

/// Where a value starts, and those in it.
#[derive(Clone, Debug)]
struct Written {
    at: Place,
    style: ScalarStyle,
    items: Items,
}

#[derive(Clone, Debug)]
enum Items {
    None,
    List(Vec<Written>),
    /// Keys as written.
    Map(Vec<(String, Place, Written)>),
}

pub(super) struct Document {
    text: String,
    root: Value,
    written: Written,
    /// Key, and the places it is at.
    pub(super) duplicates: Vec<(String, Place)>,
}

/// A value of a document.
#[derive(Clone, Copy)]
pub(super) struct Yaml<'d> {
    document: &'d Document,
    pub(super) value: &'d Value,
    written: &'d Written,
}

impl Document {
    /// The first document of `text`.
    pub(super) fn parse(text: &str) -> Result<Self, (Place, String)> {
        let written = places(text)?;
        let start = Place { line: 1, column: 1 };
        let parsed = yaml::parse(text).map_err(|message| (start, message))?;
        let duplicates = parsed.duplicates.into_iter();
        Ok(Self {
            text: text.to_owned(),
            root: parsed.root,
            written,
            duplicates: duplicates
                .map(|(key, _, line)| {
                    let line = line as u32;
                    (key, Place { line, column: 1 })
                })
                .collect(),
        })
    }

    pub(super) fn root(&self) -> Yaml<'_> {
        Yaml {
            document: self,
            value: &self.root,
            written: &self.written,
        }
    }
}

impl<'d> Yaml<'d> {
    pub(super) fn place(self) -> Place {
        self.written.at
    }

    fn inside(self, value: &'d Value, written: Option<&'d Written>) -> Self {
        Self {
            document: self.document,
            value,
            // What an alias or `<<` brings in is placed where that is.
            written: written.unwrap_or(self.written),
        }
    }

    /// The keys of a mapping, with where each is.
    pub(super) fn entries(self) -> impl Iterator<Item = (&'d str, Place, Yaml<'d>)> {
        let map: Option<&'d Map> = self.value.as_map();
        map.into_iter()
            .flat_map(Map::iter)
            .map(move |(key, value)| {
                let written = match &self.written.items {
                    Items::Map(entries) => entries.iter().rfind(|(known, ..)| known == key),
                    _ => None,
                };
                let place = written.map_or(self.place(), |(_, place, _)| *place);
                let value = self.inside(value, written.map(|(.., written)| written));
                (key, place, value)
            })
    }

    pub(super) fn get(self, key: &str) -> Option<Yaml<'d>> {
        let mut entries = self.entries();
        entries
            .find(|(known, ..)| *known == key)
            .map(|(.., value)| value)
    }

    /// The items of a list, or else the value itself.
    pub(super) fn items(self) -> Vec<Yaml<'d>> {
        let Some(values) = self.value.as_list() else {
            return vec![self];
        };
        let written = |i: usize| match &self.written.items {
            Items::List(items) => items.get(i),
            _ => None,
        };
        let values = values.iter().enumerate();
        values
            .map(|(i, value)| self.inside(value, written(i)))
            .collect()
    }

    /// Where the character at `offset` of a text value is, or the value's start
    /// when folding or escapes make that hard to tell.
    pub(super) fn place_in(self, text: &str, offset: usize) -> Place {
        self.exact_place(text, offset).unwrap_or(self.place())
    }

    fn exact_place(self, text: &str, offset: usize) -> Option<Place> {
        let Place { line, column } = self.place();
        let before = &text[..offset];
        let line_of = |line: u32| self.document.text.lines().nth(line as usize - 1);
        let rest_of_line = text[offset..].lines().next().unwrap_or_default();
        let (line, before) = match self.written.style {
            ScalarStyle::Literal => {
                let start = before.rfind('\n').map_or(0, |newline| newline + 1);
                let line = line + 1 + before.matches('\n').count() as u32;
                let whole = text[start..].lines().next().unwrap_or_default();
                let indent = line_of(line)?.strip_suffix(whole)?;
                (line, format!("{indent}{}", &text[start..offset]))
            }
            ScalarStyle::Plain | ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => {
                let quote = usize::from(self.written.style != ScalarStyle::Plain);
                let start: String = (line_of(line)?.chars())
                    .take(column as usize - 1 + quote)
                    .collect();
                (line, start + before)
            }
            _ => return None,
        };
        // The line has to read as thought.
        let after = line_of(line)?.strip_prefix(&before)?;
        let column = before.chars().count() as u32 + 1;
        (after.starts_with(rest_of_line)).then_some(Place { line, column })
    }

    /// Whether ` #` ended an unquoted text early.
    pub(super) fn lost_a_comment(self) -> bool {
        let line = self
            .document
            .text
            .lines()
            .nth(self.place().line as usize - 1);
        self.written.style == ScalarStyle::Plain && line.is_some_and(|line| line.contains(" #"))
    }
}

fn places(text: &str) -> Result<Written, (Place, String)> {
    let mut input = text.as_bytes();
    let mut parser = Parser::new();
    parser.set_input_string(&mut input);
    let mut next = move || {
        let event = parser.parse();
        event
            .map(|event| (event.start_mark, event.data))
            .map_err(|err| {
                let mut message = err.problem().to_string();
                if message.contains("cannot start any token") {
                    message += "; quote text that starts with `` ` ``, `%` or `@`";
                }
                (place(&err.problem_mark().unwrap_or_default()), message)
            })
    };
    let mut first = None;
    loop {
        let (mark, event) = next()?;
        match event {
            EventData::StreamEnd => break,
            EventData::StreamStart { .. }
            | EventData::DocumentStart { .. }
            | EventData::DocumentEnd { .. } => {}
            event => {
                let (_, written) = written(&mark, event, &mut next)?;
                first.get_or_insert(written);
            }
        }
    }
    Ok(first.unwrap_or(Written {
        at: Place { line: 1, column: 1 },
        style: ScalarStyle::Any,
        items: Items::None,
    }))
}

fn place(mark: &Mark) -> Place {
    Place {
        line: mark.line as u32 + 1,
        column: mark.column as u32 + 1,
    }
}

type Next<'n> = &'n mut dyn FnMut() -> Result<(Mark, EventData), (Place, String)>;

/// A value's place, and its text if it is a scalar.
fn written(
    mark: &Mark,
    event: EventData,
    next: Next<'_>,
) -> Result<(String, Written), (Place, String)> {
    let mut text = String::new();
    let mut style = ScalarStyle::Any;
    let items = match event {
        EventData::Scalar {
            value,
            style: written,
            ..
        } => {
            text = value;
            style = written;
            Items::None
        }
        EventData::SequenceStart { .. } => {
            let mut items = Vec::new();
            loop {
                let (mark, event) = next()?;
                if event == EventData::SequenceEnd {
                    break Items::List(items);
                }
                items.push(written(&mark, event, next)?.1);
            }
        }
        EventData::MappingStart { .. } => {
            let mut entries = Vec::new();
            loop {
                let (key_mark, event) = next()?;
                if event == EventData::MappingEnd {
                    break Items::Map(entries);
                }
                let (key, _) = written(&key_mark, event, next)?;
                let (mark, event) = next()?;
                entries.push((key, place(&key_mark), written(&mark, event, next)?.1));
            }
        }
        _ => Items::None,
    };
    let at = place(mark);
    Ok((text, Written { at, style, items }))
}
