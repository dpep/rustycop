//! Records on disk, under the names that their content depends on. Losing one
//! costs time and nothing else, so no failure here is reported.

use crate::config::{Config, Env, Value, join};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// Changes with the format of records, so that versions don't meet.
const FORMAT: &str = "rustycop 2";

/// A record in use is touched this often, for `prune` to keep it.
const TOUCHED: Duration = Duration::from_secs(24 * 60 * 60);

/// 128 bits. It tells changes apart; it is no defence against an attacker, who
/// could write to the cache just as well.
#[derive(Default)]
pub(super) struct Digest([DefaultHasher; 2]);

impl Digest {
    pub(super) fn add(&mut self, part: impl AsRef<[u8]>) -> &mut Self {
        for (i, hasher) in self.0.iter_mut().enumerate() {
            (i, part.as_ref()).hash(hasher);
        }
        self
    }

    pub(super) fn text(&self) -> String {
        let [a, b] = &self.0;
        format!("{:016x}{:016x}", a.finish(), b.finish())
    }
}

/// The records that the last run over the same files used, in one file: opening
/// thousands costs more than anything else in a run without changes. Each is
/// still on its own as well, for runs over other files.
struct Together {
    name: String,
    text: String,
    /// Where in `text` each record is.
    records: HashMap<String, Range<usize>>,
    used: Mutex<Used>,
}

#[derive(Default)]
struct Used {
    /// Of `records`.
    known: HashSet<String>,
    new: BTreeMap<String, String>,
}

impl Together {
    fn read(name: String, text: String) -> Self {
        let mut records = HashMap::new();
        let mut at = 0;
        while let Some((head, _)) = text[at..].split_once('\n')
            && let Some((name, length)) = head.split_once(' ')
            && let Ok(length) = length.parse::<usize>()
        {
            let start = at + head.len() + 1;
            at = start + length;
            records.insert(name.to_string(), start..at);
        }
        Self {
            name,
            text,
            records,
            used: Mutex::default(),
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        let record = &self.text[self.records.get(name)?.clone()];
        self.used.lock().ok()?.known.insert(name.into());
        Some(record)
    }

    fn add(&self, name: &str, body: &str) {
        if let Ok(mut used) = self.used.lock() {
            used.known.remove(name);
            used.new.insert(name.into(), body.into());
        }
    }

    /// For the next run, unless it is as it was.
    fn write(&self) -> Option<String> {
        let used = self.used.lock().ok()?;
        if used.new.is_empty() && used.known.len() == self.records.len() {
            return None;
        }
        let known = used
            .known
            .iter()
            .map(|name| (name, &self.text[self.records[name].clone()]));
        let new = used.new.iter().map(|(name, body)| (name, &**body));
        let records = known.chain(new);
        Some(
            records
                .map(|(name, body)| format!("{name} {}\n{body}", body.len()))
                .collect(),
        )
    }
}

pub(super) struct Cache {
    /// `None` when there is no cache.
    dir: Option<PathBuf>,
    max_files: Option<usize>,
    /// Records of this run, which pruning leaves alone.
    used: Mutex<HashSet<PathBuf>>,
    written: AtomicUsize,
    together: Option<Together>,
}

impl Cache {
    /// Where RuboCop's settings say, next to its own.
    pub(super) fn new(config: &Config, env: &Env, flag: Option<bool>, root: Option<&str>) -> Self {
        let is_on = flag.unwrap_or_else(|| config.is_set("UseCache"));
        let dir = is_on.then(|| cache_dir(config, env, root)).flatten();
        let allows_links = config.is_set("AllowSymlinksInCacheRootDirectory");
        let dir = dir.filter(|dir| allows_links || !dir.is_symlink());
        let max_files = match config.all_cops("MaxFilesInCache") {
            Some(Value::Int(max)) => usize::try_from(*max).ok(),
            _ => None,
        };
        Self {
            dir,
            max_files,
            used: Mutex::default(),
            written: AtomicUsize::new(0),
            together: None,
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.dir.is_some()
    }

    fn path(&self, name: &str) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(&name[..2]).join(&name[2..]))
    }

    /// From here on `get_result` finds what the last run of this name used.
    pub(super) fn start_run(&mut self, name: String) {
        let text = self.get(&name).unwrap_or_default();
        self.together = Some(Together::read(name, text));
    }

    pub(super) fn finish_run(&self) {
        if let Some(together) = &self.together
            && let Some(text) = together.write()
        {
            self.put(&together.name, &text);
        }
    }

