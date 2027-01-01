//! Cops and parameters that were renamed, removed, split or moved to a gem.

use super::registry::department_of;
use super::value::{Map, Value};
use super::yaml;

const CORE: &str = include_str!("data/obsoletion.yml");

#[derive(Clone, Debug)]
pub(crate) struct Obsoletions {
    /// As in `obsoletion.yml`, with every plugin's rules added.
    rules: Map,
}

/// What the rules are checked against.
pub(crate) struct Subject<'a> {
    pub(crate) config: &'a Map,
    /// The config's path for messages.
    pub(crate) path: &'a str,
    pub(crate) target_ruby: &'a dyn Fn() -> f64,
    /// Gems loaded as plugins or through `require`.
    pub(crate) loaded: &'a dyn Fn(&str) -> bool,
    /// See `Loader::pointer`.
    pub(crate) at: &'a dyn Fn(&str, &str) -> String,
}

#[derive(Debug, Default)]
pub(crate) struct Findings {
    pub(crate) errors: Vec<String>,
    pub(crate) warnings: Vec<String>,
}

impl Obsoletions {
    pub(crate) fn core() -> Self {
        Self::from_text(CORE).expect("RuboCop's own file")
    }

    pub(crate) fn from_text(text: &str) -> Result<Self, String> {
        let mut all = Self { rules: Map::new() };
        all.add(text)?;
        Ok(all)
    }

    /// Adds a plugin's `obsoletion.yml`.
    pub(crate) fn add(&mut self, text: &str) -> Result<(), String> {
        let Value::Map(rules) = yaml::parse(text)?.root else {
            return Ok(());
        };
        for (kind, added) in rules {
            match (self.rules.get_mut(&kind), added) {
                (Some(Value::Map(old)), Value::Map(new)) => {
                    for (name, rule) in new {
                        old.insert(name, rule);
                    }
                }
                (Some(Value::List(old)), Value::List(new)) => old.extend(new),
                (_, added) => {
                    self.rules.insert(kind, added);
                }
            }
        }
        Ok(())
    }

    fn cop_rules(&self) -> impl Iterator<Item = (&str, &str, &Value)> {
        ["renamed", "removed", "split", "extracted"]
            .into_iter()
            .flat_map(move |kind| {
                let rules = self.rules.section(kind);
                let rules = rules.into_iter().flat_map(Map::iter);
                rules
                    .filter(|(_, rule)| rule.is_truthy())
                    .map(move |(name, rule)| (kind, name, rule))
            })
    }

    /// Whether a rule speaks about this cop, so it is not merely unknown.
    pub(crate) fn names_cop(&self, name: &str) -> bool {
        self.cop_rules().any(|(_, old, _)| old == name)
    }

    /// The first cop that was called this in some department.
    pub(crate) fn legacy_name(&self, base: &str) -> Option<&str> {
        let mut names = self.cop_rules().map(|(_, old, _)| old);
        names.find(|old| old.split('/').nth(1) == Some(base))
    }

    /// Old names whose settings still apply to `cop`.
    pub(crate) fn old_names<'a>(&'a self, cop: &'a str) -> impl Iterator<Item = &'a str> {
        let renamed = self
            .rules
            .section("renamed")
            .into_iter()
            .flat_map(Map::iter);
        renamed
            .filter(move |(_, rule)| new_name(rule) == Some(cop))
            .map(|(old, _)| old)
    }

    /// What became of a cop that has moved on. `loaded` is as in `Subject`.
    pub(crate) fn advice(&self, name: &str, loaded: &dyn Fn(&str) -> bool) -> Option<String> {
        let config = Map::from_iter([(name, Value::Map(Map::new()))]);
        let subject = Subject {
            config: &config,
            path: "",
            target_ruby: &|| 0.0,
            loaded,
            at: &|_, _| String::new(),
        };
        self.cop_rules().find_map(|(kind, old, rule)| {
            let message = check_cop(kind, old, rule, &subject)?;
            Some(match rule.as_str().filter(|_| kind == "extracted") {
                Some(gem) => format!(
                    "`{name}` is in the `{gem}` gem. Install it and list it under `plugins` in \
                     .rubocop.yml."
                ),
                None => message,
            })
        })
    }

