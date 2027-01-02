//! Which of our cops and formats hold for a RuboCop other than the reference.
//! DESIGN.md D13 has the reasons.

use crate::cli::lint::{FileReport, Linter, Request, SYNTAX, Target};
use crate::config::{CopSet, Env, Gems, PluginConfig, Registry, department_of, ruby_version};
use crate::fallback::Command;
use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
use std::sync::{Arc, LazyLock, OnceLock};

/// The release whose behavior and output we match.
pub(crate) const REFERENCE: &str = "1.93.0";

/// Written by `script/versions.py` from what both versions answered. Cops and
/// formats that are not named have no evidence, or differ.
const TABLE: &str = include_str!("versions.tsv");

/// A RuboCop release that was compared with the reference.
#[derive(Debug)]
pub(crate) struct Version {
    pub(crate) number: &'static str,
    /// Kinds and names of the rows that list it.
    same: HashSet<[&'static str; 2]>,
}

impl Version {
    /// `None` without evidence, and for the reference itself.
    pub(crate) fn find(number: &str) -> Option<&'static Self> {
        static ALL: LazyLock<Vec<Version>> = LazyLock::new(|| read(TABLE, REFERENCE));
        ALL.iter().find(|version| version.number == number)
    }

    /// Whether the cop has the reference's code, and gave its answers wherever
    /// it was asked.
    pub(crate) fn has_same_cop(&self, cop: &str) -> bool {
        self.same.contains(&["cop", cop])
    }

    pub(crate) fn has_same_format(&self, name: &str) -> bool {
        self.same.contains(&["format", name])
    }

    /// Whether its JSON is the reference's without the corrections and errors,
    /// which came with 1.92.0.
    pub(crate) fn has_plain_json(&self) -> bool {
        self.has_same_format("json without corrections")
    }
}

/// A linter with no more than what holds for a version.
pub(crate) struct Like<'a> {
    pub(crate) version: &'a Version,
    pub(crate) linter: &'a dyn Linter,
}

impl Linter for Like<'_> {
    /// Cops of plugins don't come with RuboCop, and hold for any. Whether a file
    /// parses is for both to say, see `fallback`.
    fn has(&self, cop: &str) -> bool {
        static CORE: LazyLock<Registry> = LazyLock::new(Registry::core);
        let holds = |cop| self.version.has_same_cop(cop) || CORE.index(cop).is_none();
        self.linter.has(cop) && (cop == SYNTAX || holds(cop))
    }

    fn plugins(&self) -> Arc<[PluginConfig]> {
        self.linter.plugins()
    }

    fn release_of(&self, cop: &str) -> Option<Release<'_>> {
        self.linter.release_of(cop)
    }

    fn lint(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String> {
        let targets = only_cops_of(self, targets);
        self.linter.lint(&targets, request, each)
    }
}

/// The targets without the cops that `linter` lacks. Those are not even built: they may
/// not know their settings here.
fn only_cops_of(linter: &dyn Linter, targets: &[Target]) -> Vec<Target> {
    let mut sets: HashMap<*const CopSet, Arc<CopSet>> = HashMap::new();
    let fewer = |target: &Target| {
        let fewer = || Arc::new(target.cops.retain(|cop| linter.has(cop)));
        let key = Arc::as_ptr(&target.cops);
        Target {
            cops: sets.entry(key).or_insert_with(fewer).clone(),
            ..target.clone()
        }
    };
    targets.iter().map(fewer).collect()
}

/// A gem with cops of which we have some. The one list of them: tests ask it, and say what else a gem needs.
struct Gem {
    name: &'static str,
    department: &'static str,
    /// The release that ours are like.
    reference: &'static str,
    /// As `TABLE`, for that release with the reference RuboCop. Versions are those of
    /// both, as in `3.11.0+1.93.0`.
    table: &'static str,
    /// What its cops say of themselves, see `tests/config/cops.rb`.
    cops: &'static str,
}

