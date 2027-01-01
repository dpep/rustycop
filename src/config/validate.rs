//! Problems with a config file, in RuboCop's words. Follows `ConfigValidator`.

use super::loader::{LoadError, Loader, invalid};
use super::obsoletion::Subject;
use super::similar::similar;
use super::value::{Map, Value};

const COMMON_PARAMS: [&str; 12] = [
    "Exclude",
    "Include",
    "Severity",
    "inherit_mode",
    "AutoCorrect",
    "StyleGuide",
    "Details",
    "Enabled",
    "Reference",
    "References",
    "Safe",
    "SafeAutoCorrect",
];
const INTERNAL_PARAMS: [&str; 10] = [
    "Description",
    "StyleGuide",
    "Preview",
    "VersionAdded",
    "VersionChanged",
    "VersionRemoved",
    "Reference",
    "References",
    "Safe",
    "SafeAutoCorrect",
];
const NEW_COPS: [&str; 3] = ["pending", "disable", "enable"];
pub(crate) const SEVERITIES: [&str; 6] = [
    "info",
    "refactor",
    "convention",
    "warning",
    "error",
    "fatal",
];

pub(crate) fn validate(loader: &mut Loader, hash: &Map, path: &str) -> Result<(), LoadError> {
    let smart = loader.env.smart(path);
    check_values(loader, hash, None, path)?;
    for (name, section) in sections(hash) {
        if section.get("Safe") == Some(&Value::Bool(false))
            && section.get("SafeAutoCorrect") == Some(&Value::Bool(true))
        {
            return invalid(format!(
                "Unsafe cops cannot have a safe autocorrection (section {name} in {smart}){}",
                loader.pointer(path, name, "SafeAutoCorrect")
            ));
        }
    }

    let defaults = loader.defaults.clone();
    let (known, unknown): (Vec<_>, Vec<_>) = hash
        .iter()
        .partition(|(name, _)| defaults.hash.contains_key(name));
    for (name, section) in &known {
        if !matches!(section, Value::Map(_)) {
            let at = loader.pointer(path, name, "");
            return Err(bad_section(name, section, &smart, &at));
        }
    }

    let target = std::cell::OnceCell::new();
    let loader_cell = std::cell::RefCell::new(&mut *loader);
    let findings = defaults.obsoletions.check(&Subject {
        config: hash,
        path: &smart,
        target_ruby: &|| {
            *target.get_or_init(|| {
                loader_cell
                    .borrow_mut()
                    .target_ruby(hash, Some(path))
                    .version
            })
        },
        loaded: &|gem| defaults.extensions.iter().any(|e| e.name == gem),
        at: &|section, key| loader_cell.borrow().pointer(path, section, key),
    });
    if !findings.errors.is_empty() {
        return invalid(findings.errors.join("\n"));
    }
    if !findings.warnings.is_empty() {
        let warning = format!("Warning: {}", findings.warnings.join("\n"));
        loader.warnings.push(warning);
    }

    let unknown = unknown.iter().map(|(name, _)| *name);
    check_unrecognized(loader, unknown, path)?;
    check_all_cops(loader, hash, path)?;
    for (name, section) in sections(hash) {
        if let Some(default) = defaults.hash.section(name) {
            check_parameter_names(loader, name, section, default, path);
        }
    }
    for (name, section) in sections(hash) {
        if let Some(default) = defaults.hash.section(name) {
            check_styles(loader, name, section, default, path)?;
        }
    }
    if let (Some(syntax), Some(default)) = (
        hash.section("Lint/Syntax"),
        defaults.hash.section("Lint/Syntax"),
    ) && syntax
        .iter()
        .any(|(key, value)| default.get(key) != Some(value))
    {
        return invalid(format!(
            "configuration for Lint/Syntax cop found in {smart}\n\
             It's not possible to disable this cop.{}",
            loader.pointer(path, "Lint/Syntax", "")
        ));
    }
    let all_cops = hash.section("AllCops");
    let set = |key| {
        all_cops
            .and_then(|a| a.get(key))
            .is_some_and(Value::is_truthy)
    };
    if set("DisabledByDefault") && set("EnabledByDefault") {
        return invalid(format!(
            "Cops cannot be both enabled by default and disabled by default{}",
            loader.pointer(path, "AllCops", "DisabledByDefault")
        ));
    }
    Ok(())
}

