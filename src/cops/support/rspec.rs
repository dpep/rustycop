//! What a project calls the parts of its specs: rubocop-rspec's `RSpec::Language`, which is
//! `Language` in the config of `RSpec`.

use crate::plugin::{ConfigError, CopConfig, Kind, Map, Node, Value};

#[derive(Default)]
pub struct Language {
    pub example_groups: Words,
    pub examples: Words,
    pub shared_groups: Words,
}

/// The methods with one role. Each has the name of its kind in the config, as `Focused`.
#[derive(Default)]
pub struct Words(Vec<(String, &'static str)>);

impl Words {
    fn read(language: &Map, role: &str, kinds: &[&'static str]) -> Result<Self, ConfigError> {
        let section = language.get(role).and_then(Value::as_map);
        let mut words = Vec::new();
        for &kind in kinds {
            let list = section.and_then(|section| section.get(kind));
            words.extend(strings(list, role)?.map(|word| (word, kind)));
        }
        Ok(Self(words))
    }

    /// `all`.
    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(word, _)| word == name)
    }

    /// `regular`, `focused` and so on, by their names in the config.
    pub fn has_of(&self, kinds: &[&str], name: &str) -> bool {
        let mut words = self.0.iter();
        words.any(|(word, kind)| word == name && kinds.contains(kind))
    }

    pub fn of_kind(&self, kind: &str) -> impl Iterator<Item = &str> {
        let words = self.0.iter().filter(move |(_, known)| *known == kind);
        words.map(|(word, _)| word.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(word, _)| word.as_str())
    }
}

fn strings<'c>(
    list: Option<&'c Value>,
    role: &str,
) -> Result<impl Iterator<Item = String> + use<'c>, ConfigError> {
    let list = list.and_then(Value::as_list);
    let list = list.ok_or_else(|| ConfigError(format!("Language has no list of {role}")))?;
    Ok(list.iter().filter_map(Value::as_str).map(str::to_owned))
}

impl Language {
    /// # Errors
    /// When a list is missing, where the Ruby fails as well.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        // Every project with the gem has one.
        let Some(language) = config.get("Language") else {
            return Ok(Self::default());
        };
        let language = language
            .as_map()
            .ok_or_else(|| ConfigError("Language is not a map".into()))?;
        let words = |role, kinds: &[&'static str]| Words::read(language, role, kinds);
        Ok(Self {
            example_groups: words("ExampleGroups", &["Regular", "Skipped", "Focused"])?,
            examples: words("Examples", &["Regular", "Focused", "Skipped", "Pending"])?,
            shared_groups: words("SharedGroups", &["Examples", "Context"])?,
        })
    }
}

/// `(send #rspec? ...)`: a call on nothing or on `RSpec`.
pub fn is_on_rspec(call: Node<'_>) -> bool {
    let on_rspec = |receiver: Node<'_>| receiver.is_global_const("RSpec");
    call.kind() == Kind::Send && call.receiver().is_none_or(on_rspec)
}