const GEMS: [Gem; 3] = [
    Gem {
        name: "rubocop-performance",
        department: "Performance",
        reference: "1.27.0",
        table: include_str!("versions/rubocop-performance.tsv"),
        cops: include_str!("gems/rubocop-performance.tsv"),
    },
    Gem {
        name: "rubocop-rails",
        department: "Rails",
        reference: "2.38.0",
        table: include_str!("versions/rubocop-rails.tsv"),
        cops: include_str!("gems/rubocop-rails.tsv"),
    },
    Gem {
        name: "rubocop-rspec",
        department: "RSpec",
        reference: "3.12.0",
        table: include_str!("versions/rubocop-rspec.tsv"),
        cops: include_str!("gems/rubocop-rspec.tsv"),
    },
];

/// The gems' names, in order.
pub fn gems() -> impl Iterator<Item = &'static str> {
    GEMS.iter().map(|gem| gem.name)
}

/// A cop of a gem, as the gem's reference describes it.
#[derive(Debug)]
pub(crate) struct GemCop {
    pub(crate) name: &'static str,
    pub(crate) min_ruby: Option<(u8, u8)>,
    pub(crate) max_ruby: Option<(u8, u8)>,
    /// What the project's lockfile must have for it, as `railties >= 5.0`.
    pub(crate) needs: &'static str,
    /// The cops that don't correct in the same round.
    pub(crate) apart: Vec<&'static str>,
}

/// Those of all gems, ours or not.
pub(crate) fn gem_cops() -> impl Iterator<Item = GemCop> {
    let lines = GEMS.iter().flat_map(|gem| gem.cops.lines());
    lines.map(|line| {
        let fields: Vec<&str> = line.split('\t').collect();
        let [name, _, min, max, needs, apart] = fields[..] else {
            unreachable!("a line of tests/config/cops.rb: {line}");
        };
        GemCop {
            name,
            min_ruby: ruby_version(min),
            max_ruby: ruby_version(max),
            needs,
            apart: apart.split_whitespace().collect(),
        }
    })
}

/// Where the project has a cop from, for a cop of ours that is not RuboCop's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Release<'a> {
    pub(crate) gem: &'static str,
    pub(crate) version: &'a str,
}

/// Which of our cops of a gem hold in a project, by the releases that it has of the gem
/// and of RuboCop.
enum Holds {
    All { version: String },
    Some { version: String, like: Version },
    None,
}

impl Gem {
    fn in_project(&self, env: &Env) -> Holds {
        let Some(version) = Gems::new(env).release(self.name) else {
            return Holds::None;
        };
        let command = Command::find(env);
        let rubocop = command.other_version().unwrap_or(REFERENCE);
        if version == self.reference && rubocop == REFERENCE {
            return Holds::All { version };
        }
        let both = format!("{version}+{rubocop}");
        let mut known = read(self.table, &self.both()).into_iter();
        match known.find(|like| like.number == both) {
            Some(like) => Holds::Some { version, like },
            None => Holds::None,
        }
    }

    fn both(&self) -> String {
        format!("{}+{REFERENCE}", self.reference)
    }
}

/// A linter whose cops of other gems run only where they hold.
pub(crate) struct WithGems<'a> {
    linter: &'a dyn Linter,
    env: &'a Env,
    /// As `GEMS`, for what has been asked.
    holds: [OnceLock<Holds>; GEMS.len()],
}

impl<'a> WithGems<'a> {
    pub(crate) fn new(linter: &'a dyn Linter, env: &'a Env) -> Self {
        Self {
            linter,
            env,
            holds: Default::default(),
        }
    }

    /// `None` for cops that come with RuboCop, and for those of a plugin for rustycop.
    fn gem(&self, cop: &str) -> Option<(&'static Gem, &Holds)> {
        let department = department_of(cop)?;
        let place = GEMS.iter().position(|gem| gem.department == department)?;
        let plugins = self.linter.plugins();
        let mut theirs = plugins.iter().flat_map(|plugin| &plugin.cops);
        if theirs.any(|(name, _)| name == cop) {
            return None;
        }
        let holds = self.holds[place].get_or_init(|| GEMS[place].in_project(self.env));
        Some((&GEMS[place], holds))
    }
}

