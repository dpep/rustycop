//! `--explain`, `--docs` and `--show-docs-url`. What a cop is comes first, in RuboCop's
//! words and layout (`CopExplanation`, `CopDocumentation`); what this project
//! makes of it comes after.

mod file;

use super::args::Options;
use super::lint::Linter;
use super::report::links;
use super::{ERROR, Io, RUBOCOP_VERSION, SUCCESS, Stop, warn_all, with_hint};
use crate::config::{
    Config, ConfigStore, Env, LoadError, LoadOptions, Map, Origins, POINTER, Place, Registry,
    Setting, Value, department_of, find_ruby_cop, regexp_to_s, similar,
};
use crate::fallback::{Command, latest_verdicts};
use std::io::Write;
use std::sync::Arc;

/// The comments of RuboCop's cops. Made by `script/explain/docs.rb`.
const DOCS: &str = include_str!("../config/data/docs.txt");
const DOCS_URL: &str = "https://docs.rubocop.org/rubocop";

/// What `CopExplanation` doesn't count as configuration.
const METADATA: [&str; 14] = [
    "Description",
    "StyleGuide",
    "Reference",
    "References",
    "Enabled",
    "Safe",
    "SafeAutoCorrect",
    "AutoCorrect",
    "VersionAdded",
    "VersionChanged",
    "Include",
    "Exclude",
    "Details",
    "Preview",
];

/// Title and lines.
type Section = (String, Vec<String>);

pub(super) fn explain(
    names: &[String],
    options: &Options,
    env: &Env,
    io: &mut Io<'_>,
    linter: &dyn Linter,
) -> Result<u8, Stop> {
    let (project, mut store) = Project::load(options, env, io, linter)?;
    let links = Links::new(env, io.out_is_terminal);
    let (cops, unknown) = project.find(names)?;
    let mut is_broken = project.is_broken;
    for (i, cop) in cops.iter().enumerate() {
        if i > 0 {
            writeln!(io.out)?;
        }
        let cop = Cop::new(cop, &project);
        for (at, (title, body)) in cop.rubocop_sections().iter().enumerate() {
            write_section(title, body, at > 0, io.out, &links)?;
        }
        let [here, next] = cop.project_sections(options, linter, &links);
        let mut sections = vec![here];
        // Without the project's config there is nothing to say about a file.
        let files = options.paths.iter().filter(|_| project.unread.is_none());
        for file in files {
            let config = &project.config;
            let (section, file_is_broken) =
                file::section(cop.name, file, config, &mut store, options, &links);
            is_broken |= file_is_broken;
            sections.push(section);
        }
        sections.push(next);
        for (title, body) in sections {
            write_section(&title, &body, true, io.out, &links)?;
        }
    }
    warn_all(&mut store, &mut Vec::new(), io.err)?;
    match finish(unknown)? {
        // As from RuboCop, which stops at the config. The answer shows why.
        SUCCESS if is_broken => Ok(ERROR),
        status => Ok(status),
    }
}

/// `--docs`: where to read about cops, named as for `--explain`.
pub(super) fn docs(
    names: &[String],
    options: &Options,
    env: &Env,
    io: &mut Io<'_>,
    linter: &dyn Linter,
) -> Result<u8, Stop> {
    let (project, _) = Project::load(options, env, io, linter)?;
    let (cops, mut unknown) = project.find(names)?;
    write_docs_urls(names, &cops, &project.config, env, io)?;
    if project.is_broken {
        unknown.extend(project.unread);
    }
    finish(unknown)
}

/// RuboCop's `--show-docs-url`, for scripts: full names, and config must load.
pub(super) fn show_docs_url(
    names: &[String],
    options: &Options,
    env: &Env,
    io: &mut Io<'_>,
    linter: &dyn Linter,
) -> Result<u8, Stop> {
    let (mut store, config) = load_config(options, env, linter, options.force_default_config)?;
    warn_all(&mut store, &mut Vec::new(), io.err)?;
    let is_known = |name: &&String| config.registry().index(name).is_some();
    let (cops, unknown): (Vec<&String>, Vec<&String>) = names.iter().partition(is_known);
    let cops: Vec<String> = cops.into_iter().cloned().collect();
    write_docs_urls(names, &cops, &config, env, io)?;
    writeln!(io.out)?;
    let complaint =
        |name: &String| with_advice(format!("Unrecognized cop: {name}."), name, &config);
    finish(unknown.into_iter().map(complaint).collect())
}

