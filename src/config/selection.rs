//! Which cops run on a file: config, command line, paths and directives.

use super::Config;
use super::glob::PathPattern;
use super::loader::LoadError;
use super::paths::{Env, relative};
use super::value::Value;
use crate::source::NO_FILE;
use std::collections::HashMap;
use std::sync::Arc;

/// A set of cops, by their index in the config's registry.
#[derive(Clone, Debug, Default)]
pub(crate) struct CopMask(Vec<u64>);

impl CopMask {
    pub(crate) fn insert(&mut self, cop: usize) {
        if self.0.len() <= cop / 64 {
            self.0.resize(cop / 64 + 1, 0);
        }
        self.0[cop / 64] |= 1 << (cop % 64);
    }

    pub(crate) fn contains(&self, cop: usize) -> bool {
        self.0
            .get(cop / 64)
            .is_some_and(|word| word & (1 << (cop % 64)) != 0)
    }

    /// Without the cops that `others` lacks.
    fn keep(&mut self, others: &Self) {
        self.0.truncate(others.0.len());
        for (word, other) in self.0.iter_mut().zip(&others.0) {
            *word &= other;
        }
    }

    fn remove(&mut self, others: &Self) {
        for (word, other) in self.0.iter_mut().zip(&others.0) {
            *word &= !other;
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = usize> {
        self.0.iter().enumerate().flat_map(|(i, word)| {
            let mut word = *word;
            std::iter::from_fn(move || {
                let bit = (word != 0).then(|| word.trailing_zeros() as usize)?;
                word &= word - 1;
                Some(i * 64 + bit)
            })
        })
    }
}

/// The command line's say in which cops run.
#[derive(Clone, Debug, Default)]
pub(crate) struct Selection {
    /// Qualified cop names and departments. `Some` switches the named cops on.
    pub(crate) only: Option<Vec<String>>,
    pub(crate) except: Vec<String>,
    pub(crate) safe: bool,
    pub(crate) only_guide_cops: bool,
    pub(crate) enable_pending: bool,
    pub(crate) disable_pending: bool,
    pub(crate) preview: Option<bool>,
}

impl Selection {
    pub(super) fn previews(&self, config: &Config) -> bool {
        let configured = || config.all_cops("Preview") == Some(&Value::Bool(true));
        self.preview.unwrap_or_else(configured)
    }
}

fn names_cop(names: &[String], cop: &str) -> bool {
    let holds = |department: &str| {
        let rest = cop.strip_prefix(department);
        let rest = rest.and_then(|rest| rest.strip_prefix('/'));
        rest.is_some_and(|rest| !rest.contains('/'))
    };
    names.iter().any(|name| name == cop || holds(name))
}

/// A config's cops for one command line, ready to answer for each file.
#[derive(Clone, Debug)]
pub(crate) struct CopSet {
    pub(crate) config: Arc<Config>,
    /// Cops a directive may switch on.
    available: CopMask,
    enabled: CopMask,
    /// Those and the ones that the command line left out.
    switched_on: CopMask,
    supports_ruby: CopMask,
    patterns: Vec<Arc<PathPattern>>,
    /// Distinct lists, as indices into `patterns`.
    lists: Vec<PathList>,
    /// Each list a cop must pass.
    by_cop: Vec<Vec<usize>>,
    preview: bool,
    /// What `retain` made this from.
    whole: Option<Arc<CopSet>>,
}

#[derive(Clone, Debug)]
struct PathList {
    include: bool,
    patterns: Vec<usize>,
    /// The cops that must pass it.
    cops: CopMask,
}

impl CopSet {
    pub(crate) fn new(config: Arc<Config>, selection: &Selection) -> Result<Self, LoadError> {
        let mut set = Self {
            available: CopMask::default(),
            enabled: CopMask::default(),
            switched_on: CopMask::default(),
            supports_ruby: CopMask::default(),
            patterns: Vec::new(),
            lists: Vec::new(),
            by_cop: Vec::new(),
            preview: selection.previews(&config),
            whole: None,
            config: config.clone(),
        };
        let mut pattern_ids = HashMap::new();
        let mut list_ids = HashMap::new();
        let target = config.target_ruby();
        let guide_only = selection.only_guide_cops || config.is_set("StyleGuideCopsOnly");
        for (index, (name, info)) in config.registry().iter().enumerate() {
            let missing =
                || config.section(name).is_none() && config.defaults.hash.section(name).is_some();
            let wanted = match &selection.only {
                Some(only) => names_cop(only, name),
                None => {
                    !guide_only
                        || config
                            .section(name)
                            .and_then(|options| options.get("StyleGuide"))
                            .is_some_and(Value::is_truthy)
                }
            };
            set.by_cop.push(Vec::new());
            let is_on = is_enabled(&config, selection, name);
            if is_on {
                set.switched_on.insert(index);
            }
            if !wanted || missing() || names_cop(&selection.except, name) {
                continue;
            }
            set.available.insert(index);
            if is_on {
                set.enabled.insert(index);
            }
            if info.supports(target) {
                set.supports_ruby.insert(index);
            }
            let options = config.options(name);
            for (key, include) in [("Include", true), ("Exclude", false)] {
                let Some(list) = options.get(key).filter(|list| list.is_truthy()) else {
                    continue;
                };
                let mut ids = Vec::new();
                for value in list.to_list() {
                    let id = match pattern_ids.get(&value.inspect()) {
                        Some(id) => *id,
                        None => {
                            set.patterns.push(Arc::new(compile(&value, &config.env)?));
                            let id = set.patterns.len() - 1;
                            pattern_ids.insert(value.inspect(), id);
                            id
                        }
                    };
                    ids.push(id);
                }
                let id = *list_ids.entry((include, ids.clone())).or_insert_with(|| {
                    set.lists.push(PathList {
                        include,
                        patterns: ids,
                        cops: CopMask::default(),
                    });
                    set.lists.len() - 1
                });
                set.lists[id].cops.insert(index);
                set.by_cop[index].push(id);
            }
        }
        Ok(set)
    }

    /// The same without the cops that `keep` turns down, whatever switches them on.
    pub(crate) fn retain(&self, keep: impl Fn(&str) -> bool) -> Self {
        let mut set = self.clone();
        set.whole.get_or_insert_with(|| Arc::new(self.clone()));
        let registry = self.config.registry();
        let is_kept = |index: &usize| keep(registry.name(*index));
        for mask in [&mut set.available, &mut set.enabled] {
            let mut kept = CopMask::default();
            mask.iter().filter(is_kept).for_each(|i| kept.insert(i));
            *mask = kept;
        }
        set
    }

    /// With the cops that `retain` left out, if any.
    pub(crate) fn whole(&self) -> Option<&Arc<Self>> {
        self.whole.as_ref()
    }

    /// Undoes what the command line has left out, for these cops.
    pub(crate) fn bring_back<'n>(&mut self, names: impl Iterator<Item = &'n str>) {
        for index in names.filter_map(|name| self.config.registry().index(name)) {
            self.available.insert(index);
            if self.switched_on.contains(index) {
                self.enabled.insert(index);
            }
        }
    }

    pub(crate) fn is_available(&self, name: &str) -> bool {
        let index = self.config.registry().index(name);
        index.is_some_and(|index| self.available.contains(index))
    }

    /// Whether config and command line switch the cop on, files aside.
    pub(crate) fn is_enabled(&self, name: &str) -> bool {
        let index = self.config.registry().index(name);
        index.is_some_and(|index| self.enabled.contains(index))
    }

    /// RuboCop's `Registry#enabled?`, which doesn't ask what `--only` selects.
    pub(crate) fn is_switched_on(&self, name: &str) -> bool {
        let index = self.config.registry().index(name);
        index.is_some_and(|index| self.switched_on.contains(index))
    }

    /// Cops that run on some file, for this Ruby.
    pub(crate) fn running(&self) -> impl Iterator<Item = &str> {
        let on = self
            .enabled
            .iter()
            .filter(|i| self.supports_ruby.contains(*i));
        on.map(|index| self.config.registry().name(index))
    }

    /// Cops that would run if config did not switch them off.
    pub(crate) fn disabled_names(&self) -> impl Iterator<Item = &str> {
        let off = self.available.iter().filter(|i| !self.enabled.contains(*i));
        off.map(|index| self.config.registry().name(index))
    }

    /// Pending, and nothing decides on it.
    pub(crate) fn is_undecided(&self, name: &str) -> bool {
        self.config.registry().index(name).is_some()
            && !self.is_enabled(name)
            && self.config.enabled_setting(name).as_str() == Some("pending")
    }

    /// Switched off by `Preview` rather than by the project.
    pub(crate) fn is_left_to_preview(&self, name: &str) -> bool {
        let defaults = self.config.defaults.hash.section(name);
        let preview = defaults.and_then(|options| options.section("Preview"));
        self.preview
            && preview.and_then(|p| p.get("Enabled")) == Some(&Value::Bool(false))
            && !self.config.enabled_setting(name).is_truthy()
    }

    /// The cops to run on `path`, an absolute path. `opted_in` are the cops its
    /// directives enable, which beats config and version but not paths.
    ///
    /// Lists of paths don't apply to code that is in no file.
    pub(crate) fn for_file(&self, path: &str, opted_in: &[String]) -> CopMask {
        let relative = relative(path, &self.config.base_dir);
        let mut matched: Vec<Option<bool>> = vec![None; self.patterns.len() * 2];
        let mut memo = |id: usize, side: usize, text: &str| {
            *matched[id * 2 + side].get_or_insert_with(|| self.patterns[id].matches(text))
        };
        let mut mask = self.enabled.clone();
        mask.keep(&self.supports_ruby);
        let registry = self.config.registry();
        for cop in opted_in.iter().filter_map(|name| registry.index(name)) {
            mask.insert(cop);
        }
        mask.keep(&self.available);
        for list in &self.lists {
            if !self.passes(list, &relative, path, &mut memo) {
                mask.remove(&list.cops);
            }
        }
        mask
    }

    /// Whether `for_file` has the cop, without opting in. Cheaper than asking about all.
    pub(crate) fn runs_on(&self, cop: usize, path: &str) -> bool {
        let is_on = [&self.available, &self.enabled, &self.supports_ruby]
            .iter()
            .all(|cops| cops.contains(cop));
        let relative = relative(path, &self.config.base_dir);
        let mut matches = |id: usize, _, text: &str| self.patterns[id].matches(text);
        let mut lists = self.by_cop[cop].iter();
        is_on && lists.all(|list| self.passes(&self.lists[*list], &relative, path, &mut matches))
    }

    fn passes(
        &self,
        list: &PathList,
        relative: &str,
        path: &str,
        matches: &mut dyn FnMut(usize, usize, &str) -> bool,
    ) -> bool {
        let found = self.position(list, relative, path, matches);
        found.is_some() == list.include || path == NO_FILE
    }

    /// Which of a list's patterns matches. `matches` takes a pattern, whether
    /// the text is absolute, and the text.
    fn position(
        &self,
        list: &PathList,
        relative: &str,
        path: &str,
        matches: &mut dyn FnMut(usize, usize, &str) -> bool,
    ) -> Option<usize> {
        let mut ids = list.patterns.iter();
        ids.position(|id| matches(*id, 0, relative)).or_else(|| {
            list.patterns.iter().position(|id| {
                let anchored = self.patterns[*id].is_anchored();
                let relevant = !list.include || relative.starts_with("..") || anchored;
                relevant && matches(*id, 1, path)
            })
        })
    }

    /// The setting of the cop's that leaves `path` out: all of `Include`, or
    /// one pattern of `Exclude`.
    pub(crate) fn path_rule(&self, cop: &str, path: &str) -> Option<(&'static str, Value)> {
        let index = self.config.registry().index(cop)?;
        let relative = relative(path, &self.config.base_dir);
        let options = self.config.options(cop);
        let mut matches = |id: usize, _, text: &str| self.patterns[id].matches(text);
        self.by_cop[index].iter().find_map(|list| {
            let list = &self.lists[*list];
            let found = self.position(list, &relative, path, &mut matches);
            match (list.include, found) {
                (true, None) => Some(("Include", options.get("Include")?.clone())),
                (false, Some(at)) => {
                    let pattern = options.get("Exclude")?.to_list().into_iter().nth(at)?;
                    Some(("Exclude", pattern))
                }
                _ => None,
            }
        })
    }

    pub(crate) fn names<'a>(&'a self, mask: &'a CopMask) -> impl Iterator<Item = &'a str> {
        mask.iter().map(|index| self.config.registry().name(index))
    }
}

/// `Registry#enabled?`
pub(super) fn is_enabled(config: &Config, selection: &Selection, name: &str) -> bool {
    if let Some(only) = &selection.only
        && only.iter().any(|cop| cop == name)
    {
        return true;
    }
    let options = config.for_cop(name);
    let on = match options.get("Enabled") {
        Some(Value::Bool(on)) => *on,
        Some(Value::Str(state)) if state == "pending" => {
            !selection.disable_pending && (selection.enable_pending || config.enables_new_cop(name))
        }
        Some(Value::Str(state)) if state == "preview" => selection.previews(config),
        _ => false,
    };
    on && (!selection.safe || options.get("Safe").is_none_or(Value::is_truthy))
}

pub(crate) fn compile(value: &Value, env: &Env) -> Result<PathPattern, LoadError> {
    PathPattern::new(value, env).map_err(LoadError::Invalid)
}