impl Linter for WithGems<'_> {
    fn has(&self, cop: &str) -> bool {
        self.linter.has(cop)
            && match self.gem(cop) {
                Some((_, Holds::Some { like, .. })) => like.has_same_cop(cop),
                Some((_, Holds::None)) => false,
                Some((_, Holds::All { .. })) | None => true,
            }
    }

    fn plugins(&self) -> Arc<[PluginConfig]> {
        self.linter.plugins()
    }

    fn release_of(&self, cop: &str) -> Option<Release<'_>> {
        let (gem, holds) = self.gem(cop)?;
        match holds {
            Holds::All { version } | Holds::Some { version, .. } => Some(Release {
                gem: gem.name,
                version,
            }),
            Holds::None => None,
        }
    }

    fn lint(
        &self,
        targets: &[Target],
        request: &Request,
        each: &mut dyn FnMut(usize, FileReport) -> ControlFlow<()>,
    ) -> Result<(), String> {
        let lacks = |target: &Target| {
            let mut cops = target.cops.config.registry().names();
            cops.any(|cop| self.linter.has(cop) && !self.has(cop))
        };
        // Files mostly share a config.
        let is_first = |i: usize| i == 0 || !Arc::ptr_eq(&targets[i].cops, &targets[i - 1].cops);
        if (0..targets.len()).any(|i| is_first(i) && lacks(&targets[i])) {
            return self
                .linter
                .lint(&only_cops_of(self, targets), request, each);
        }
        self.linter.lint(targets, request, each)
    }
}

/// The two fields after `kind`.
fn rows<'t>(table: &'t str, kind: &'t str) -> impl Iterator<Item = [&'t str; 2]> {
    table.lines().filter_map(move |line| {
        let (name, versions) = line
            .strip_prefix(kind)?
            .strip_prefix('\t')?
            .split_once('\t')?;
        Some([name, versions])
    })
}

