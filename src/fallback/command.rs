//! Which RuboCop a project uses.

use crate::cli::RUBOCOP_VERSION;
use crate::config::{Env, locked_gems};

/// Names the command to run instead of the one we'd find.
const OVERRIDE: &str = "RUSTYCOP_RUBOCOP";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Command {
    pub(crate) words: Vec<String>,
    shown: String,
    /// The version in the lockfile, if that is where the command comes from.
    locked: Option<String>,
}

impl Command {
    /// As `OVERRIDE` says, else the one that handed over to us, else from the
    /// bundle, else from `PATH`.
    pub(crate) fn find(env: &Env) -> Self {
        let named = env.var(OVERRIDE).unwrap_or_default();
        let words: Vec<String> = named.split_whitespace().map(str::to_string).collect();
        if !words.is_empty() {
            return Self {
                shown: words.join(" "),
                words,
                locked: None,
            };
        }
        if let Some(from) = TakenOver::read(env) {
            return Self {
                words: vec![from.ruby.into(), from.rubocop.into()],
                shown: "rubocop".into(),
                locked: Some(from.version.into()),
            };
        }
        let rubocop = locked_gems(env).and_then(|lock| lock.gems.get("rubocop").cloned());
        let words: &[&str] = match rubocop {
            Some(_) => &["bundle", "exec", "rubocop"],
            None => &["rubocop"],
        };
        Self {
            words: words.iter().map(|word| word.to_string()).collect(),
            shown: words.join(" "),
            locked: rubocop.map(|gem| gem.version),
        }
    }

    pub(crate) fn shown(&self) -> String {
        self.shown.clone()
    }

    /// The locked version, if we don't behave like it.
    pub(crate) fn other_version(&self) -> Option<&str> {
        let locked = self.locked.as_deref();
        locked.filter(|version| *version != RUBOCOP_VERSION)
    }

    pub(crate) fn process(&self, env: &Env) -> std::process::Command {
        let mut process = std::process::Command::new(&self.words[0]);
        process.args(&self.words[1..]).current_dir(&env.cwd);
        process.envs(&env.vars);
        // For `lib/rustycop/cop.rb`: the cops it runs are to be the ones we run.
        if let Ok(program) = std::env::current_exe() {
            process.env("RUSTYCOP_PROGRAM", program);
        }
        // `lib/rustycop/takeover.rb` would start us again.
        process.env("RUSTYCOP_TAKEOVER", "off");
        // What `env` lacks is still in our own environment.
        if env.var("RUBOCOP_CACHE_ROOT").is_none() {
            process.env_remove("RUBOCOP_CACHE_ROOT");
        }
        process
    }
}

/// The RuboCop that `lib/rustycop/takeover.rb` ended to start us.
pub(crate) struct TakenOver<'a> {
    version: &'a str,
    ruby: &'a str,
    rubocop: &'a str,
    /// What its JSON would say of Ruby: names and values.
    pub(crate) metadata: Vec<(&'a str, &'a str)>,
}

impl<'a> TakenOver<'a> {
    pub(crate) fn read(env: &'a Env) -> Option<Self> {
        let mut lines = env.var("RUSTYCOP_TAKEN_OVER")?.lines();
        Some(Self {
            version: lines.next()?,
            ruby: lines.next()?,
            rubocop: lines.next()?,
            metadata: lines.filter_map(|line| line.split_once('=')).collect(),
        })
    }
}

/// How to get a RuboCop that we can work with.
pub(crate) fn how_to_install() -> String {
    format!(
        "Put `gem \"rubocop\", \"{RUBOCOP_VERSION}\"` in the Gemfile and run `bundle install`, or run \
         `gem install rubocop -v {RUBOCOP_VERSION}`, or name the command in ${OVERRIDE}. To go \
         without those cops, pass --no-fallback."
    )
}
