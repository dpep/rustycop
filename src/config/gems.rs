//! Gem versions, `Gemfile.lock`, and where gems are installed, without Ruby.

use super::glob::{dir_glob, entries};
use super::origin::POINTER;
use super::paths::{Env, basename, dirname, exists, expand_from, find_upwards, join};
use indexmap::IndexMap;
use std::cmp::Ordering;

/// `Gem::Version`.
#[derive(Clone, Debug)]
pub(crate) struct GemVersion(Vec<Segment>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Segment {
    Number(u64),
    /// Makes it a prerelease, which sorts before the release.
    Word(String),
}

impl GemVersion {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let valid = text.is_empty()
            || (text.starts_with(|c: char| c.is_ascii_digit())
                && text.split(['.', '-']).all(|part| {
                    !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric())
                }));
        if !valid {
            return None;
        }
        let mut segments = Vec::new();
        for part in text.replace('-', ".pre.").split('.') {
            let mut rest = part;
            while let Some(first) = rest.chars().next() {
                let digits = first.is_ascii_digit();
                let end = rest
                    .find(|c: char| c.is_ascii_digit() != digits)
                    .unwrap_or(rest.len());
                segments.push(if digits {
                    Segment::Number(rest[..end].parse().ok()?)
                } else {
                    Segment::Word(rest[..end].into())
                });
                rest = &rest[end..];
            }
        }
        if segments.is_empty() {
            segments.push(Segment::Number(0));
        }
        Some(Self(segments))
    }

    fn number(&self, i: usize) -> u64 {
        match self.0.get(i) {
            Some(Segment::Number(n)) => *n,
            _ => 0,
        }
    }

    /// `8.1.4` as 8.1. Ruby goes through a float, so 8.10 becomes 8.1.
    pub(crate) fn major_minor(&self) -> f64 {
        let text = format!("{}.{}", self.number(0), self.number(1));
        text.parse().unwrap_or(0.0)
    }

    /// The first version `~>` excludes: 2.3.1 gives 2.4.
    fn bump(&self) -> Self {
        let mut numbers: Vec<_> = (0..)
            .map_while(|i| match self.0.get(i) {
                Some(Segment::Number(n)) => Some(*n),
                _ => None,
            })
            .collect();
        if numbers.len() > 1 {
            numbers.pop();
        }
        if let Some(last) = numbers.last_mut() {
            *last += 1;
        }
        Self(numbers.into_iter().map(Segment::Number).collect())
    }

    fn release(&self) -> Self {
        let numbers = self.0.iter().map_while(|s| match s {
            Segment::Number(_) => Some(s.clone()),
            Segment::Word(_) => None,
        });
        Self(numbers.collect())
    }
}