fn sections(hash: &Map) -> impl Iterator<Item = (&str, &Map)> {
    hash.iter()
        .filter_map(|(name, section)| Some((name, section.as_map()?)))
}

/// `at` is a pointer to it.
pub(crate) fn bad_section(name: &str, section: &Value, path: &str, at: &str) -> LoadError {
    LoadError::Invalid(if *section == Value::Null {
        format!("empty section \"{name}\" found in {path}{at}")
    } else {
        format!(
            "The configuration for \"{name}\" in {path} is not a Hash.\n\nFound: {}\n{at}",
            section.inspect()
        )
    })
}

fn check_values(
    loader: &Loader,
    hash: &Map,
    parent: Option<&str>,
    path: &str,
) -> Result<(), LoadError> {
    for (key, value) in hash.iter() {
        if let Value::Map(nested) = value {
            check_values(loader, nested, Some(key), path)?;
        }
        let Value::Str(text) = value else {
            continue;
        };
        let expected = match key {
            "Enabled"
                if !matches!(text.as_str(), "pending" | "preview" | "override_department") =>
            {
                "a boolean"
            }
            "AutoCorrect" if !matches!(text.as_str(), "always" | "contextual" | "disabled") => {
                "`always`, `contextual`, `disabled`, or a boolean"
            }
            "References" => "an array of strings",
            _ => continue,
        };
        let parent = parent.unwrap_or_default();
        return invalid(format!(
            "Property {key} of {parent} cop is supposed to be {expected} and {text} is not.{}",
            loader.pointer(path, parent, key)
        ));
    }
    Ok(())
}

fn check_unrecognized<'a>(
    loader: &mut Loader,
    names: impl Iterator<Item = &'a str>,
    file: &str,
) -> Result<(), LoadError> {
    let path = loader.env.smart(file);
    let registry = &loader.defaults.registry;
    let mut unknown = Vec::new();
    for name in names {
        if registry.index(name).is_some()
            || registry.is_department(name)
            || loader.defaults.obsoletions.names_cop(name)
            || name == "inherit_mode"
            // It may be defined by Ruby code that only RuboCop can load.
            || loader.defaults.opaque
        {
            continue;
        }
        let names = registry.departments().chain(registry.names());
        let close = similar(name, names);
        let suggestion = if close.is_empty() {
            let prefix = format!("{name}/");
            let inside: Vec<_> = registry
                .departments()
                .filter(|department| department.starts_with(&prefix))
                .collect();
            (!inside.is_empty()).then(|| {
                format!(
                    "\n{name} is not a department. Use `{}`.",
                    inside.join("`, `")
                )
            })
        } else {
            Some(format!("\nDid you mean `{}`?", close.join("`, `")))
        };
        unknown.push(format!(
            "unrecognized cop or department {name} found in {path}{}{}",
            suggestion.unwrap_or_default(),
            loader.pointer(file, name, "")
        ));
    }
    if unknown.is_empty() {
        return Ok(());
    }
    if loader.options.ignore_unrecognized_cops {
        loader.warnings.push(format!(
            "The following cops or departments are not recognized and will be ignored:\n{}",
            unknown.join("\n")
        ));
        return Ok(());
    }
    invalid(unknown.join("\n"))
}