    /// As `get`, for one of the many records that a run needs.
    pub(super) fn get_result(&self, name: &str) -> Option<String> {
        let Some(together) = &self.together else {
            return self.get(name);
        };
        if let Some(body) = together.get(name) {
            // Not to be pruned, as a run over this file alone looks for it there.
            self.use_path(self.path(name)?);
            return Some(body.into());
        }
        let body = self.get(name)?;
        together.add(name, &body);
        Some(body)
    }

    pub(super) fn put_result(&self, name: &str, body: &str) {
        self.put(name, body);
        if let Some(together) = &self.together {
            together.add(name, body);
        }
    }

    /// The record of that name, if it is whole.
    pub(super) fn get(&self, name: &str) -> Option<String> {
        let path = self.path(name)?;
        let text = std::fs::read_to_string(&path).ok()?;
        let (head, body) = text.split_once('\n')?;
        if head != header(body) {
            return None;
        }
        let body = body.to_string();
        let age = std::fs::metadata(&path).and_then(|meta| meta.modified());
        let age = age.ok().and_then(|modified| modified.elapsed().ok());
        if age.is_some_and(|age| age > TOUCHED)
            && let Ok(file) = std::fs::File::options().write(true).open(&path)
        {
            let _ = file.set_modified(SystemTime::now());
        }
        self.use_path(path);
        Some(body)
    }

    /// Readers see the old record or the new one, never a part.
    pub(super) fn put(&self, name: &str, body: &str) {
        let Some(path) = self.path(name) else {
            return;
        };
        self.written.fetch_add(1, Ordering::Relaxed);
        // Containers that share a cache have the same process ids.
        let random = RandomState::new().build_hasher().finish();
        let part = path.with_extension(format!("{random:016x}"));
        let text = format!("{}\n{body}", header(body));
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&part, text))
            .and_then(|()| std::fs::rename(&part, &path));
        match written {
            Ok(()) => self.use_path(path),
            Err(_) => {
                let _ = std::fs::remove_file(&part);
            }
        }
    }

    fn use_path(&self, path: PathBuf) {
        if let Ok(mut used) = self.used.lock() {
            used.insert(path);
        }
    }

    /// Beyond `AllCops/MaxFilesInCache`, takes the cache down to half of that,
    /// oldest first.
    pub(super) fn prune(&self) {
        let (Some(dir), Some(max)) = (&self.dir, self.max_files) else {
            return;
        };
        if self.written.load(Ordering::Relaxed) == 0 {
            return;
        }
        let files = |dir: &Path| {
            let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
            entries.map(|entry| entry.path()).collect::<Vec<_>>()
        };
        let mut records: Vec<PathBuf> = files(dir).iter().flat_map(|dir| files(dir)).collect();
        if records.len() <= max {
            return;
        }
        let excess = records.len() - max / 2;
        records.sort_by_cached_key(|path| path.metadata().and_then(|meta| meta.modified()).ok());
        let Ok(used) = self.used.lock() else {
            return;
        };
        let unused = records.iter().filter(|path| !used.contains(*path));
        for path in unused.take(excess) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn header(body: &str) -> String {
    format!("{FORMAT} {}", Digest::default().add(body).text())
}

/// `CacheConfig.root_dir`, with a directory of our own in it.
fn cache_dir(config: &Config, env: &Env, flag: Option<&str>) -> Option<PathBuf> {
    let configured = config.all_cops("CacheRootDirectory");
    let configured = configured.filter(|dir| dir.is_truthy());
    let root = match (env.var("RUBOCOP_CACHE_ROOT"), flag, configured) {
        (None, Some(dir), _) => env.expand(dir),
        (None, None, Some(dir)) => env.expand(&dir.to_string()),
        _ => default_cache_root(env)?,
    };
    Some(Path::new(&root).join("rustycop_cache"))
}

/// The same without options and config.
pub(crate) fn default_cache_root(env: &Env) -> Option<String> {
    let root = match (env.var("RUBOCOP_CACHE_ROOT"), env.var("XDG_CACHE_HOME")) {
        (Some(dir), _) => dir.to_string(),
        // SAFETY: a system call that takes nothing and can't fail.
        (None, Some(dir)) => join(dir, &unsafe { libc::getuid() }.to_string()),
        (None, None) => join(env.home()?, ".cache"),
    };
    Some(env.expand(&root))
}
