//! Which Ruby and Rails a project targets, in RuboCop's order of precedence.

use super::gems::{GemVersion, Lockfile, satisfies};
use super::glob::dir_glob;
use super::paths::{Env, ascend, find_upwards};
use super::value::{Map, Value};
use std::path::Path;

const KNOWN_RUBIES: [f64; 15] = [
    2.0, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 3.0, 3.1, 3.2, 3.3, 3.4, 4.0, 4.1,
];
const DROPPED_RUBIES: [(f64, &str); 8] = [
    (1.9, "0.41"),
    (2.0, "0.50"),
    (2.1, "0.57"),
    (2.2, "0.68"),
    (2.3, "0.81"),
    (2.4, "1.12"),
    (2.5, "1.28"),
    (2.6, "1.50"),
];
const DEFAULT_RUBY: f64 = 2.7;
const DEFAULT_RAILS: f64 = 5.0;
/// Prism's oldest grammar.
const OLDEST_PRISM: f64 = 3.3;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TargetRuby {
    pub(crate) version: f64,
    pub(crate) source: String,
}

/// Where a config's file-based settings are looked for.
pub(crate) struct Place<'a> {
    pub(crate) env: &'a Env,
    /// The config's path, if it has one.
    pub(crate) path: Option<&'a str>,
    pub(crate) base_dir: &'a str,
    pub(crate) project_root: Option<&'a str>,
}

impl Place<'_> {
    pub(crate) fn lockfile(&self) -> Option<String> {
        self.path?;
        find_upwards("Gemfile.lock", self.base_dir, None)
            .or_else(|| find_upwards("gems.locked", self.base_dir, None))
    }
}

fn found(version: f64, source: String) -> Option<TargetRuby> {
    Some(TargetRuby { version, source })
}

/// The target that the environment or the config sets.
pub(crate) fn configured_ruby(all_cops: Option<&Map>, place: &Place<'_>) -> Option<TargetRuby> {
    let from_env = || {
        let text = place.env.var("RUBOCOP_TARGET_RUBY_VERSION")?;
        let version = Value::Str(text.into()).to_f();
        found(
            version,
            "`RUBOCOP_TARGET_RUBY_VERSION` environment variable".into(),
        )
    };
    let from_config = || {
        let value = all_cops?.get("TargetRubyVersion")?;
        let path = place.env.smart(place.path.unwrap_or_default());
        (*value != Value::Null)
            .then(|| value.to_f())
            .and_then(|version| {
                found(
                    version,
                    format!("`TargetRubyVersion` parameter (in {path})"),
                )
            })
    };
    from_env().or_else(from_config)
}

pub(crate) fn default_ruby() -> TargetRuby {
    TargetRuby {
        version: DEFAULT_RUBY,
        source: "default".into(),
    }
}

/// The target that the project's files imply.
pub(crate) fn discovered_ruby(place: &Place<'_>) -> TargetRuby {
    let from_gemspec = || {
        let path = ascend(place.base_dir, place.project_root).find_map(|dir| {
            let escaped = escape_glob(dir);
            let mut specs = dir_glob(&format!("{escaped}/*.gemspec"), "/");
            (specs.len() == 1).then(|| specs.remove(0))
        })?;
        let requirements = required_ruby_version(&read_file(&path)?)?;
        let version = KNOWN_RUBIES.into_iter().find(|ruby| {
            GemVersion::parse(&format!("{ruby:?}.99"))
                .and_then(|version| satisfies(&requirements, &version))
                .unwrap_or(false)
        })?;
        found(
            version,
            format!("`required_ruby_version` parameter (in {path})"),
        )
    };
    let from_file = |name: &str, version_in: fn(&str) -> Option<&str>| {
        let text = read_file(&find_upwards(name, place.base_dir, None)?)?;
        found(major_minor(version_in(&text)?)?, format!("`{name}`"))
    };
    let from_lockfile = || {
        let path = place.lockfile()?;
        let text = read_file(&path)?;
        let mut lines = text
            .lines()
            .skip_while(|line| line.split_whitespace().collect::<String>() != "RUBYVERSION");
        let version = lines.find_map(|line| {
            let version = line.trim().strip_prefix("ruby ")?.trim();
            version
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == 'p')
                .then(|| major_minor(version))?
        })?;
        found(version, format!("`{path}`"))
    };
    from_gemspec()
        .or_else(|| {
            from_file(".ruby-version", |text| {
                Some(text.strip_prefix("ruby-").unwrap_or(text))
            })
        })
        .or_else(|| {
            from_file("mise.toml", |text| {
                text.lines()
                    .find_map(|line| line.strip_prefix("ruby = ")?.strip_prefix(['"', '\'']))
            })
        })
        .or_else(|| {
            from_file(".tool-versions", |text| {
                text.lines().find_map(|line| line.strip_prefix("ruby "))
            })
        })
        .or_else(from_lockfile)
        .unwrap_or_else(default_ruby)
}

/// RuboCop's complaint about a version it can't analyze.
pub(crate) fn check_supported(target: &TargetRuby) -> Result<(), String> {
    if KNOWN_RUBIES.contains(&target.version) {
        return Ok(());
    }
    let version = Value::Float(target.version);
    let source = &target.source;
    let dropped = DROPPED_RUBIES.iter().find(|(v, _)| *v == target.version);
    let problem = match dropped {
        Some((_, last)) => format!(
            "RuboCop found unsupported Ruby version {version} in {source}. \
             {version}-compatible analysis was dropped after version {last}."
        ),
        None => format!("RuboCop found unknown Ruby version {version} in {source}."),
    };
    let known: Vec<String> = KNOWN_RUBIES.iter().map(|v| format!("{v:?}")).collect();
    Err(format!(
        "{problem}\nSupported versions: {}",
        known.join(", ")
    ))
}

