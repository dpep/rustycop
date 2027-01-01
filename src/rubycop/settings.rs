//! The config, as a cop's Ruby code sees it.

use super::ir::Section;
use super::regex::Regex;
use super::value::Const;
use crate::config::{Config, CopConfig, Map, Value, split_literal};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Settings {
    /// By their place in `Program::sections`.
    pub(super) values: Box<[Const]>,
    /// `None` while constants are worked out.
    config: Option<Arc<Config>>,
}

impl Settings {
    pub(super) fn new(sections: &[Section], config: &CopConfig) -> Self {
        Self {
            values: sections
                .iter()
                .map(|section| one(section, config))
                .collect(),
            config: Some(config.whole().clone()),
        }
    }

    /// `None` while constants are worked out.
    pub(super) fn target_ruby(&self) -> Option<f64> {
        let (major, minor) = self.config.as_ref()?.target_ruby();
        format!("{major}.{minor}").parse().ok()
    }

    /// RuboCop's `config.file_to_exclude?`, for a whole path.
    pub(super) fn excludes(&self, path: &str) -> bool {
        self.config
            .as_ref()
            .is_some_and(|config| config.excludes_file(path))
    }
}

fn one(section: &Section, config: &CopConfig) -> Const {
    let (major, minor) = config.target_ruby();
    let all = config.whole();
    match section {
        Section::Own => hash(config.options()),
        Section::Cop(name) => hash(&all.for_cop(name)),
        Section::Raw(name) => all.section(name).map_or(Const::Nil, hash),
        Section::Default(name) => all.default_section(name).map_or(Const::Nil, hash),
        Section::IsEnabled(name) => Const::Bool(config.is_enabled(name)),
        Section::Enabled(name) => match config.is_enabled(name) {
            true => hash(&all.for_cop(name)),
            false => Const::Hash(Box::default()),
        },
        Section::TargetRuby => format!("{major}.{minor}")
            .parse()
            .map_or(Const::Opaque("the target Ruby"), Const::Float),
        Section::TargetRails => Const::Float(config.target_rails()),
    }
}

fn hash(map: &Map) -> Const {
    let key = |key: &str, value: &Value| {
        // All of these may have been something else than a string.
        let is_word = key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && !matches!(
                &*key.to_ascii_lowercase(),
                "true" | "false" | "null" | "nil"
            );
        // The config has symbols like this. A string in quotes that looks the same won't
        // have a symbol for its value.
        let symbol = key.strip_prefix(':').filter(|name| !name.is_empty());
        if let (Some(name), Value::Symbol(_)) = (symbol, value) {
            return Some(Const::Sym(name.into()));
        }
        is_word.then(|| Const::Str(key.into()))
    };
    let pairs = map
        .iter()
        .map(|(name, value)| Some((key(name, value)?, of(value))));
    pairs
        .collect::<Option<_>>()
        .map_or(Const::Opaque("settings with unusual names"), Const::Hash)
}

fn of(value: &Value) -> Const {
    match value {
        Value::Null => Const::Nil,
        Value::Bool(value) => Const::Bool(*value),
        Value::Int(value) => Const::Int(*value),
        Value::Float(value) => Const::Float(*value),
        Value::Str(text) => Const::Str((&**text).into()),
        Value::Symbol(name) => Const::Sym((&**name).into()),
        Value::Regexp(literal) => split_literal(literal)
            .and_then(|(source, flags)| Regex::new(source, flags).ok())
            .map_or(Const::Opaque("a regexp in the config"), |regex| {
                Const::Regex(Box::new(regex))
            }),
        Value::List(values) => Const::Array(values.iter().map(of).collect()),
        Value::Map(map) => hash(map),
    }
}