fn write_docs_urls(
    names: &[String],
    cops: &[String],
    config: &Config,
    env: &Env,
    io: &mut Io<'_>,
) -> Result<(), Stop> {
    let links = Links::new(env, io.out_is_terminal);
    if names.is_empty() {
        writeln!(io.out, "{}", links.url(DOCS_URL))?;
    }
    for url in cops.iter().filter_map(|cop| docs_url(cop, config)) {
        writeln!(io.out, "{}", links.url(&url))?;
    }
    Ok(())
}

fn load_config(
    options: &Options,
    env: &Env,
    linter: &dyn Linter,
    force_default: bool,
) -> Result<(ConfigStore, Arc<Config>), LoadError> {
    let load = LoadOptions {
        plugins: linter.plugins(),
        ..options.load.clone()
    };
    let config = options.config.as_deref().filter(|_| !force_default);
    let mut store = ConfigStore::new(env.clone(), load, config, force_default)?;
    let config = store.for_cwd()?;
    Ok((store, config))
}

/// Said last, so that a typo doesn't hide what the good names show.
fn finish(unknown: Vec<String>) -> Result<u8, Stop> {
    match unknown.is_empty() {
        true => Ok(SUCCESS),
        false => Err(Stop::Message(unknown.join("\n"))),
    }
}

/// The config that cops are explained by.
struct Project {
    config: Arc<Config>,
    env: Env,
    /// Why `config` is RuboCop's defaults instead of the project's.
    unread: Option<String>,
    /// RuboCop can't read it either.
    is_broken: bool,
    /// The project's RuboCop, if its version isn't the one we follow.
    other_version: Option<String>,
}

impl Project {
    fn load(
        options: &Options,
        env: &Env,
        io: &mut Io<'_>,
        linter: &dyn Linter,
    ) -> Result<(Self, ConfigStore), Stop> {
        let load = |force_default| load_config(options, env, linter, force_default);
        let mut unread = None;
        let mut is_broken = false;
        let loaded = load(options.force_default_config);
        let (mut store, config) = match loaded {
            Ok(loaded) => loaded,
            // What RuboCop's own cops do doesn't depend on config.
            Err(error) => {
                is_broken = !matches!(error, LoadError::NeedsRuby(_));
                unread = Some(match error {
                    LoadError::NeedsRuby(why) => format!("{why}, which takes Ruby to read"),
                    error => error.to_string().trim_start_matches("Error: ").into(),
                });
                load(true)?
            }
        };
        warn_all(&mut store, &mut Vec::new(), io.err)?;
        let project = Self {
            config,
            env: env.clone(),
            unread,
            is_broken,
            other_version: Command::find(env).other_version().map(str::to_string),
        };
        Ok((project, store))
    }

    /// The cops that `names` mean, and what to say about the others.
    fn find(&self, names: &[String]) -> Result<(Vec<String>, Vec<String>), Stop> {
        let (mut cops, mut unknown) = (Vec::new(), Vec::new());
        for name in names {
            match find_cop(name, &self.config) {
                Ok(cop) => cops.push(cop),
                Err(message) if self.is_broken => unknown.push(format!(
                    "{message}{POINTER}It may come from config, which can't be read: {}",
                    self.unread.as_deref().unwrap_or_default()
                )),
                // RuboCop can read the config, and has the cop if it exists.
                Err(_) if self.unread.is_some() => {
                    let why = self.unread.clone().unwrap_or_default();
                    return Err(Stop::HandOver(format!(
                        "{name} isn't one of RuboCop's own cops, and config can't be read: {why}"
                    )));
                }
                Err(message) => unknown.push(message),
            }
        }
        Ok((cops, unknown))
    }
}

fn plain(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}

