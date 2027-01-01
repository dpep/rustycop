//! Which files to inspect. Follows `TargetFinder`, whose rules differ for a
//! directory, a file named on the command line, and a hidden directory.

use super::glob::{dir_glob, expand_braces, fnmatch};
use super::loader::LoadError;
use super::paths::{basename, extname, relative};
use super::store::ConfigStore;
use super::value::Value;
use super::{Config, PathPattern};
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug, Default)]
pub(crate) struct FindOptions {
    /// Excludes also apply to files named on the command line.
    pub(crate) force_exclusion: bool,
    /// `--only-recognized-file-types`
    pub(crate) only_recognized: bool,
    /// The source comes from stdin, so it is Ruby whatever its path.
    pub(crate) stdin: bool,
    /// Newest first, for `--fail-fast`.
    pub(crate) newest_first: bool,
}

/// An `Include` pattern, and whether a capital letter is written in it.
type Included = (PathPattern, bool);

/// `AllCops` Include and Exclude.
#[derive(Debug, Default)]
pub(super) struct FileRules {
    include: Vec<Included>,
    exclude: Vec<PathPattern>,
    may_include_hidden: bool,
}

impl FileRules {
    pub(super) fn new(
        list: impl Fn(&str) -> Vec<Value>,
        compile: impl Fn(&Value) -> Result<PathPattern, LoadError>,
    ) -> Result<Self, LoadError> {
        let include = |value: &Value| {
            let written = match value {
                Value::Str(pattern) | Value::Regexp(pattern) => pattern.as_str(),
                _ => "",
            };
            let has_capital = written.bytes().any(|byte| byte.is_ascii_uppercase());
            Ok((compile(value)?, has_capital))
        };
        let include: Vec<Included> = list("Include")
            .iter()
            .map(include)
            .collect::<Result<_, LoadError>>()?;
        Ok(Self {
            may_include_hidden: include.iter().any(|(pattern, _)| pattern.may_be_hidden()),
            include,
            exclude: list("Exclude")
                .iter()
                .map(&compile)
                .collect::<Result<_, _>>()?,
        })
    }

    /// Which of the `Exclude` patterns matches.
    pub(super) fn exclude_position(&self, path: &str) -> Option<usize> {
        self.exclude.iter().position(|p| p.matches(path))
    }
}

impl Config {
    /// `path` is absolute here and below.
    pub(crate) fn excludes_file(&self, path: &str) -> bool {
        self.files.exclude_position(path).is_some()
    }

    pub(crate) fn includes_file(&self, path: &str) -> bool {
        self.includes_by(path, |_| true)
    }

    /// `allowed_camel_case_file?`
    pub(crate) fn allows_camel_case_file(&self, path: &str) -> bool {
        extname(path) == ".gemspec" || self.includes_by(path, |has_capital| has_capital)
    }

    fn includes_by(&self, path: &str, counts: impl Fn(bool) -> bool) -> bool {
        let relative = relative(path, &self.base_dir);
        let outside = relative.starts_with("..");
        if relative.starts_with('.') && !outside && !self.files.may_include_hidden {
            return false;
        }
        let mut patterns = self.files.include.iter();
        patterns.any(|(pattern, has_capital)| {
            let absolute = outside || pattern.is_anchored();
            counts(*has_capital) && pattern.matches(if absolute { path } else { &relative })
        })
    }
}

/// The absolute paths to inspect, in RuboCop's order.
pub(crate) fn find_files(
    store: &mut ConfigStore,
    args: &[String],
    options: &FindOptions,
) -> Result<Vec<String>, LoadError> {
    let env = store.env().clone();
    let mut finder = Finder::new(store, options)?;
    if args.is_empty() {
        return finder.in_dir(&env.cwd);
    }
    let mut files = Vec::new();
    let mut seen_args = HashSet::new();
    for arg in args.iter().filter(|arg| seen_args.insert(*arg)) {
        let path = env.expand(arg);
        if std::path::Path::new(&path).is_dir() {
            files.extend(finder.in_dir(&path)?);
        } else {
            finder.named(arg, &mut files)?;
        }
    }
    let mut seen = HashSet::new();
    files.retain(|file| seen.insert(file.clone()));
    Ok(files)
}

/// Why a run without paths doesn't inspect a file.
#[derive(Debug, PartialEq)]
pub(crate) enum NotFound {
    /// By this `AllCops/Exclude` pattern.
    Excluded(Value),
    NotRuby,
}