    pub(crate) fn check(&self, subject: &Subject<'_>) -> Findings {
        let mut findings = Findings::default();
        let mut report = |rule: &Value, message: String| {
            let severity = rule.as_map().and_then(|rule| rule.get("severity"));
            if severity.and_then(Value::as_str) == Some("warning") {
                findings.warnings.push(message);
            } else {
                findings.errors.push(message);
            }
        };
        for (kind, old, rule) in self.cop_rules() {
            if let Some(message) = check_cop(kind, old, rule, subject) {
                let advice = format!(
                    "(obsolete configuration found in {}, please update it){}",
                    subject.path,
                    (subject.at)(old, "")
                );
                report(rule, format!("{message}\n{advice}"));
            }
        }
        for kind in ["changed_parameters", "changed_enforced_styles"] {
            for rule in self
                .rules
                .get(kind)
                .and_then(Value::as_list)
                .unwrap_or_default()
            {
                let Some(fields) = rule.as_map() else {
                    continue;
                };
                let list = |key| fields.get(key).map(Value::to_list).unwrap_or_default();
                for cop in list("cops") {
                    for parameter in list("parameters") {
                        if let (Some(cop), Some(parameter)) = (cop.as_str(), parameter.as_str())
                            && let Some(message) = check_parameter(fields, cop, parameter, subject)
                        {
                            let at = (subject.at)(cop, parameter);
                            report(rule, format!("{message}{at}"));
                        }
                    }
                }
            }
        }
        findings
    }
}

fn new_name(rule: &Value) -> Option<&str> {
    match rule {
        Value::Map(fields) => fields.get("new_name").and_then(Value::as_str),
        rule => rule.as_str(),
    }
}

fn check_cop(kind: &str, old: &str, rule: &Value, subject: &Subject<'_>) -> Option<String> {
    let config = subject.config;
    let base = old.rsplit('/').next().unwrap_or(old);
    if kind == "extracted" {
        let gem = rule.as_str()?;
        let department = department_of(old).unwrap_or(old);
        let inside = |key: &str| {
            key == department
                || key
                    .strip_prefix(department)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let count = if old.ends_with('*') {
            config.keys().filter(|key| inside(key)).count()
        } else {
            usize::from(config.contains_key(old))
        };
        if count == 0 || (subject.loaded)(gem) {
            return None;
        }
        let name = if count > 1 {
            format!("`{department}` cops have")
        } else {
            format!("`{old}` has")
        };
        return Some(format!("{name} been extracted to the `{gem}` gem."));
    }
    if !config.contains_key(old) && !config.contains_key(base) {
        return None;
    }
    let fields = rule.as_map();
    let alternatives: Vec<String> = fields
        .and_then(|fields| fields.get("alternatives"))
        .map(Value::to_list)
        .unwrap_or_default()
        .iter()
        .map(|name| format!("`{name}`"))
        .collect();
    Some(match kind {
        "renamed" => {
            let new = new_name(rule).unwrap_or_default();
            let moved =
                department_of(old) != department_of(new) && new.ends_with(&format!("/{base}"));
            let verb = if moved { "moved" } else { "renamed" };
            format!("The `{old}` cop has been {verb} to `{new}`.")
        }
        "split" => format!(
            "The `{old}` cop has been split into {}.",
            sentence(&alternatives, "and")
        ),
        _ => {
            let reason = fields.and_then(|fields| fields.get("reason"));
            if let Some(reason) = reason.and_then(Value::as_str) {
                format!("The `{old}` cop has been removed since {}.", chomp(reason))
            } else if alternatives.is_empty() {
                format!("The `{old}` cop has been removed.")
            } else {
                format!(
                    "The `{old}` cop has been removed. Please use {} instead.",
                    sentence(&alternatives, "and/or")
                )
            }
        }
    })
}

fn check_parameter(
    rule: &Map,
    cop: &str,
    parameter: &str,
    subject: &Subject<'_>,
) -> Option<String> {
    let set = subject.config.section(cop)?.get(parameter)?;
    if let Some(minimum) = rule.get("minimum_ruby_version")
        && (subject.target_ruby)() < minimum.to_f()
    {
        return None;
    }
    let text = |key| rule.get(key).and_then(Value::as_str).map(chomp);
    let path = subject.path;
    if let Some(value) = rule.get("value") {
        if set != value {
            return None;
        }
        let base = format!("obsolete `{parameter}: {value}` (for `{cop}`) found in {path}");
        return Some(match text("alternative") {
            Some(new) => {
                format!("{base}\n`{parameter}: {value}` has been renamed to `{parameter}: {new}`.")
            }
            None => format!("{base}\n{}", text("reason").unwrap_or_default()),
        });
    }
    let base = format!("obsolete parameter `{parameter}` (for `{cop}`) found in {path}");
    Some(if let Some(new) = text("alternative") {
        format!("{base}\n`{parameter}` has been renamed to `{new}`.")
    } else if let Some(names) = rule.get("alternatives") {
        let names: Vec<_> = names.to_list().iter().map(|n| format!("`{n}`")).collect();
        let names = sentence(&names, "and/or");
        format!("{base}\n`{parameter}` has been renamed to {names}.")
    } else {
        format!("{base}\n{}", text("reason").unwrap_or_default())
    })
}

fn chomp(text: &str) -> &str {
    text.strip_suffix('\n').unwrap_or(text)
}

fn sentence(items: &[String], connector: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {connector} {last}", rest.join(", ")),
    }
}
