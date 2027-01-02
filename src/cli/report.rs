//! From what the engine found to what formatters print: messages with the cop's
//! name and links, and only the offenses that were asked for.

use super::args::{FailLevel, Options};
use super::lint::{FileReport, Offense};
use crate::config::{Config, CopSet, Map, Value, department_of};
use crate::cop::Severity;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// A file's results, as formatters get them.
#[derive(Debug)]
pub(crate) struct FileResult {
    /// Absolute.
    pub(crate) path: String,
    /// Sorted, with annotated messages.
    pub(crate) offenses: Vec<Offense>,
    pub(crate) text: String,
    pub(crate) errors: Vec<String>,
}

pub(crate) struct Reporter<'a> {
    options: &'a Options,
    fail_level: Severity,
    /// What goes around a cop's messages, by config and cop.
    notes: HashMap<(usize, Arc<str>), (String, String)>,
    /// How many offenses each cop had to show, for `--max-offenses-per-cop`.
    offered: BTreeMap<Arc<str>, usize>,
}

impl<'a> Reporter<'a> {
    /// `config` is the working directory's.
    pub(crate) fn new(options: &'a Options, config: &Config) -> Self {
        Self {
            options,
            fail_level: fail_level(options, config),
            notes: HashMap::new(),
            offered: BTreeMap::new(),
        }
    }

    /// The result to print, and whether the file passes.
    pub(crate) fn file(
        &mut self,
        path: &str,
        cops: &Arc<CopSet>,
        report: FileReport,
    ) -> (FileResult, bool) {
        let mut offenses = report.offenses;
        for offense in &mut offenses {
            let key = (Arc::as_ptr(cops) as usize, offense.cop.clone());
            let options = self.options;
            let (before, after) = self
                .notes
                .entry(key)
                .or_insert_with_key(|(_, cop)| notes(options, &cops.config, cop));
            if !before.is_empty() || !after.is_empty() {
                offense.message = format!("{before}{}{after}", offense.message);
            }
        }
        fn key(o: &Offense) -> (u32, u32, &str, &str, Severity) {
            let at = (o.at.start_line, o.at.start_column);
            (at.0, at.1, &o.cop, &o.message, o.severity)
        }
        offenses.sort_by(|a, b| key(a).cmp(&key(b)));
        // To RuboCop these are equal, whatever their length, and the first one stays.
        offenses.dedup_by(|later, first| key(later) == key(first));
        if !self.options.display_suppressed {
            offenses.retain(|offense| offense.suppressed.is_none());
        }
        if self.options.only_fail_level {
            offenses.retain(|offense| self.fails(offense));
        } else if self.options.only_safe_correctable {
            offenses.retain(|offense| {
                let is_correctable = offense.correctable && offense.suppressed.is_none();
                is_correctable && is_safe_by_default(&cops.config, &offense.cop)
            });
        } else if self.options.only_correctable {
            offenses.retain(|offense| offense.correctable && offense.suppressed.is_none());
        }
        let passes = !offenses.iter().any(|offense| self.fails(offense));
        if let Some(most) = self.options.max_per_cop {
            offenses.retain(|offense| {
                let offered = self.offered.entry(offense.cop.clone()).or_default();
                *offered += 1;
                *offered <= most
            });
        }
        let result = FileResult {
            path: path.into(),
            offenses,
            text: report.text,
            errors: report.errors,
        };
        (result, passes)
    }

    /// What `--max-offenses-per-cop` kept from being shown, in words.
    pub(crate) fn left_out(&self) -> Option<String> {
        let most = self.options.max_per_cop?;
        let over = self.offered.iter().filter(|(_, offered)| **offered > most);
        let (cops, more): (Vec<&str>, Vec<usize>) =
            over.map(|(cop, offered)| (&**cop, offered - most)).unzip();
        (!cops.is_empty()).then(|| {
            format!(
                "{} more offenses were not reported because of --max-offenses-per-cop={most} ({}).",
                more.iter().sum::<usize>(),
                cops.join(", ")
            )
        })
    }

    fn fails(&self, offense: &Offense) -> bool {
        offense.suppressed.is_none()
            && ((offense.corrected.is_none() && offense.severity >= self.fail_level)
                || (self.options.fail_level == Some(FailLevel::Autocorrect) && offense.correctable))
    }
}

/// Whether RuboCop or the cop's plugin has its corrections as safe, whatever the project says.
fn is_safe_by_default(config: &Config, cop: &str) -> bool {
    let defaults = config.default_section(cop);
    let is_on = |key| {
        let value = defaults.and_then(|options| options.get(key));
        value.is_none_or(Value::is_truthy)
    };
    is_on("Safe") && is_on("SafeAutoCorrect")
}