fn base(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// The cop's full name, for one written in any case, with underscores, or
/// without a department if that leaves one cop.
pub(super) fn find_cop(name: &str, config: &Config) -> Result<String, String> {
    let registry = config.registry();
    if registry.index(name).is_some() {
        return Ok(name.into());
    }
    if registry.is_department(name) {
        let example = registry.in_department(name).next().unwrap_or_default();
        return Err(format!(
            "{name} is a department, not a cop. Name one of its cops, such as {example}."
        ));
    }
    let matching = |part: fn(&str) -> &str, of: &str| -> Vec<&str> {
        let wanted = plain(of);
        let names = registry.names();
        names.filter(|cop| plain(part(cop)) == wanted).collect()
    };
    if let [cop] = matching(|cop| cop, name)[..] {
        return Ok(cop.into());
    }
    let same_base = matching(base, base(name));
    if !name.contains('/') {
        match same_base[..] {
            [] => {}
            [cop] => return Ok(cop.into()),
            _ => {
                let cops = same_base.join(", ");
                return Err(format!("Several cops are called {name}. Name one: {cops}."));
            }
        }
    }
    Err(with_advice(
        format!("Unrecognized cop: {name}."),
        name,
        config,
    ))
}

/// What the unknown `name` may have meant, after RuboCop's words for it.
pub(super) fn with_advice(message: String, name: &str, config: &Config) -> String {
    let registry = config.registry();
    let close = registry.similar(name);
    let mut namesakes: Vec<&str> = registry.names().collect();
    namesakes.retain(|cop| plain(base(cop)) == plain(base(name)) && !close.contains(cop));
    let message = with_hint(message, &close);
    let ours = if let Some(moved) = config.advice_on_old_name(name) {
        moved
    } else if !namesakes.is_empty() {
        let has = if namesakes.len() == 1 { "has" } else { "have" };
        format!("{} {has} that name.", namesakes.join(", "))
    } else if !close.is_empty() {
        return message;
    } else {
        let close = similar_bases(base(name), registry);
        if !close.is_empty() {
            format!("Did you mean {}?", close.join(", "))
        } else if let about = cops_about(name, config)
            && !about.is_empty()
        {
            format!("Cops about that: {}", about.join(", "))
        } else if config.may_have_unknown_cops() {
            format!(
                "Config loads Ruby code that may define it in a way that rustycop can't read: \
                 `rubocop --explain {name}` runs that code."
            )
        } else {
            "`rustycop --show-cops` lists them all.".into()
        }
    };
    format!("{message}{POINTER}{ours}")
}

/// Cops whose description has `word`, for who knows the topic but not the name.
fn cops_about<'a>(word: &str, config: &'a Config) -> Vec<&'a str> {
    let singular = |word: &str| word.trim_end_matches('s').to_string();
    let word = singular(&word.to_lowercase());
    let about = |cop: &&str| {
        let description = config.for_cop(cop).get("Description").map(Value::to_string);
        let description = description.unwrap_or_default().to_lowercase();
        let mut words = description.split(|c: char| !c.is_alphanumeric());
        words.any(|other| singular(other) == word)
    };
    config.registry().names().filter(about).collect()
}

/// Cops whose name after the department is close to `name`.
fn similar_bases<'a>(name: &str, registry: &'a Registry) -> Vec<&'a str> {
    let close = similar(name, registry.names().map(base));
    let mut cops: Vec<&str> = Vec::new();
    for cop in close.iter().flat_map(|close| {
        let names = registry.names();
        names.filter(move |cop| base(cop) == *close)
    }) {
        if !cops.contains(&cop) {
            cops.push(cop);
        }
    }
    cops.truncate(5);
    cops
}

struct Cop<'a> {
    name: &'a str,
    project: &'a Project,
    /// Without its department's settings, as RuboCop shows them.
    settings: Map,
    /// The comment above its class.
    comment: Vec<String>,
    /// `None` if only running it could tell.
    corrects: Option<bool>,
    /// Where its class is, unless it is one of RuboCop's.
    source: Option<Place>,
}