/// RuboCop's complaint about a parser engine that can't read the target.
pub(crate) fn check_parser_engine(engine: &str, target: &TargetRuby) -> Result<(), String> {
    if matches!(engine, "parser_prism" | "prism") && target.version < OLDEST_PRISM {
        return Err(format!(
            "The `{engine}` parser engine supports target Ruby versions {OLDEST_PRISM} and above, \
             but RuboCop found Ruby version {:?} in {}.",
            target.version, target.source
        ));
    }
    Ok(())
}

pub(crate) fn target_rails(all_cops: Option<&Map>, place: &Place<'_>) -> f64 {
    let configured = all_cops.and_then(|all| all.get("TargetRailsVersion"));
    if let Some(value) = configured.filter(|value| value.is_truthy()) {
        return value.to_f();
    }
    place
        .lockfile()
        .and_then(|path| Lockfile::read(&path)?.version("railties"))
        .map_or(DEFAULT_RAILS, |version| version.major_minor())
}

/// The `X.Y` at the start of `text`.
fn major_minor(text: &str) -> Option<f64> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let major = digits(text);
    let rest = text[major..].strip_prefix('.')?;
    let minor = digits(rest);
    (major > 0 && minor > 0)
        .then(|| text[..=major + minor].parse().ok())
        .flatten()
}

fn read_file(path: &str) -> Option<String> {
    if !Path::new(path).is_file() {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn escape_glob(dir: &str) -> String {
    let mut out = String::with_capacity(dir.len());
    for c in dir.chars() {
        if "\\{}[]*?".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The versions in `spec.required_ruby_version = ...`, if they are literals:
/// a string, an array of strings, or `Gem::Requirement.new` of either.
fn required_ruby_version(gemspec: &str) -> Option<Vec<String>> {
    let mut rest = gemspec;
    loop {
        let found = rest.find(".required_ruby_version")?;
        let line_start = rest[..found].rfind('\n').map_or(0, |i| i + 1);
        let after = rest[found..].strip_prefix(".required_ruby_version")?;
        let in_comment = rest[line_start..found].trim_start().starts_with('#');
        let value = after.trim_start().strip_prefix('=');
        match value.filter(|v| !in_comment && !v.starts_with(['=', '~'])) {
            Some(value) => return literal_versions(value.trim_start()),
            None => rest = after,
        }
    }
}

fn literal_versions(text: &str) -> Option<Vec<String>> {
    let text = text.strip_prefix("::").unwrap_or(text);
    if let Some(arguments) = text.strip_prefix("Gem::Requirement.new") {
        let arguments = arguments.trim_start_matches([' ', '(']);
        return literal_versions(arguments.trim_start()).filter(|v| !v.is_empty());
    }
    if let Some(words) = text.strip_prefix("%w") {
        let close = match words.chars().next()? {
            '[' => ']',
            '(' => ')',
            '{' => '}',
            other => other,
        };
        let words = &words[1..];
        let words = &words[..words.find(close)?];
        return Some(words.split_whitespace().map(str::to_string).collect());
    }
    let (in_array, mut text) = match text.strip_prefix('[') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut versions = Vec::new();
    loop {
        text = text.trim_start();
        if in_array && text.starts_with(']') {
            return Some(versions);
        }
        let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let end = text[1..].find(quote)? + 1;
        let version = &text[1..end];
        if quote == '"' && version.contains("#{") {
            return None;
        }
        versions.push(version.to_string());
        text = text[end + 1..].trim_start_matches([' ', '\t']);
        text = text.strip_prefix(".freeze").unwrap_or(text);
        match text.trim_start_matches([' ', '\t']).strip_prefix(',') {
            Some(rest) => text = rest,
            None if in_array => {}
            None => return Some(versions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_literal_gemspec_requirements() {
        let read =
            |rhs: &str| required_ruby_version(&format!("  s.required_ruby_version = {rhs}\n"));
        assert_eq!(read("'>= 3.1'").unwrap(), [">= 3.1"]);
        assert_eq!(
            read("[\">= 2.7\", '< 4'.freeze]").unwrap(),
            [">= 2.7", "< 4"]
        );
        assert_eq!(
            read("Gem::Requirement.new(\">= 3.0.0\".freeze)").unwrap(),
            [">= 3.0.0"]
        );
        assert_eq!(read("MINIMUM"), None);
        assert_eq!(
            required_ruby_version(
                "# s.required_ruby_version = '1'\ns.required_ruby_version = '2'\n"
            )
            .unwrap(),
            ["2"]
        );
    }

    #[test]
    fn rejects_rubies_rubocop_rejects() {
        let target = |version| TargetRuby {
            version,
            source: "x".into(),
        };
        assert!(check_supported(&target(3.4)).is_ok());
        assert!(check_supported(&target(1.9)).unwrap_err().contains("0.41"));
        assert!(
            check_supported(&target(9.0))
                .unwrap_err()
                .contains("unknown")
        );
        assert!(check_parser_engine("prism", &target(3.0)).is_err());
    }
}