/// The severity from which a run fails, which `-f github` also shows.
pub(crate) fn fail_level(options: &Options, config: &Config) -> Severity {
    if let Some(FailLevel::Severity(severity)) = options.fail_level {
        return severity;
    }
    let configured = config
        .all_cops("FailLevel")
        .filter(|level| level.is_truthy());
    configured
        .and_then(|level| Severity::from_name(&level.to_string()))
        .unwrap_or(Severity::Refactor)
}

/// `MessageAnnotator`, split into what goes before and after the message.
fn notes(options: &Options, config: &Config, cop: &str) -> (String, String) {
    if options.for_rubocop {
        return Default::default();
    }
    let names_cop = options.display_cop_names.unwrap_or_else(|| {
        options.last_format() != Some("json") && config.is_set("DisplayCopNames")
    });
    let before = if names_cop {
        format!("{cop}: ")
    } else {
        String::new()
    };

    let settings = config.options(cop);
    let mut after = String::new();
    if (options.extra_details || config.is_set("ExtraDetails"))
        && let Some(details) = truthy(settings.get("Details"))
    {
        after = format!(" {details}");
    }
    if options.display_style_guide || config.is_set("DisplayStyleGuide") {
        let links = links(config, cop, &settings);
        if !links.is_empty() {
            after.push_str(&format!(" ({})", links.join(", ")));
        }
    }
    (before, after)
}

/// A setting's text, unless it is off or empty.
pub(super) fn truthy(value: Option<&Value>) -> Option<String> {
    let value = value.filter(|value| value.is_truthy());
    value.map(Value::to_string).filter(|text| !text.is_empty())
}

/// `MessageAnnotator#urls`: the style guide, and the cop's references.
pub(super) fn links(config: &Config, cop: &str, settings: &Map) -> Vec<String> {
    let department = department_of(cop).and_then(|name| config.section(name));
    let base = department
        .and_then(|options| options.get("StyleGuideBaseURL"))
        .filter(|url| url.is_truthy())
        .or_else(|| config.all_cops("StyleGuideBaseURL"))
        .map(Value::to_string)
        .unwrap_or_default();
    let mut links: Vec<String> = truthy(settings.get("StyleGuide"))
        .map(|url| join_url(&base, &url))
        .into_iter()
        .collect();
    for key in ["References", "Reference"] {
        let urls = settings.get(key).map(Value::to_list).unwrap_or_default();
        let urls = urls.iter().map(Value::to_string);
        links.extend(urls.filter(|url| !url.is_empty()));
    }
    links
}

/// `URI.join`, for the forms that style guide links take.
fn join_url(base: &str, url: &str) -> String {
    if base.is_empty() || url.contains("://") {
        return url.into();
    }
    let base = base.split('#').next().unwrap_or(base);
    if url.starts_with('#') {
        return format!("{base}{url}");
    }
    let host_end = base.find("://").map_or(0, |i| i + 3);
    let path_start = base[host_end..]
        .find('/')
        .map_or(base.len(), |i| host_end + i);
    match url.strip_prefix('/') {
        Some(rest) => format!("{}/{rest}", &base[..path_start]),
        None => {
            let dir = base[path_start..]
                .rfind('/')
                .map_or(base.len(), |i| path_start + i);
            format!("{}/{url}", &base[..dir])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Selection;
    use crate::engine::Location;

    /// The offenses of an example in `Style/CombinableDefined.json`. RuboCop's report of
    /// the same code is in the project `twice` of `tests/fallback/recorded.json`.
    #[test]
    fn equal_offenses_are_reported_once() {
        let config = Config::from_yaml("{}").unwrap();
        let cops = Arc::new(CopSet::new(config.clone(), &Selection::default()).unwrap());
        let offense = |length| Offense {
            corrected: None,
            cop: "Style/CombinableDefined".into(),
            message: "Combine nested `defined?` calls.".into(),
            severity: Severity::Convention,
            suppressed: None,
            at: Location {
                start_line: 1,
                start_column: 1,
                last_line: 1,
                last_column: length,
                begin_pos: 0,
                end_pos: length,
            },
            correctable: true,
            correction: None,
        };
        let report = FileReport {
            offenses: vec![offense(62), offense(35)],
            ..FileReport::default()
        };
        let options = Options::default();
        let (file, _) = Reporter::new(&options, &config).file("a.rb", &cops, report);
        let lengths: Vec<_> = file.offenses.iter().map(|o| o.at.length()).collect();
        assert_eq!(lengths, [62]);
    }

    #[test]
    fn links_join_as_urls() {
        assert_eq!(join_url("https://a.b", "#x"), "https://a.b#x");
        assert_eq!(join_url("https://a.b/c/d", "e#x"), "https://a.b/c/e#x");
        assert_eq!(join_url("https://a.b/c/d", "/e"), "https://a.b/e");
        assert_eq!(join_url("https://a.b", "https://c.d/"), "https://c.d/");
        assert_eq!(join_url("", "#x"), "#x");
    }
}