impl<'a> Cop<'a> {
    fn new(name: &'a str, project: &'a Project) -> Self {
        let config = &project.config;
        let info = config.registry().info(name);
        let mut cop = Self {
            name,
            project,
            settings: config.for_cop(name),
            comment: Vec::new(),
            corrects: info.and_then(|info| info.corrects),
            source: None,
        };
        let Some(origin) = info.and_then(|info| info.origin.as_deref()) else {
            cop.comment = own_comment(name).map(str::to_string).collect();
            return cop;
        };
        if let Some(found) = find_ruby_cop(origin, name) {
            cop.corrects = Some(found.corrects);
            let text = std::fs::read(&found.file).unwrap_or_default();
            cop.comment = comment_above(&String::from_utf8_lossy(&text), found.line);
            cop.source = Some(Place {
                path: found.file,
                line: found.line as u64,
            });
        }
        cop
    }

    fn setting(&self, key: &str) -> Option<&Value> {
        self.settings.get(key)
    }

    /// `CopExplanation#lines`
    fn rubocop_sections(&self) -> Vec<Section> {
        let description = self.setting("Description").map(Value::to_list);
        let description = description.unwrap_or_default();
        let description: Vec<String> = description
            .iter()
            .flat_map(|text| split_lines(&text.to_string()))
            .collect();
        let mut sections = vec![
            (self.name.to_string(), Vec::new()),
            (String::new(), description.clone()),
            ("Properties".into(), self.properties()),
        ];
        for (title, mut body) in documentation(&self.comment) {
            if title == "Details" {
                body.retain(|line| !description.contains(line));
            }
            sections.push((title, strip_blank(&body).to_vec()));
        }
        let mut keys: Vec<&str> = self.settings.keys().collect();
        keys.retain(|key| !METADATA.contains(key));
        keys.sort_unstable();
        let shown = |key| format!("{key}: {}", join_values(&self.settings.get(key)));
        let configuration = keys.into_iter().map(shown).collect();
        sections.push(("Configuration".into(), configuration));

        let config = &self.project.config;
        let mut references = links(config, self.name, &self.settings);
        references.extend(docs_url(self.name, config));
        sections.push(("References".into(), references));
        sections
    }

    fn properties(&self) -> Vec<String> {
        let or_true = |key| self.setting(key).map_or("true".into(), Value::to_string);
        let mut lines = vec![
            format!("Enabled:     {}", or_true("Enabled")),
            format!("Safe:        {}", or_true("Safe")),
            format!("Autocorrect: {}", self.autocorrect()),
        ];
        for (label, key) in [
            ("Added:       ", "VersionAdded"),
            ("Changed:     ", "VersionChanged"),
        ] {
            let version = self.setting(key).filter(|version| version.is_truthy());
            lines.extend(version.map(|version| format!("{label}{version}")));
        }
        for (label, key) in [("Applies to:  ", "Include"), ("Excludes:    ", "Exclude")] {
            let patterns = self.patterns(self.setting(key));
            if !patterns.is_empty() {
                lines.push(format!("{label}{}", patterns.join(", ")));
            }
        }
        lines
    }

    fn patterns(&self, list: Option<&Value>) -> Vec<String> {
        let list = list.map(Value::to_list).unwrap_or_default();
        let list = list.iter().filter(|pattern| **pattern != Value::Null);
        list.map(|pattern| match pattern {
            Value::Str(path) => self.project.env.smart(path),
            other => other.inspect(),
        })
        .collect()
    }

    fn autocorrect(&self) -> String {
        let Some(corrects) = self.corrects else {
            return "not known, as its source wasn't found".into();
        };
        if !corrects {
            return "not supported".into();
        }
        let options = self.project.config.options(self.name);
        let mode = options.get("AutoCorrect").map(Value::to_string);
        let is_contextual = match mode.as_deref() {
            None | Some("always" | "true") => false,
            Some("contextual") => true,
            _ => return "disabled".into(),
        };
        let is_on = |key| options.get(key).is_none_or(Value::is_truthy);
        let description = match is_on("Safe") && is_on("SafeAutoCorrect") {
            true => "safe, applied by -a",
            false => "unsafe, applied by -A only",
        };
        match is_contextual {
            true => format!("{description}, but through LSP or MCP only on request"),
            false => description.into(),
        }
    }

