//! `--explain COP FILE`: whether the cop applies to the file, and what keeps it
//! off. RuboCop ignores paths there, so this is ours to say.

use super::{Links, Section, find_cop, who_set};
use crate::cli::args::Options;
use crate::cli::lint::{SwitchedOff, switched_off};
use crate::config::{
    Config, ConfigStore, CopSet, LoadError, NotFound, Origins, Value, why_not_found,
};
use std::path::Path;
use std::sync::Arc;

/// The section for `file`, as written on the command line, and whether its
/// config is broken. `here` is the working directory's config.
pub(super) fn section(
    cop: &str,
    file: &str,
    here: &Config,
    store: &mut ConfigStore,
    options: &Options,
    links: &Links,
) -> (Section, bool) {
    let env = store.env().clone();
    let path = env.expand(file);
    let title = format!("In {file}");
    if !Path::new(&path).is_file() {
        let problem = if Path::new(&path).is_dir() {
            "it is a directory. Name a file in it.".into()
        } else if find_cop(file, here).is_ok() {
            format!("there is no such file. To explain both cops: --explain {cop},{file}")
        } else {
            "there is no such file".into()
        };
        return ((title, vec![format!("Applies:     {problem}")]), false);
    }
    match lines(cop, &path, here, store, options, links) {
        Ok(lines) => ((title, lines), false),
        Err(error) => {
            let mut lines = vec!["Applies:     not known, as its config can't be read".into()];
            lines.extend(super::because(&error.to_string()));
            ((title, lines), true)
        }
    }
}

fn lines(
    cop: &str,
    path: &str,
    here: &Config,
    store: &mut ConfigStore,
    options: &Options,
    links: &Links,
) -> Result<Vec<String>, LoadError> {
    let env = store.env().clone();
    let config = store.for_file(path)?;
    let cops = Arc::new(CopSet::new(config.clone(), &options.selection)?);
    let bytes = std::fs::read(path).unwrap_or_default();
    let (opted_in, switched_off) = switched_off(path, bytes, &cops, cop);
    let index = config.registry().index(cop);
    let applies = index.is_some_and(|index| cops.for_file(path, &opted_in).contains(index));

    let mut lines = Vec::new();
    if !applies {
        let origins = Origins::of(&config);
        let decision = origins.decision(cop, &options.selection);
        let why = if !decision.on {
            let at = decision
                .at
                .map(|at| format!(", {}", links.place(&at, &env)));
            format!("{}{}", decision.why, at.unwrap_or_default())
        } else if let Some(why) = origins.wrong_ruby(cop) {
            why
        } else if let Some((key, rule)) = cops.path_rule(cop, path) {
            let at = who_set((cop, key, &rule), &origins, links, &env);
            match key {
                "Include" => format!("it isn't in `Include: {}`, {at}", shown(&rule, &env)),
                _ => format!("`{key}: {}`, {at}", shown(&rule, &env)),
            }
        } else {
            "the command line leaves the cop out".into()
        };
        lines.push(format!("Applies:     no, {why}"));
    } else if let Some(why) = why_not_found(store, path)? {
        let why = match why {
            NotFound::Excluded(pattern) => {
                // The working directory's config decides which files are found.
                let at = who_set(
                    ("AllCops", "Exclude", &pattern),
                    &Origins::of(here),
                    links,
                    &env,
                );
                format!("`AllCops: Exclude: {}`, {}", shown(&pattern, &env), at)
            }
            NotFound::NotRuby => "it doesn't look like Ruby: neither `AllCops: Include` nor its \
                                  first line says so"
                .into(),
        };
        lines.push(format!("Applies:     no, {why}"));
        lines.push(format!(
            "             (`rustycop {}` still inspects it, as it is named)",
            env.smart(path)
        ));
    } else {
        let by_comment = !cops.is_enabled(cop);
        let how = match (by_comment, switched_off.is_empty()) {
            (true, _) => "yes, where a comment in it switches the cop on",
            (false, true) => "yes",
            (false, false) => "yes, except where a comment switches it off",
        };
        lines.push(format!("Applies:     {how}"));
    }
    if config.path() != here.path() {
        let file = match Path::new(config.path()).is_absolute() {
            true => config.smart_path(),
            false => "RuboCop's defaults".into(),
        };
        lines.push(format!(
            "Config:      {file}, which is nearer than the one above"
        ));
    }
    for (
        i,
        SwitchedOff {
            first,
            last,
            by,
            line,
        },
    ) in switched_off.iter().enumerate()
    {
        let label = if i == 0 { "Comments:" } else { "" };
        let range = match last {
            Some(last) if last == first => format!("line {first}"),
            Some(last) => format!("lines {first} to {last}"),
            None => format!("line {first} to the end"),
        };
        lines.push(format!(
            "{label:<12} `{by}` on line {line}: off for {range}"
        ));
    }
    Ok(lines)
}

fn shown(pattern: &Value, env: &crate::config::Env) -> String {
    let one = |pattern: &Value| match pattern {
        Value::Str(path) => env.smart(path),
        other => other.inspect(),
    };
    match pattern {
        Value::List(list) => list.iter().map(one).collect::<Vec<_>>().join(", "),
        pattern => one(pattern),
    }
}
