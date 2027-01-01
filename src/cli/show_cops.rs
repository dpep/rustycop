//! `--show-cops`

use super::{Stop, with_hint};
use crate::config::glob::fnmatch;
use crate::config::{Config, yaml};
use std::io::Write;

pub(super) fn show_cops(
    config: &Config,
    cwd: &str,
    names: &[String],
    out: &mut dyn Write,
) -> Result<(), Stop> {
    let registry = config.registry();
    let show_all = names.is_empty();
    if show_all {
        let count = registry.len();
        writeln!(out, "# Available cops ({count}) + config for {cwd}: ")?;
    }
    let mut departments: Vec<&str> = registry.departments().collect();
    departments.sort_unstable();
    for department in departments {
        let mut cops: Vec<&str> = registry.in_department(department).collect();
        cops.retain(|cop| show_all || names.iter().any(|name| matches(name, cop)));
        cops.sort_unstable();
        if show_all {
            writeln!(out, "# Department '{department}' ({}):", cops.len())?;
        }
        for cop in cops {
            let info = registry.info(cop);
            if info.is_some_and(|info| info.corrects == Some(true)) {
                writeln!(out, "# Supports --autocorrect")?;
            }
            writeln!(out, "{cop}:")?;
            for line in yaml::emit(&config.for_cop(cop)).lines() {
                writeln!(out, "  {line}")?;
            }
            writeln!(out)?;
        }
    }
    // Checked last, so that a typo doesn't hide what the good names show.
    let unknown: Vec<String> = names
        .iter()
        .filter(|name| !name.contains('*') && registry.index(name).is_none())
        .map(|name| unknown_cop(config, name))
        .collect();
    match unknown.is_empty() {
        true => Ok(()),
        false => Err(Stop::Message(unknown.join("\n"))),
    }
}

fn matches(pattern: &str, cop: &str) -> bool {
    match pattern.contains('*') {
        true => fnmatch(pattern, cop, false),
        false => pattern == cop,
    }
}

fn unknown_cop(config: &Config, name: &str) -> String {
    let registry = config.registry();
    if registry.is_department(name) {
        let example = registry.in_department(name).next().unwrap_or_default();
        return format!(
            "{name} is a department, not a cop. Name one of its cops, such as {example}."
        );
    }
    with_hint(
        format!("Unrecognized cop: {name}."),
        &registry.similar(name),
    )
}