    /// What is true here, and what to type next.
    fn project_sections(
        &self,
        options: &Options,
        linter: &dyn Linter,
        links: &Links,
    ) -> [Section; 2] {
        let Project {
            config,
            env,
            unread,
            other_version,
            ..
        } = self.project;
        let at = |place: &Place| links.place(place, env);
        let mut here = Vec::new();
        let mut next = Vec::new();
        let origins = Origins::of(config);
        if let Some(why) = unread {
            here.push("Runs:        not known; above are RuboCop's defaults".into());
            here.extend(because(why));
        } else {
            let decision = origins.decision(self.name, &options.selection);
            let wrong_ruby = origins.wrong_ruby(self.name).filter(|_| decision.on);
            let is_on = decision.on && wrong_ruby.is_none();
            let (why, place) = match wrong_ruby {
                Some(why) => (why, None),
                None => (decision.why, decision.at),
            };
            let answer = if is_on { "yes" } else { "no" };
            let place = place.map_or(String::new(), |place| format!(", {}", at(&place)));
            here.push(format!("Runs:        {answer}, {why}{place}"));
            next = self.next_steps(&origins, is_on, links);
        }
        let runner = match other_version {
            Some(version) => format!(
                "RuboCop {version}, which this project has; what is said here is {RUBOCOP_VERSION}'s"
            ),
            None if linter.has(self.name) => "rustycop".into(),
            None => {
                let root = options.cache_root.as_deref();
                let verdicts = latest_verdicts(config, env, options.cache, root);
                let known = verdicts.and_then(|verdicts| verdicts.describe(self.name));
                known.unwrap_or_else(|| "RuboCop, which rustycop starts for it".into())
            }
        };
        here.push(format!("Run by:      {runner}"));
        if let Some(source) = &self.source {
            here.push(format!("Defined in:  {}", at(source)));
        }
        if unread.is_none() {
            let settings = origins.settings(self.name);
            for (i, setting) in settings.iter().enumerate() {
                let label = if i == 0 { "Settings:" } else { "" };
                let places: Vec<String> = match &setting.gem {
                    Some(gem) => vec![format!("the default of {gem}")],
                    None => setting.places.iter().map(at).collect(),
                };
                let places = places.join(" and ");
                here.push(format!("{label:<12} {}, {places}", self.shown(setting)));
            }
            if settings.is_empty() && origins.has_file() {
                here.push("Settings:    the defaults".into());
            }
        }
        [
            ("In this project".into(), here),
            ("What to type".into(), next),
        ]
    }

    fn shown(&self, setting: &Setting) -> String {
        const FEW: usize = 3;
        let name = &setting.name;
        let items = self.patterns(Some(&setting.value));
        if setting.value.as_list().is_some() && items.len() > FEW {
            return format!("{name}: {} entries", items.len());
        }
        let value = match &setting.value {
            Value::List(_) if items.is_empty() => "none".into(),
            Value::List(_) => items.join(", "),
            value => value.to_string(),
        };
        let default = setting.default.as_ref();
        let default = default.filter(|default| **default != setting.value);
        match default {
            Some(default) if default.as_list().is_none() && *default != Value::Null => {
                format!("{name}: {value} (default: {default})")
            }
            _ => format!("{name}: {value}"),
        }
    }

    fn next_steps(&self, origins: &Origins<'_>, is_on: bool, links: &Links) -> Vec<String> {
        let name = self.name;
        // Neither can be switched off or run on its own.
        if ["Lint/Syntax", "Lint/RedundantCopDisableDirective"].contains(&name) {
            return Vec::new();
        }
        if origins.wrong_ruby(name).is_some() {
            return Vec::new();
        }
        let set = format!("`Enabled: {}`", !is_on);
        let in_config = match origins.section(name) {
            Some(section) => format!(
                "set {set} under {}",
                links.place(&section, &self.project.env)
            ),
            None => {
                let file = match origins.has_file() {
                    true => self.project.config.smart_path(),
                    false => "a new file .rubocop.yml".into(),
                };
                format!("add to {file}:  {name}: {{Enabled: {}}}", !is_on)
            }
        };
        if !is_on {
            return vec![
                format!("Try it:      rustycop --only {name}"),
                format!("Switch on:   {in_config}"),
            ];
        }
        let autocorrect = self.autocorrect();
        let flag = match autocorrect.split(',').next() {
            Some("safe") => Some("-a"),
            Some("unsafe") => Some("-A"),
            _ => None,
        };
        let mut steps = Vec::new();
        steps.extend(flag.map(|flag| format!("Correct:     rustycop {flag} --only {name}")));
        steps.push(format!(
            "Allow once:  # rubocop:disable {name}  (at the end of the line)"
        ));
        steps.push(format!("Switch off:  {in_config}"));
        steps
    }
}

