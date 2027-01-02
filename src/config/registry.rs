//! Every cop name RuboCop would know, including those only Ruby can run.

use super::similar::similar;
use indexmap::{IndexMap, IndexSet};

/// Name, whether it corrects, first and last Ruby it supports, in RuboCop's
/// registry order.
const CORE: &str = include_str!("data/cops.tsv");

/// `3.4` as `(3, 4)`.
pub(crate) type RubyVersion = (u8, u8);

pub(crate) fn ruby_version(text: &str) -> Option<RubyVersion> {
    let (major, minor) = text.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CopInfo {
    /// `None` if only running Ruby could tell.
    pub(crate) corrects: Option<bool>,
    pub(crate) min_ruby: Option<RubyVersion>,
    pub(crate) max_ruby: Option<RubyVersion>,
    /// The gem or Ruby file that defines it; `None` for RuboCop's own.
    pub(crate) origin: Option<String>,
}

impl CopInfo {
    pub(crate) fn supports(&self, ruby: RubyVersion) -> bool {
        self.min_ruby.is_none_or(|min| min <= ruby) && self.max_ruby.is_none_or(|max| ruby <= max)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Registry {
    cops: IndexMap<String, CopInfo>,
    departments: IndexSet<String>,
}

/// The part before the last slash.
pub(crate) fn department_of(cop: &str) -> Option<&str> {
    cop.rfind('/').map(|i| &cop[..i])
}

impl Registry {
    pub(crate) fn core() -> Self {
        let mut registry = Self {
            cops: IndexMap::with_capacity(1024),
            departments: IndexSet::new(),
        };
        for line in CORE.lines() {
            let mut fields = line.split('\t');
            let name = fields.next().unwrap_or_default();
            let info = CopInfo {
                corrects: fields.next().map(|f| f == "1"),
                min_ruby: fields.next().and_then(ruby_version),
                max_ruby: fields.next().and_then(ruby_version),
                origin: None,
            };
            registry.add(name, info);
        }
        registry
    }

    /// The registry of a RuboCop with these cops. What is known of those that
    /// are here already stays.
    pub(crate) fn with_names<'n>(&self, names: impl Iterator<Item = &'n str>) -> Self {
        let mut registry = Self {
            cops: IndexMap::with_capacity(1024),
            departments: IndexSet::new(),
        };
        for name in names {
            registry.add(name, self.info(name).cloned().unwrap_or_default());
        }
        registry
    }

    pub(crate) fn add(&mut self, name: &str, info: CopInfo) {
        if let Some(department) = department_of(name)
            && !self.departments.contains(department)
        {
            self.departments.insert(department.into());
        }
        self.cops.entry(name.into()).or_insert(info);
    }

    pub(crate) fn set_min_ruby(&mut self, name: &str, version: RubyVersion) {
        if let Some(info) = self.cops.get_mut(name) {
            info.min_ruby = Some(version);
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.cops.len()
    }

    pub(crate) fn index(&self, name: &str) -> Option<usize> {
        self.cops.get_index_of(name)
    }

    pub(crate) fn name(&self, index: usize) -> &str {
        self.cops.get_index(index).map_or("", |(name, _)| name)
    }

    pub(crate) fn info(&self, name: &str) -> Option<&CopInfo> {
        self.cops.get(name)
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.cops.keys().map(String::as_str)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &CopInfo)> {
        self.cops.iter().map(|(name, info)| (name.as_str(), info))
    }

    pub(crate) fn departments(&self) -> impl Iterator<Item = &str> {
        self.departments.iter().map(String::as_str)
    }

    pub(crate) fn is_department(&self, name: &str) -> bool {
        self.departments.contains(name)
    }

    pub(crate) fn in_department<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.names()
            .filter(move |cop| department_of(cop) == Some(name))
    }

    /// `Registry.qualified_cop_name`: the full name for a bare or misplaced
    /// one, unchanged if nothing matches. `origin` is the file or option to
    /// name in messages. `relocate` also corrects a wrong department.
    pub(crate) fn qualify(
        &self,
        name: &str,
        origin: &str,
        relocate: bool,
    ) -> Result<Qualified, String> {
        let badge: Vec<String> = name.split('/').map(camel_case).collect();
        let (base, department) = badge.split_last().map_or(("", &[][..]), |(b, d)| (b, d));
        let mut warnings = Vec::new();
        if department.is_empty()
            && (name == "RedundantCopDisableDirective"
                || self.names().any(|cop| cop.rsplit('/').next() == Some(name)))
        {
            let mut message = format!("{origin}: Warning: no department given for {name}.");
            if origin.ends_with(".rb") {
                message.push_str(" Run `rubocop -a --only Migration/DepartmentName` to fix.");
            }
            warnings.push(message);
        }
        let unchanged = |warnings| {
            Ok(Qualified {
                name: name.into(),
                warnings,
            })
        };
        if self.cops.contains_key(&badge.join("/")) || (!department.is_empty() && !relocate) {
            return unchanged(warnings);
        }
        let candidates: Vec<String> = self
            .departments()
            .map(|department| format!("{department}/{base}"))
            .filter(|cop| self.cops.contains_key(cop))
            .collect();
        match &candidates[..] {
            [] => unchanged(warnings),
            [cop] => {
                if !department.is_empty() {
                    warnings.push(format!(
                        "{origin}: Warning: {name} has the wrong namespace - replace it with {cop}"
                    ));
                }
                Ok(Qualified {
                    name: cop.clone(),
                    warnings,
                })
            }
            _ => Err(format!(
                "Ambiguous cop name `{}` used in {origin} needs department qualifier. \
                 Did you mean {}?",
                badge.join("/"),
                candidates.join(" or ")
            )),
        }
    }

    pub(crate) fn similar(&self, name: &str) -> Vec<&str> {
        similar(name, self.names())
    }
}

pub(crate) struct Qualified {
    pub(crate) name: String,
    pub(crate) warnings: Vec<String>,
}

/// `Badge.camel_case`: `redundant_self` names `RedundantSelf`.
fn camel_case(part: &str) -> String {
    if part == "rspec" {
        return "RSpec".into();
    }
    let mut out = String::with_capacity(part.len());
    let mut chars = part.chars().peekable();
    let mut start = true;
    while let Some(c) = chars.next() {
        let after_underscore = c == '_' && chars.peek().is_some_and(char::is_ascii_lowercase);
        if after_underscore {
            start = true;
            continue;
        }
        if std::mem::take(&mut start) {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualifies_bare_and_misplaced_names() {
        let registry = Registry::core();
        let qualify = |name| registry.qualify(name, ".rubocop.yml", true).unwrap();
        assert_eq!(qualify("LineLength").name, "Layout/LineLength");
        assert_eq!(
            qualify("LineLength").warnings,
            [".rubocop.yml: Warning: no department given for LineLength."]
        );
        assert_eq!(qualify("Style/LineLength").name, "Layout/LineLength");
        assert_eq!(
            qualify("Style/LineLength").warnings,
            [
                ".rubocop.yml: Warning: Style/LineLength has the wrong namespace - replace it with Layout/LineLength"
            ]
        );
        assert_eq!(qualify("Style/Nope").name, "Style/Nope");
        assert_eq!(
            registry
                .qualify("Style/LineLength", "x", false)
                .unwrap()
                .name,
            "Style/LineLength"
        );
    }

    /// Recorded from Ruby's DidYouMean.
    #[test]
    fn suggests_what_ruby_suggests() {
        let registry = Registry::core();
        for line in include_str!("../../tests/config/similar.tsv").lines() {
            let (name, expected) = line.split_once('\t').unwrap();
            // Ruby's sort puts equally close names in any order.
            let sorted = |mut names: Vec<&str>| {
                names.sort_unstable();
                names.join(", ")
            };
            let expected = sorted(expected.split(", ").collect());
            assert_eq!(sorted(registry.similar(name)), expected, "{name}");
        }
    }
}