impl Ord for GemVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        for i in 0..self.0.len().max(other.0.len()) {
            let zero = Segment::Number(0);
            let order = match (
                self.0.get(i).unwrap_or(&zero),
                other.0.get(i).unwrap_or(&zero),
            ) {
                (Segment::Number(a), Segment::Number(b)) => a.cmp(b),
                (Segment::Word(a), Segment::Word(b)) => a.cmp(b),
                (Segment::Word(_), Segment::Number(_)) => Ordering::Less,
                (Segment::Number(_), Segment::Word(_)) => Ordering::Greater,
            };
            if order.is_ne() {
                return order;
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for GemVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for GemVersion {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for GemVersion {}

/// `Gem::Requirement`: whether `version` satisfies every requirement. `None`
/// if one is not valid.
pub(crate) fn satisfies<S: AsRef<str>>(requirements: &[S], version: &GemVersion) -> Option<bool> {
    let mut all = true;
    for requirement in requirements {
        let text = requirement.as_ref().trim();
        let operators = [">=", "<=", "~>", "!=", "=", ">", "<"];
        let operator = operators.iter().find(|op| text.starts_with(**op));
        let wanted = GemVersion::parse(&text[operator.map_or(0, |op| op.len())..])?;
        all &= match operator.copied().unwrap_or("=") {
            "=" => *version == wanted,
            "!=" => *version != wanted,
            ">" => *version > wanted,
            "<" => *version < wanted,
            ">=" => *version >= wanted,
            "<=" => *version <= wanted,
            _ => *version >= wanted && version.release() < wanted.bump(),
        };
    }
    Some(all)
}

#[derive(Debug, Default)]
pub(crate) struct Lockfile {
    /// Every locked gem, in file order.
    pub(crate) gems: IndexMap<String, LockedGem>,
    /// Names the Gemfile lists.
    pub(crate) dependencies: Vec<String>,
    /// Names that locked gems depend on.
    pub(crate) transitive: Vec<String>,
    dir: String,
}

#[derive(Clone, Debug)]
pub(crate) struct LockedGem {
    pub(crate) version: String,
    source: GemSource,
}

#[derive(Clone, Debug)]
enum GemSource {
    Rubygems,
    Git { remote: String, revision: String },
    Path { remote: String },
}

impl Lockfile {
    pub(crate) fn read(path: &str) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        Some(Self::parse(&text, dirname(path)))
    }

    fn parse(text: &str, dir: &str) -> Self {
        let mut lock = Self {
            dir: dir.into(),
            ..Self::default()
        };
        let mut section = "";
        let (mut remote, mut revision) = (String::new(), String::new());
        for line in text.lines() {
            let body = line.trim_start();
            let indent = line.len() - body.len();
            if body.is_empty() {
                continue;
            }
            if indent == 0 {
                section = body.trim_end();
                continue;
            }
            let (name, detail) = body.split_once(' ').unwrap_or((body, ""));
            match (section, indent) {
                ("GEM" | "GIT" | "PATH", 2) => match name {
                    "remote:" => remote = detail.trim().into(),
                    "revision:" => revision = detail.trim().into(),
                    _ => {}
                },
                ("GEM" | "GIT" | "PATH", 4) => {
                    let version = detail.trim_matches(['(', ')']);
                    // A platform follows a dash: `2.3.0-arm64-darwin`.
                    let version = version.split('-').next().unwrap_or(version);
                    let source = match section {
                        "GIT" => GemSource::Git {
                            remote: remote.clone(),
                            revision: revision.clone(),
                        },
                        "PATH" => GemSource::Path {
                            remote: remote.clone(),
                        },
                        _ => GemSource::Rubygems,
                    };
                    lock.gems.entry(name.into()).or_insert(LockedGem {
                        version: version.into(),
                        source,
                    });
                }
                ("GEM" | "GIT" | "PATH", 6) => {
                    lock.transitive.push(name.trim_end_matches('!').into());
                }
                ("DEPENDENCIES", 2) => lock.dependencies.push(name.trim_end_matches('!').into()),
                _ => {}
            }
        }
        lock
    }

    pub(crate) fn version(&self, gem: &str) -> Option<GemVersion> {
        GemVersion::parse(&self.gems.get(gem)?.version)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InstalledGem {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) dir: String,
    /// Declares `default_lint_roller_plugin`.
    pub(crate) is_plugin: bool,
}

/// Finds installed gems, in the version the project locks.
#[derive(Debug)]
pub(crate) struct Gems {
    pub(crate) lockfile: Option<Lockfile>,
    homes: Vec<String>,
}

/// The lockfile of the bundle that covers the working directory.
pub(crate) fn locked_gems(env: &Env) -> Option<Lockfile> {
    Lockfile::read(&lockfile_path(env)?)
}

pub(crate) fn lockfile_path(env: &Env) -> Option<String> {
    match env.var("BUNDLE_GEMFILE").filter(|path| !path.is_empty()) {
        Some(gemfile) => {
            let gemfile = env.expand(gemfile);
            Some(match gemfile.strip_suffix("gems.rb") {
                Some(stem) => format!("{stem}gems.locked"),
                None => format!("{gemfile}.lock"),
            })
        }
        None => find_upwards("Gemfile.lock", &env.cwd, None)
            .or_else(|| find_upwards("gems.locked", &env.cwd, None)),
    }
}

impl Gems {
    pub(crate) fn new(env: &Env) -> Self {
        let lockfile = lockfile_path(env);
        let root = lockfile.as_deref().map_or(env.cwd.as_str(), dirname);
        Self {
            homes: gem_homes(env, root),
            lockfile: lockfile.as_deref().and_then(Lockfile::read),
        }
    }

    /// `Ok(None)` if no version is installed; an error if the locked one isn't.
    pub(crate) fn find(&mut self, name: &str, env: &Env) -> Result<Option<InstalledGem>, String> {
        if let Some(gem) = self.search(name) {
            return Ok(Some(gem));
        }
        // Only Ruby knows a setup we don't recognise. Slow, so last.
        for home in ruby_gem_path(env) {
            if !self.homes.contains(&home) {
                self.homes.push(home);
            }
        }
        if let Some(gem) = self.search(name) {
            return Ok(Some(gem));
        }
        match self.locked(name) {
            Some(locked) => Err(format!(
                "Unable to find gem {name} {}, which the lockfile names{POINTER}{}{POINTER}Looked \
                 in: {}",
                locked.version,
                how_to_get(name, Some(&locked.version), env),
                self.homes.join(", ")
            )),
            None => Ok(None),
        }
    }

    /// The version that the project loads, if it is a release from rubygems.org. A checkout
    /// may hold anything under the same number.
    pub(crate) fn release(&self, name: &str) -> Option<String> {
        match self.locked(name) {
            Some(locked) => {
                let is_release = matches!(locked.source, GemSource::Rubygems);
                is_release.then(|| locked.version.clone())
            }
            None => Some(self.search(name)?.version),
        }
    }

    /// The directory of the locked version, if it is such a release and installed.
    pub(crate) fn locked_release(&mut self, name: &str, env: &Env) -> Option<String> {
        let source = &self.locked(name)?.source;
        if !matches!(source, GemSource::Rubygems) {
            return None;
        }
        Some(self.find(name, env).ok()??.dir)
    }

    fn locked(&self, name: &str) -> Option<&LockedGem> {
        self.lockfile.as_ref()?.gems.get(name)
    }

    fn search(&self, name: &str) -> Option<InstalledGem> {
        let Some(locked) = self.locked(name) else {
            return self.newest(name);
        };
        match &locked.source {
            GemSource::Rubygems => self.installed(name, &locked.version),
            GemSource::Git { remote, revision } => {
                let repo = basename(remote).trim_end_matches(".git");
                let short = revision.get(..12).unwrap_or(revision);
                self.homes.iter().find_map(|home| {
                    let dir = format!("{home}/bundler/gems/{repo}-{short}");
                    from_checkout(name, &locked.version, &dir)
                })
            }
            GemSource::Path { remote } => {
                let base = &self.lockfile.as_ref()?.dir;
                from_checkout(name, &locked.version, &expand_from(remote, base))
            }
        }
    }

    fn installed(&self, name: &str, version: &str) -> Option<InstalledGem> {
        let exact = format!("{name}-{version}");
        let with_platform = format!("{exact}-");
        self.homes.iter().find_map(|home| {
            let full_name = if exists(&format!("{home}/gems/{exact}")) {
                exact.clone()
            } else {
                entries(&format!("{home}/gems"))
                    .into_iter()
                    .find(|entry| entry.starts_with(&with_platform))?
            };
            Some(from_home(name, version, home, &full_name))
        })
    }

    fn newest(&self, name: &str) -> Option<InstalledGem> {
        let prefix = format!("{name}-");
        let versions = self.homes.iter().flat_map(|home| {
            entries(&format!("{home}/gems"))
                .into_iter()
                .filter_map(|entry| {
                    let rest = entry.strip_prefix(&prefix)?;
                    let version = rest.split('-').next()?;
                    Some((GemVersion::parse(version)?, version.to_string()))
                })
                .collect::<Vec<_>>()
        });
        let (_, version) = versions.max_by(|a, b| a.0.cmp(&b.0))?;
        self.installed(name, &version)
    }
}

/// What to do about a gem that config names and no version of which is there.
pub(crate) fn how_to_install(name: &str, env: &Env) -> String {
    how_to_get(name, None, env)
}

/// Whether RuboCop is missing because `ruby` isn't the project's, in words.
pub(crate) fn wrong_ruby_for_rubocop(env: &Env) -> Option<String> {
    const NAME: &str = "rubocop";
    let mut gems = Gems::new(env);
    if matches!(gems.find(NAME, env), Ok(Some(_))) {
        return None;
    }
    let version = gems.locked(NAME).map(|gem| gem.version.clone());
    wrong_ruby(NAME, version.as_deref(), env)
}

fn how_to_get(name: &str, version: Option<&str>, env: &Env) -> String {
    wrong_ruby(name, version, env).unwrap_or_else(|| match version {
        Some(_) => "Run `bundle install`.".into(),
        None => {
            format!("Run `gem install {name}`, or add it to the Gemfile and run `bundle install`.")
        }
    })
}

/// A gem that is missing has often been installed for another Ruby than the one
/// that `PATH` finds first.
fn wrong_ruby(name: &str, version: Option<&str>, env: &Env) -> Option<String> {
    let gem = format!("{name}-{}", version.unwrap_or_default());
    let current = ruby_prefixes(env).into_iter().next();
    let is_current = |prefix: &String| Some(prefix) == current.as_ref();
    let wanted = wanted_ruby(env);
    let is_wanted = |prefix: &str| {
        let wanted = wanted.as_ref();
        wanted.is_none_or(|(version, _)| is_ruby(prefix, version))
    };
    let mut others = other_rubies(env);
    others.retain(|prefix| {
        let pattern = format!("{prefix}/lib/ruby/gems/*/gems/{gem}*");
        !is_current(prefix) && is_wanted(prefix) && !dir_glob(&pattern, "/").is_empty()
    });
    // Of several that would do, the very version asked for.
    let exact = |prefix: &&String| wanted.as_ref().is_some_and(|(v, _)| basename(prefix) == v);
    let other = others.iter().find(exact).or(others.last());
    let ruby = match &current {
        Some(prefix) => format!("`ruby` is {}", join(prefix, "bin/ruby")),
        None => "there is no `ruby` in PATH".into(),
    };
    if let Some(other) = other {
        return Some(format!(
            "This is probably the wrong Ruby: {ruby}, and {name} is installed for {other}. \
             Switch to that one, or put {other}/bin first in PATH."
        ));
    }
    let (wanted, file) = wanted?;
    if current.is_some_and(|at| is_ruby(&at, &wanted)) {
        return None;
    }
    Some(format!(
        "This is probably the wrong Ruby: {ruby}, and {file} asks for {wanted}. Switch to it, and \
         run `bundle install` if {name} is still missing."
    ))
}

/// Where version managers keep each Ruby.
fn other_rubies(env: &Env) -> Vec<String> {
    let home = env.home().unwrap_or("/nonexistent");
    let root = env
        .var("RBENV_ROOT")
        .map(|root| format!("{root}/versions/*"));
    let patterns = [
        format!("{home}/.rbenv/versions/*"),
        format!("{home}/.asdf/installs/ruby/*"),
        format!("{home}/.local/share/mise/installs/ruby/*"),
        format!("{home}/.rubies/*"),
        "/opt/rubies/*".into(),
    ];
    let patterns = root.into_iter().chain(patterns);
    patterns
        .flat_map(|pattern| dir_glob(&pattern, "/"))
        .collect()
}

/// The version in `.ruby-version`, and where that file is.
fn wanted_ruby(env: &Env) -> Option<(String, String)> {
    let file = find_upwards(".ruby-version", &env.cwd, None)?;
    let text = std::fs::read_to_string(&file).ok()?;
    let version = text.trim().trim_start_matches("ruby-");
    let is_version = version.starts_with(|c: char| c.is_ascii_digit());
    is_version.then(|| (version.to_string(), env.smart(&file)))
}

/// Whether the Ruby in `prefix` has this version, going by its directories.
fn is_ruby(prefix: &str, version: &str) -> bool {
    let mut parts = version.split('.');
    let series = format!(
        "{}.{}.0",
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or("0")
    );
    exists(&format!("{prefix}/lib/ruby/gems/{series}"))
}

fn from_home(name: &str, version: &str, home: &str, full_name: &str) -> InstalledGem {
    let spec = format!("{home}/specifications/{full_name}.gemspec");
    InstalledGem {
        name: name.into(),
        version: version.into(),
        dir: format!("{home}/gems/{full_name}"),
        is_plugin: declares_plugin(&spec),
    }
}

fn from_checkout(name: &str, version: &str, dir: &str) -> Option<InstalledGem> {
    let spec = ["", "*/", "*/*/"]
        .iter()
        .find_map(|depth| dir_glob(&format!("{dir}/{depth}{name}.gemspec"), "/").pop())?;
    Some(InstalledGem {
        name: name.into(),
        version: version.into(),
        dir: dirname(&spec).into(),
        is_plugin: declares_plugin(&spec),
    })
}

fn declares_plugin(gemspec: &str) -> bool {
    std::fs::read_to_string(gemspec).is_ok_and(|text| text.contains("default_lint_roller_plugin"))
}

/// Directories that hold `gems/` and `specifications/`, best first.
fn gem_homes(env: &Env, root: &str) -> Vec<String> {
    let mut homes = Vec::new();
    let mut add = |home: String| {
        if exists(&join(&home, "gems")) && !homes.contains(&home) {
            homes.push(home);
        }
    };
    if let Some(path) = bundle_path(env, root) {
        dir_glob(&format!("{path}/*/*"), "/")
            .into_iter()
            .rev()
            .for_each(&mut add);
        add(path);
    }
    for var in ["GEM_HOME", "GEM_PATH"] {
        for home in env.var(var).unwrap_or_default().split(':') {
            if !home.is_empty() {
                add(env.expand(home));
            }
        }
    }
    for prefix in ruby_prefixes(env) {
        dir_glob(&format!("{prefix}/lib/ruby/gems/*"), "/")
            .into_iter()
            .for_each(&mut add);
    }
    if let Some(home) = env.home() {
        for pattern in [".gem/ruby/*", ".local/share/gem/ruby/*"] {
            dir_glob(&join(home, pattern), "/")
                .into_iter()
                .rev()
                .for_each(&mut add);
        }
    }
    homes
}

/// Bundler's `path` setting: environment, then project, then user.
fn bundle_path(env: &Env, root: &str) -> Option<String> {
    if let Some(path) = env.var("BUNDLE_PATH").filter(|path| !path.is_empty()) {
        return Some(expand_from(path, root));
    }
    let local = match env.var("BUNDLE_APP_CONFIG") {
        Some(dir) => expand_from(dir, root),
        None => join(root, ".bundle"),
    };
    let user = env.home().map(|home| join(home, ".bundle"));
    [Some(local), user].into_iter().flatten().find_map(|dir| {
        let text = std::fs::read_to_string(join(&dir, "config")).ok()?;
        let line = text.lines().find_map(|l| l.strip_prefix("BUNDLE_PATH:"))?;
        Some(expand_from(line.trim().trim_matches(['"', '\'']), root))
    })
}

/// Ruby installations, the one `ruby` would run first.
fn ruby_prefixes(env: &Env) -> Vec<String> {
    let mut prefixes = Vec::new();
    if let Some(version) = rbenv_version(env) {
        prefixes.push(version);
    }
    for dir in env.var("PATH").unwrap_or_default().split(':') {
        let ruby = join(dir, "ruby");
        if dir.starts_with('/')
            && let Ok(real) = std::fs::canonicalize(&ruby)
        {
            prefixes.push(dirname(dirname(&real.to_string_lossy())).into());
            break;
        }
    }
    prefixes
}

fn rbenv_version(env: &Env) -> Option<String> {
    let root = match env.var("RBENV_ROOT") {
        Some(root) => root.into(),
        None => join(env.home()?, ".rbenv"),
    };
    let path = env.var("PATH").unwrap_or_default();
    let shims = join(&root, "shims");
    if !path.split(':').any(|dir| dir == shims) {
        return None;
    }
    let version = match env.var("RBENV_VERSION") {
        Some(version) => version.into(),
        None => {
            let file = find_upwards(".ruby-version", &env.cwd, None);
            std::fs::read_to_string(file.unwrap_or_else(|| join(&root, "version"))).ok()?
        }
    };
    let version = version.trim().trim_start_matches("ruby-");
    let prefix = format!("{root}/versions/{version}");
    exists(&prefix).then_some(prefix)
}

fn ruby_gem_path(env: &Env) -> Vec<String> {
    let output = std::process::Command::new("ruby")
        .args(["--disable-gems", "-rrubygems", "-e", "puts Gem.path"])
        .current_dir(&env.cwd)
        .env_clear()
        .envs(&env.vars)
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> GemVersion {
        GemVersion::parse(text).unwrap()
    }

    #[test]
    fn versions_order_as_rubygems_does() {
        assert!(version("1.10") > version("1.9"));
        assert!(version("1.0.a") < version("1.0"));
        assert!(version("1.0-rc1") < version("1.0"));
        assert_eq!(version("1.0"), version("1"));
        assert!(GemVersion::parse("x").is_none());
        let ok = |reqs: &[&str], v| satisfies(reqs, &version(v)).unwrap();
        assert!(ok(&["~> 2.3"], "2.99"));
        assert!(!ok(&["~> 2.3"], "3.0"));
        assert!(!ok(&["~> 2.3.1"], "2.4.0"));
        assert!(ok(&[">= 2.5", "< 3"], "2.7.99"));
        assert!(ok(&["2.0"], "2.0.0"));
    }

    #[test]
    fn reads_every_section_of_a_lockfile() {
        let lock = Lockfile::parse(
            "GIT\n  remote: https://github.com/a/my-cops.git\n  revision: 0123456789abcdef\n  specs:\n    my-cops (0.1)\n\n\
             PATH\n  remote: vendor/x\n  specs:\n    x (1.0)\n\n\
             GEM\n  remote: https://rubygems.org/\n  specs:\n    railties (8.0.1)\n      rack (>= 2)\n    rack (3.1)\n    prism (1.0-arm64-darwin)\n\n\
             DEPENDENCIES\n  my-cops!\n  railties (~> 8.0)\n\nRUBY VERSION\n   ruby 3.4.1p0\n",
            "/p",
        );
        assert_eq!(lock.version("railties").unwrap().major_minor(), 8.0);
        assert_eq!(lock.dependencies, ["my-cops", "railties"]);
        assert_eq!(lock.transitive, ["rack"]);
        assert_eq!(lock.gems["prism"].version, "1.0");
        assert!(
            matches!(&lock.gems["my-cops"].source, GemSource::Git { revision, .. } if revision.starts_with("0123"))
        );
        assert!(
            matches!(&lock.gems["x"].source, GemSource::Path { remote } if remote == "vendor/x")
        );
    }

    #[test]
    fn a_missing_gem_tells_of_the_wrong_ruby() {
        let root = format!("/tmp/rustycop-gems-{}", std::process::id());
        let write = |path: &str, text: &str| {
            let path = format!("{root}/{path}");
            std::fs::create_dir_all(dirname(&path)).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("old/bin/ruby", "");
        write("old/lib/ruby/gems/2.6.0/gems/rake-1/x", "");
        write("project/Gemfile.lock", "GEM\n  specs:\n    cops (1.2)\n");
        let vars = [
            ("HOME", format!("{root}/home")),
            ("PATH", format!("{root}/old/bin")),
        ];
        let env = Env {
            cwd: format!("{root}/project"),
            vars: vars.map(|(name, value)| (name.to_string(), value)).into(),
        };
        let complaint = || Gems::new(&env).find("cops", &env).unwrap_err();
        let plain = complaint();
        assert!(plain.contains("  --> Run `bundle install`.\n"), "{plain}");
        assert!(plain.contains("/old/lib/ruby/gems/2.6.0"), "{plain}");

        write("project/.ruby-version", "3.4.1\n");
        let asked = complaint();
        let wrong = "  --> This is probably the wrong Ruby: `ruby` is ";
        assert!(asked.contains(wrong), "{asked}");
        assert!(asked.contains("/old/bin/ruby, and .ruby-version asks for 3.4.1."));

        write(
            "home/.rbenv/versions/3.4.1/lib/ruby/gems/3.4.0/gems/cops-1.2/x",
            "",
        );
        write(
            "home/.rbenv/versions/4.0.1/lib/ruby/gems/4.0.0/gems/cops-1.2/x",
            "",
        );
        let found = complaint();
        write(
            "project/Gemfile.lock",
            "GEM\n  specs:\n    rubocop (1.93.0)\n",
        );
        let rubocop = wrong_ruby_for_rubocop(&env);
        write("old/lib/ruby/gems/2.6.0/gems/rubocop-1.93.0/x", "");
        let installed = wrong_ruby_for_rubocop(&env);
        std::fs::remove_dir_all(&root).unwrap();
        assert!(
            found.contains("versions/3.4.1/bin first in PATH.\n"),
            "{found}"
        );
        assert!(rubocop.unwrap().contains(".ruby-version asks for 3.4.1"));
        assert_eq!(installed, None);
    }
}