/// The lines of a problem with config.
fn because(why: &str) -> impl Iterator<Item = String> {
    let lines = why.lines().filter(|line| !line.is_empty()).enumerate();
    lines.map(|(i, line)| {
        let label = if i == 0 { "Because:" } else { "" };
        format!("{label:<12} {}", line.trim_start_matches(&POINTER[1..]))
    })
}

/// Who set a pattern: the place in config, or whose default it is.
fn who_set(
    (section, key, value): (&str, &str, &Value),
    origins: &Origins<'_>,
    links: &Links,
    env: &Env,
) -> String {
    match origins.item(section, key, value) {
        Ok(place) => links.place(&place, env),
        Err(gem) => format!("the default of {}", gem.unwrap_or("RuboCop")),
    }
}

/// Nothing for a section without lines, except the first, which is the name.
fn write_section(
    title: &str,
    body: &[String],
    is_inside: bool,
    out: &mut dyn Write,
    links: &Links,
) -> Result<(), Stop> {
    if !is_inside {
        writeln!(out, "{title}")?;
        return Ok(());
    }
    if body.is_empty() {
        return Ok(());
    }
    writeln!(out)?;
    if !title.is_empty() {
        writeln!(out, "{title}\n")?;
    }
    for line in body {
        match line.is_empty() {
            true => writeln!(out)?,
            false if title == "References" => writeln!(out, "  {}", links.url(line))?,
            false => writeln!(out, "  {line}")?,
        }
    }
    Ok(())
}

/// Ruby's `split("\n")`, which drops empty lines at the end.
fn split_lines(text: &str) -> Vec<String> {
    let text = text.trim_end_matches('\n');
    let lines = text.split('\n').map(str::to_string);
    lines.filter(|_| !text.is_empty()).collect()
}

/// Ruby's `join(", ")` for a list, `to_s` for others.
fn join_values(value: &Option<&Value>) -> String {
    fn flatten(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::List(list) => list.iter().for_each(|item| flatten(item, out)),
            Value::Regexp(literal) => out.push(regexp_to_s(literal)),
            value => out.push(value.to_string()),
        }
    }
    let mut out = Vec::new();
    if let Some(value) = value {
        flatten(value, &mut out);
    }
    out.join(", ")
}

fn own_comment(cop: &str) -> impl Iterator<Item = &'static str> {
    let mut lines = DOCS.lines();
    let title = |line: &str| line.strip_prefix("%% ").is_some_and(|name| name == cop);
    lines.find(|line| title(line));
    lines.take_while(|line| !line.starts_with("%% "))
}

/// The comment that ends above a line, counted from 1.
fn comment_above(text: &str, line: usize) -> Vec<String> {
    let lines: Vec<&str> = text.lines().take(line.saturating_sub(1)).collect();
    let comment = lines
        .iter()
        .rev()
        .map_while(|line| line.trim_start().strip_prefix('#'));
    let mut comment: Vec<String> = comment
        .map(|line| line.strip_prefix(' ').unwrap_or(line).to_string())
        .collect();
    comment.reverse();
    comment
}

/// `CopDocumentation#sections`: the text, then one section for each tag.
fn documentation(comment: &[String]) -> Vec<Section> {
    let mut sections: Vec<Section> = vec![("Details".into(), Vec::new())];
    for line in comment {
        match tag(line) {
            Some(title) => sections.push((title, Vec::new())),
            None => sections
                .last_mut()
                .expect("never empty")
                .1
                .push(line.clone()),
        }
    }
    sections
}

/// `@example Foo` is titled `Example: Foo`.
fn tag(line: &str) -> Option<String> {
    let rest = line.strip_prefix('@')?;
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let (name, argument) = rest.split_at(end.unwrap_or(rest.len()));
    let first = name.chars().next()?.to_ascii_uppercase();
    let title = format!("{first}{}", name[1..].to_lowercase());
    Some(match argument.trim_start() {
        "" => title,
        argument => format!("{title}: {argument}"),
    })
}

