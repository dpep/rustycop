//! One resolved config per config file, and which one a source file gets.

use super::Config;
use super::discovery::FileRules;
use super::loader::{ConfigFiles, DEFAULT_FILE, LoadError, LoadOptions, Loader, base_dir};
use super::paths::{Env, dirname};
use super::selection::compile;
use super::target;
use super::value::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub(crate) struct ConfigStore {
    loader: Loader,
    /// `--config`, which applies to every file.
    fixed: Option<Arc<Config>>,
    paths: HashMap<String, String>,
    configs: HashMap<String, Arc<Config>>,
}

impl ConfigStore {
    /// Resolves the working directory's config first: its plugins are known to
    /// every other config, but those of a subdirectory stay there.
    pub(crate) fn new(
        env: Env,
        options: LoadOptions,
        config: Option<&str>,
        force_default: bool,
    ) -> Result<Self, LoadError> {
        let mut store = Self {
            loader: Loader::new(env, options)?,
            fixed: None,
            paths: HashMap::new(),
            configs: HashMap::new(),
        };
        if let Some(path) = config {
            let path = store.loader.env.expand(path);
            let layer = store.loader.load_file(&path, true)?;
            store.fixed = Some(store.finish(layer.hash, path)?);
        }
        if force_default {
            let defaults = store.loader.plain_defaults();
            store.fixed = Some(store.build(defaults, DEFAULT_FILE.into())?);
        }
        store.for_cwd()?;
        Ok(store)
    }

    pub(crate) fn env(&self) -> &Env {
        &self.loader.env
    }

    pub(crate) fn ignores_parent_exclusion(&self) -> bool {
        self.loader.options.ignore_parent_exclusion
    }

    pub(crate) fn files(&self) -> ConfigFiles {
        self.loader.options.files.clone()
    }

    /// Other files for the configs that are still to be loaded. Gives the paths of
    /// those that are, which stay as they are.
    pub(crate) fn change_files(&mut self, files: ConfigFiles) -> Vec<String> {
        self.loader.options.files = files;
        self.configs.keys().cloned().collect()
    }

    /// Messages for stderr that no one has taken yet.
    pub(crate) fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.loader.warnings)
    }

    pub(crate) fn for_cwd(&mut self) -> Result<Arc<Config>, LoadError> {
        let cwd = self.loader.env.cwd.clone();
        self.for_dir(&cwd)
    }

    pub(crate) fn for_file(&mut self, path: &str) -> Result<Arc<Config>, LoadError> {
        self.for_dir(dirname(path))
    }

    /// The config for files in `dir`, an absolute path.
    pub(crate) fn for_dir(&mut self, dir: &str) -> Result<Arc<Config>, LoadError> {
        if let Some(config) = &self.fixed {
            return Ok(config.clone());
        }
        let path = match self.paths.get(dir) {
            Some(path) => path.clone(),
            None => {
                let path = self.loader.find_config(dir);
                self.paths.insert(dir.into(), path.clone());
                path
            }
        };
        if let Some(config) = self.configs.get(&path) {
            return Ok(config.clone());
        }
        let shared = self.loader.defaults.clone();
        let config = self.load(&path)?;
        if dir != self.loader.env.cwd {
            self.loader.defaults = shared;
        }
        self.configs.insert(path, config.clone());
        Ok(config)
    }

    fn load(&mut self, path: &str) -> Result<Arc<Config>, LoadError> {
        if path == DEFAULT_FILE {
            let defaults = self.loader.plain_defaults();
            return self.build(defaults, path.into());
        }
        let mut layer = self.loader.load_file(path, true)?;
        let target = self.loader.target_ruby(&layer.hash, Some(path));
        target::check_supported(&target).map_err(LoadError::Invalid)?;
        if !self.loader.options.ignore_parent_exclusion {
            self.loader.add_parent_excludes(&mut layer)?;
        }
        let hash = self.loader.merge_with_defaults(layer.hash, true, true);
        self.build(hash, layer.path)
    }

    fn finish(&mut self, hash: Map, path: String) -> Result<Arc<Config>, LoadError> {
        let target = self.loader.target_ruby(&hash, Some(&path));
        target::check_supported(&target).map_err(LoadError::Invalid)?;
        let hash = self.loader.merge_with_defaults(hash, true, true);
        self.build(hash, path)
    }

    fn build(&mut self, hash: Map, path: String) -> Result<Arc<Config>, LoadError> {
        let target_ruby = self.loader.target_ruby(&hash, Some(&path));
        let env = self.loader.env.clone();
        let list = |key: &str| {
            let list = hash.section("AllCops").and_then(|all| all.get(key));
            list.map(Value::to_list).unwrap_or_default()
        };
        let files = FileRules::new(list, |value| compile(value, &env))?;
        Ok(Arc::new(Config {
            files,
            base_dir: base_dir(&path, &self.loader.env),
            project_root: self.loader.project_root(),
            env,
            defaults: self.loader.defaults.clone(),
            lockfile: OnceLock::new(),
            target_rails: OnceLock::new(),
            target_ruby,
            parents: self.loader.parents.clone(),
            load: self.loader.options.clone(),
            hash,
            path,
        }))
    }
}

/// See [`Config::from_yaml`]. Reads no files.
pub(super) fn from_yaml(text: &str) -> Result<Arc<Config>, LoadError> {
    let env = Env {
        cwd: "/nonexistent".into(),
        ..Env::default()
    };
    let mut store = ConfigStore {
        loader: Loader::new(env, LoadOptions::default())?,
        fixed: None,
        paths: HashMap::new(),
        configs: HashMap::new(),
    };
    let hash = match super::yaml::parse(text).map_err(LoadError::Invalid)?.root {
        super::Value::Map(hash) => hash,
        _ => Map::new(),
    };
    store.finish(hash, "/nonexistent/.rubocop.yml".into())
}