/// Why a run without paths leaves `path` out. Nothing is known about files
/// outside of the working directory.
pub(crate) fn why_not_found(
    store: &mut ConfigStore,
    path: &str,
) -> Result<Option<NotFound>, LoadError> {
    let base = store.env().cwd.clone();
    if !path.starts_with(&format!("{}/", base.trim_end_matches('/'))) {
        return Ok(None);
    }
    let config = store.for_dir(&base)?;
    Finder::new(store, &FindOptions::default())?.why_not(&config, &base, path)
}

/// Every file in the directories that `find_files` looks through, targets or
/// not.
pub(crate) fn listing(store: &mut ConfigStore, args: &[String]) -> Result<Vec<String>, LoadError> {
    let env = store.env().clone();
    let dirs = match args {
        [] => vec![env.cwd.clone()],
        args => args.iter().map(|arg| env.expand(arg)).collect(),
    };
    let mut files = Vec::new();
    for dir in dirs.iter().filter(|dir| std::path::Path::new(dir).is_dir()) {
        let config = store.for_dir(dir)?;
        files.append(&mut Walk::new(&config, dir).files(dir));
    }
    files.sort_unstable();
    Ok(files)
}

struct Finder<'a> {
    store: &'a mut ConfigStore,
    options: &'a FindOptions,
    /// From the working directory's `AllCops/Include`.
    extensions: Vec<String>,
    names: Vec<String>,
}

impl<'a> Finder<'a> {
    fn new(store: &'a mut ConfigStore, options: &'a FindOptions) -> Result<Self, LoadError> {
        let config = store.for_cwd()?;
        let include = config.all_cops("Include").map(Value::to_list);
        let (extensions, names): (Vec<String>, Vec<String>) = include
            .unwrap_or_default()
            .iter()
            .map(Value::to_string)
            .partition(|pattern| pattern.starts_with("**/*."));
        Ok(Self {
            store,
            options,
            extensions: extensions
                .iter()
                .map(|p| p.replacen("**/*", "", 1))
                .collect(),
            names: names.iter().map(|p| p.replacen("**/", "", 1)).collect(),
        })
    }

    fn in_dir(&mut self, base: &str) -> Result<Vec<String>, LoadError> {
        let config = self.store.for_dir(base)?;
        let mut files = Vec::new();
        for file in Walk::new(&config, base).files(base) {
            if self.why_not(&config, base, &file)?.is_none() {
                files.push(file);
            }
        }
        if self.options.newest_first {
            files.sort_by_cached_key(|file| {
                let modified = std::fs::metadata(file).and_then(|meta| meta.modified());
                let since = modified
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
                std::cmp::Reverse(since.map_or(0, |since| since.as_secs()))
            });
        }
        Ok(files)
    }

    /// Why looking through `base` doesn't give the file.
    fn why_not(
        &mut self,
        config: &Config,
        base: &str,
        file: &str,
    ) -> Result<Option<NotFound>, LoadError> {
        let name = basename(base);
        let in_hidden_dir = name.starts_with('.') && name != "." && name != "..";
        let wanted = if in_hidden_dir {
            self.is_ruby(file)?
        } else if config.excludes_file(file) {
            return Ok(Some(NotFound::Excluded(
                config.excluding(file).unwrap_or(Value::Null),
            )));
        } else {
            let prefix = base.trim_end_matches('/');
            let inside = file.strip_prefix(prefix).unwrap_or(file);
            let hidden = inside.contains("/.");
            (!hidden && self.is_ruby(file)?) || config.includes_file(file)
        };
        Ok((!wanted).then_some(NotFound::NotRuby))
    }

    /// A path that isn't a directory. It counts as Ruby whatever its name.
    fn named(&mut self, arg: &str, files: &mut Vec<String>) -> Result<(), LoadError> {
        let env = self.store.env().clone();
        let paths = if arg.contains('*') {
            dir_glob(arg, &env.cwd)
        } else {
            vec![arg.to_string()]
        };
        let config = self.store.for_cwd()?;
        for path in paths {
            let path = env.expand(&path);
            let strict = self.options.only_recognized || self.options.force_exclusion;
            if strict && !self.is_ruby(&path)? && !config.includes_file(&path) {
                continue;
            }
            if std::path::Path::new(&path).is_dir() {
                continue;
            }
            if self.options.force_exclusion {
                let config = if self.store.ignores_parent_exclusion() {
                    self.store.for_file(&path)?
                } else {
                    config.clone()
                };
                if config.excludes_file(&path) {
                    continue;
                }
            }
            files.push(path);
        }
        Ok(())
    }