fn strip_blank(lines: &[String]) -> &[String] {
    let Some(first) = lines.iter().position(|line| !line.is_empty()) else {
        return &[];
    };
    let last = lines.iter().rposition(|line| !line.is_empty());
    &lines[first..=last.unwrap_or(first)]
}

/// `Documentation.url_for`. None for an extension that doesn't name its site.
fn docs_url(cop: &str, config: &Config) -> Option<String> {
    let department = department_of(cop).unwrap_or_default();
    // An empty one counts.
    let setting = |key| {
        let value = config.section(department)?.get(key);
        value
            .filter(|value| value.is_truthy())
            .map(Value::to_string)
    };
    let is_own = config.registry().info(cop)?.origin.is_none();
    let site = setting("DocumentationBaseURL").or_else(|| is_own.then(|| DOCS_URL.into()))?;
    let extension = setting("DocumentationExtension").unwrap_or(".html".into());
    let page = department.to_lowercase().replace('/', "_");
    let anchor = cop.to_lowercase().replace('/', "");
    Some(format!("{site}/cops_{page}{extension}#{anchor}"))
}

/// Links that can be clicked, where the terminal is known to have them.
struct Links {
    enabled: bool,
}

impl Links {
    fn new(env: &Env, is_terminal: bool) -> Self {
        Self {
            enabled: is_terminal && has_links(env),
        }
    }

    fn to(&self, url: &str, text: &str) -> String {
        match self.enabled {
            true => format!("\x1b]8;;{url}\x1b\\{text}\x1b]8;;\x1b\\"),
            false => text.into(),
        }
    }

    fn url(&self, url: &str) -> String {
        match url.contains("://") {
            true => self.to(url, url),
            false => url.into(),
        }
    }

    /// `path:line`, as short as it still opens from here.
    fn place(&self, place: &Place, env: &Env) -> String {
        let text = format!("{}:{}", env.smart(&place.path), place.line);
        let path = place.path.replace('%', "%25").replace(' ', "%20");
        self.to(&format!("file://{path}"), &text)
    }
}

/// Terminals say who they are, not what they can do. Under tmux and screen it
/// depends on a version that they don't tell.
fn has_links(env: &Env) -> bool {
    let is = |name: &str, known: &[&str]| env.var(name).is_some_and(|v| known.contains(&v));
    if env.var("TMUX").is_some() || is("TERM", &["dumb"]) {
        return false;
    }
    let vte = env.var("VTE_VERSION").and_then(|v| v.parse::<u32>().ok());
    is(
        "TERM_PROGRAM",
        &["iTerm.app", "WezTerm", "vscode", "ghostty", "Hyper", "rio"],
    ) || is(
        "TERM",
        &["xterm-kitty", "xterm-ghostty", "alacritty", "foot"],
    ) || env.var("WT_SESSION").is_some()
        || vte.is_some_and(|version| version >= 5000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_only_where_a_terminal_has_them() {
        let env = |name: &str, value: &str| Env {
            cwd: "/p".into(),
            vars: [(name.to_string(), value.to_string())].into(),
        };
        let place = Place {
            path: "/p/a b.yml".into(),
            line: 3,
        };
        let iterm = env("TERM_PROGRAM", "iTerm.app");
        assert_eq!(
            Links::new(&iterm, true).place(&place, &iterm),
            "\x1b]8;;file:///p/a%20b.yml\x1b\\a b.yml:3\x1b]8;;\x1b\\"
        );
        assert_eq!(Links::new(&iterm, false).place(&place, &iterm), "a b.yml:3");
        let plain = env("TERM", "xterm-256color");
        assert_eq!(Links::new(&plain, true).url("https://a.b"), "https://a.b");
    }

    /// Every cop of the registry, so that a new version's text isn't forgotten.
    #[test]
    fn rubocops_own_cops_have_their_comments() {
        let cops = Registry::core();
        let silent = cops.names().filter(|cop| own_comment(cop).count() == 0);
        assert_eq!(silent.collect::<Vec<_>>(), Vec::<&str>::new());
    }
}