fn check_all_cops(loader: &Loader, hash: &Map, file: &str) -> Result<(), LoadError> {
    let path = loader.env.smart(file);
    let all_cops = hash.section("AllCops");
    let setting = |key| {
        all_cops
            .and_then(|a| a.get(key))
            .filter(|v| **v != Value::Null)
    };
    let one_of = |key: &str, value: &Value, choices: &str| {
        invalid(format!(
            "invalid {value} for `{key}` found in {path}\nValid choices are: {choices}{}",
            loader.pointer(file, "AllCops", key)
        ))
    };
    if let Some(value) = setting("NewCops")
        && !value.as_str().is_some_and(|v| NEW_COPS.contains(&v))
    {
        return one_of("NewCops", value, &NEW_COPS.join(", "));
    }
    for (name, section) in sections(hash) {
        let Some(value) = section.get("NewCops").filter(|v| **v != Value::Null) else {
            continue;
        };
        if name == "AllCops" || !loader.defaults.registry.is_department(name) {
            continue;
        }
        let valid = match value {
            Value::Int(_) | Value::Float(_) => true,
            Value::Str(text) => {
                NEW_COPS.contains(&text.as_str())
                    || text
                        .split('.')
                        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            }
            _ => false,
        };
        if !valid {
            return invalid(format!(
                "invalid {value} for `NewCops` found in {path}\n\
                 Valid choices for a department are: {}, or a version string like '1.50'{}",
                NEW_COPS.join(", "),
                loader.pointer(file, name, "NewCops")
            ));
        }
    }
    if let Some(value) = setting("FailLevel")
        && !SEVERITIES.contains(&value.to_string().as_str())
    {
        return one_of("FailLevel", value, &SEVERITIES.join(", "));
    }
    if let Some(value) = setting("Preview")
        && value.as_bool().is_none()
    {
        return one_of("Preview", value, "true, false");
    }
    Ok(())
}

fn check_parameter_names(
    loader: &mut Loader,
    name: &str,
    section: &Map,
    default: &Map,
    path: &str,
) {
    let rails = loader
        .defaults
        .extensions
        .iter()
        .any(|e| e.name == "rubocop-rails");
    let is_department = loader.defaults.registry.is_department(name);
    for param in section.keys() {
        if COMMON_PARAMS.contains(&param)
            || default.contains_key(param)
            || (param == "TargetRailsVersion" && rails)
            || (param == "NewCops" && is_department)
        {
            continue;
        }
        let supported: Vec<_> = default
            .keys()
            .filter(|key| !INTERNAL_PARAMS.contains(key))
            .collect();
        loader.warnings.push(format!(
            "Warning: {name} does not support {param} parameter.\n\n\
             Supported parameters are:\n\n  - {}{}{}",
            supported.join("\n  - "),
            loader.pointer(path, name, param),
            did_you_mean(param, supported.iter().copied())
        ));
    }
}

/// The rest of a pointer's line.
fn did_you_mean<'a>(written: &str, known: impl IntoIterator<Item = &'a str>) -> String {
    let close = similar(written, known);
    let close = close.first();
    close.map_or(String::new(), |close| format!(", did you mean `{close}`?"))
}

fn check_styles(
    loader: &Loader,
    name: &str,
    section: &Map,
    default: &Map,
    file: &str,
) -> Result<(), LoadError> {
    let path = loader.env.smart(file);
    for (key, style) in section.iter() {
        let Some(rest) = key.strip_prefix("Enforced") else {
            continue;
        };
        let supported = format!("Supported{}", rest.replacen("Style", "Styles", 1));
        let Some(Value::List(valid)) = default.get(&supported) else {
            continue;
        };
        let several_allowed = default
            .get("AllowMultipleStyles")
            .is_some_and(Value::is_truthy);
        let all_valid = style
            .as_list()
            .is_some_and(|styles| styles.iter().all(|style| valid.contains(style)));
        if valid.contains(style) || (several_allowed && all_valid) {
            continue;
        }
        let choices: Vec<String> = valid.iter().map(Value::to_string).collect();
        return invalid(format!(
            "invalid {key} '{style}' for {name} found in {path}\nValid choices are: {}{}{}",
            choices.join(", "),
            loader.pointer(file, name, key),
            did_you_mean(&style.to_string(), choices.iter().map(String::as_str))
        ));
    }
    Ok(())
}