    fn is_ruby(&mut self, path: &str) -> Result<bool, LoadError> {
        let extension = extname(path);
        let name = basename(path);
        if self.options.stdin
            || self.extensions.iter().any(|known| known == extension)
            || self.names.iter().any(|known| known == name)
        {
            return Ok(true);
        }
        if !extension.is_empty() {
            return Ok(false);
        }
        let Some(command) = shebang(path) else {
            return Ok(false);
        };
        let config = self.store.for_file(path)?;
        let interpreters = config.all_cops("RubyInterpreters").map(Value::to_list);
        let mut interpreters = interpreters.unwrap_or_default().into_iter();
        Ok(interpreters.any(|interpreter| command.contains(&interpreter.to_string())))
    }
}

/// What follows `#!` in the first line.
fn shebang(path: &str) -> Option<String> {
    let mut line = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    BufReader::new(file).read_until(b'\n', &mut line).ok()?;
    let line = String::from_utf8(line).ok()?;
    Some(line.split_once("#!")?.1.into())
}

/// Patterns for directories that are not entered. This is more than speed: a
/// file below one is never seen, even if an Include names it.
fn pruned_dirs(config: &Config, base: &str) -> Vec<String> {
    let excludes = config.all_cops("Exclude").map(Value::to_list);
    let inside = format!("{base}/");
    let patterns: Vec<String> = excludes
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .filter(|pattern| pattern.ends_with("/**/*"))
        .map(|pattern| pattern.replacen(&inside, "", 1))
        .collect();
    expand_braces(&format!("{base}/{{{}}}", patterns.join(",")))
}

struct Walk {
    pruned: Vec<String>,
}

/// What a directory holds, by path.
#[derive(Default)]
struct Listing {
    files: Vec<String>,
    /// Those to go on with.
    dirs: Vec<String>,
}

impl Walk {
    fn new(config: &Config, base: &str) -> Self {
        Self {
            pruned: pruned_dirs(config, base),
        }
    }

    /// Every file below `base`, sorted. Takes one level of directories after the other,
    /// and shares each among threads.
    fn files(&self, base: &str) -> Vec<String> {
        let most = std::thread::available_parallelism().map_or(1, usize::from);
        let mut files = Vec::new();
        let mut level = vec![base.to_string()];
        while !level.is_empty() {
            let next = AtomicUsize::new(0);
            let work = || {
                let mut found = Listing::default();
                while let Some(dir) = level.get(next.fetch_add(1, Ordering::Relaxed)) {
                    self.list(dir, &mut found);
                }
                found
            };
            let found = std::thread::scope(|scope| {
                // A thread costs as much as a few directories.
                let others = most.min(level.len().div_ceil(4)) - 1;
                let spawn = |_| std::thread::Builder::new().spawn_scoped(scope, work).ok();
                let others: Vec<_> = (0..others).filter_map(spawn).collect();
                let mut found = vec![work()];
                for other in others {
                    let other = other.join();
                    found.push(other.unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
                }
                found
            });
            level.clear();
            for mut part in found {
                files.append(&mut part.files);
                level.append(&mut part.dirs);
            }
        }
        files.sort_unstable();
        files
    }

    fn list(&self, dir: &str, found: &mut Listing) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let prefix = if dir.ends_with('/') {
            dir
        } else {
            &format!("{dir}/")
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let path = format!("{prefix}{name}");
            if kind.is_file() {
                found.files.push(path);
            } else if kind.is_dir() {
                if !self.is_pruned(&path) {
                    found.dirs.push(path);
                }
            } else if kind.is_symlink() {
                let Ok(target) = std::fs::metadata(&path) else {
                    continue;
                };
                if target.is_file() {
                    found.files.push(path);
                } else if target.is_dir() && !self.is_pruned(&path) && !self.loops(dir, &path) {
                    found.dirs.push(path);
                }
            }
        }
    }

    fn is_pruned(&self, dir: &str) -> bool {
        let dir = format!("{dir}/");
        self.pruned
            .iter()
            .any(|pattern| fnmatch(pattern, &dir, true))
    }

    /// Whether a symlink leads to an excluded directory or to one it is in.
    fn loops(&self, parent: &str, link: &str) -> bool {
        let real = |path| {
            std::fs::canonicalize(path)
                .ok()?
                .to_str()
                .map(str::to_string)
        };
        let (Some(target), Some(parent)) = (real(link), real(parent)) else {
            return true;
        };
        self.is_pruned(&target) || parent.starts_with(&target)
    }
}