/// Nothing if the table was made for another reference.
fn read(table: &'static str, reference: &str) -> Vec<Version> {
    if rows(table, "reference").all(|[number, _]| number != reference) {
        return Vec::new();
    }
    rows(table, "version")
        .map(|[number, _]| {
            let named = ["cop", "format"].into_iter().flat_map(|kind| {
                let rows = rows(table, kind);
                rows.filter(|row| row[1].split(' ').any(|version| version == number))
                    .map(move |row| [kind, row[0]])
            });
            let same = named.collect();
            Version { number, same }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::lint::Native;
    use crate::config::{Config, Registry, Selection};

    const SAMPLE: &str = "\
reference\t1.93.0\t-
version\t1.92.0\tevidence
version\t1.91.0\tevidence
cop\tStyle/A\t1.92.0 1.91.0
cop\tStyle/B\t1.92.0
format\temacs\t1.92.0
";

    #[test]
    fn a_cop_holds_only_where_the_table_says_so() {
        let versions = read(SAMPLE, REFERENCE);
        let [new, old] = &versions[..] else {
            panic!("{versions:?}");
        };
        assert!(new.has_same_cop("Style/A") && old.has_same_cop("Style/A"));
        assert!(new.has_same_cop("Style/B") && !old.has_same_cop("Style/B"));
        assert!(!new.has_same_cop("Style/New") && !new.has_same_cop("emacs"));
        assert!(new.has_same_format("emacs") && !old.has_same_format("emacs"));
    }

    #[test]
    fn evidence_against_another_reference_counts_for_nothing() {
        let table = SAMPLE.replace("1.93.0", "1.94.0");
        assert!(read(Box::leak(table.into_boxed_str()), REFERENCE).is_empty());
    }

    #[test]
    fn the_table_is_for_this_reference() {
        let hint = "run script/versions.py for each version, see docs/internal/rubocop-releases.md";
        assert!(!read(TABLE, REFERENCE).is_empty(), "{hint}");
        let core = Registry::core();
        for [cop, versions] in rows(TABLE, "cop") {
            assert!(core.index(cop).is_some(), "{cop}: {hint}");
            for version in versions.split(' ') {
                assert!(Version::find(version).is_some(), "{cop} {version}: {hint}");
            }
        }
    }

    #[test]
    fn the_tables_of_gems_are_for_their_references() {
        let ours = crate::cops::all();
        for gem in &GEMS {
            let known = read(gem.table, &gem.both());
            assert!(!known.is_empty(), "{}", gem.name);
            let prefix = format!("{}/", gem.department);
            assert!(ours.iter().any(|cop| cop.name.starts_with(&prefix)));
            for [cop, _] in rows(gem.table, "cop") {
                assert!(cop.starts_with(&prefix), "{cop}");
            }
        }
        let core = Registry::core();
        for cop in ours.iter().filter(|cop| core.index(&cop.name).is_none()) {
            let department = department_of(&cop.name);
            assert!(
                GEMS.iter().any(|gem| Some(gem.department) == department),
                "{} would run whatever the project has",
                cop.name
            );
        }
    }

    /// The conformance test needs the fixtures.
    #[test]
    fn a_gem_is_fuzzed_at_its_reference_and_named_in_the_notice() {
        let lock = include_str!("../script/fuzz/Gemfile.lock");
        let notice = include_str!("../NOTICE.md");
        for gem in &GEMS {
            let locked = format!("\n    {} ({})\n", gem.name, gem.reference);
            assert!(lock.contains(&locked), "script/fuzz/Gemfile: {locked}");
            let heading = format!("\n## {}\n", gem.name);
            assert!(notice.contains(&heading), "NOTICE.md: {heading}");
        }
    }

    #[test]
    fn a_cop_of_a_gem_runs_only_for_releases_that_are_known() {
        let root = format!("/tmp/rustycop-versions-{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let native = Native::new(crate::cops::all());
        let has = |lock: String| {
            std::fs::write(format!("{root}/Gemfile.lock"), lock).unwrap();
            let env = Env {
                cwd: root.clone(),
                vars: Default::default(),
            };
            let linter = WithGems::new(&native, &env);
            assert!(linter.has("Style/Alias"));
            let release = linter.release_of("RSpec/Focus");
            assert_eq!(release.is_some(), linter.has("RSpec/Focus"), "{release:?}");
            linter.has("RSpec/Focus")
        };
        let gems = "GEM\n  remote: https://rubygems.org/\n  specs:\n";
        let releases = |rubocop: &str, rspec: &str| {
            has(format!(
                "{gems}    rubocop ({rubocop})\n    rubocop-rspec ({rspec})\n"
            ))
        };
        let found = [
            releases("1.93.0", "3.12.0"),
            releases("1.93.0", "3.11.0"),
            releases("1.93.0", "3.99.0"),
            releases("1.50.0", "3.12.0"),
            has(format!("{gems}    rubocop (1.93.0)\n")),
            has(format!(
                "PATH\n  remote: vendor\n  specs:\n    rubocop-rspec (3.12.0)\n\n{gems}    rubocop (1.93.0)\n"
            )),
        ];
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [true, true, false, false, false, false]);
    }

    /// A cop that is left out may still have found what a comment suppresses.
    #[test]
    fn directives_for_cops_that_are_left_out_stay() {
        let alias = crate::cops::all()
            .into_iter()
            .filter(|cop| cop.name == "Style/Alias");
        let native = Native::new(alias);
        let cops = CopSet::new(Config::from_yaml("").unwrap(), &Selection::default());
        let target = Target {
            path: "/a.rb".into(),
            cops: cops.unwrap().into(),
            text: Some("a # rubocop:disable Style/For\nb # rubocop:disable Style/Alias\n".into()),
        };
        let request = Request {
            check_directives: true,
            ..Request::default()
        };
        let mut found = Vec::new();
        let result = native.lint(
            &only_cops_of(&native, &[target]),
            &request,
            &mut |_, mut report| {
                report.judge_directives(&|cop| native.has(cop), false);
                found.extend(report.offenses.into_iter().map(|offense| offense.message));
                ControlFlow::Continue(())
            },
        );
        result.unwrap();
        assert_eq!(found, ["Unnecessary disabling of `Style/Alias`."]);
    }

    /// `rubocop` hands over in the versions that we know.
    #[test]
    fn the_takeover_knows_the_same_versions() {
        let ruby = include_str!("../lib/rustycop/takeover.rb");
        let rows = TABLE.lines().filter(|line| line.starts_with("version\t"));
        let oldest = rows.filter_map(|line| line.split('\t').nth(1)).next_back();
        for (name, version) in [("OLDEST", oldest.unwrap()), ("REFERENCE", REFERENCE)] {
            assert!(
                ruby.contains(&format!("{name} = \"{version}\"\n")),
                "{name}"
            );
        }
    }
}
