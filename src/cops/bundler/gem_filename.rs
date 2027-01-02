//! Adapted from RuboCop's `bundler/gem_filename.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests};

pub(crate) fn def() -> CopDef {
    CopDef::new("Bundler/GemFilename", |config| {
        let style = EnforcedStyle::new(config, &[("Gemfile", true), ("gems.rb", false)])?;
        Ok(GemFilename { style })
    })
}

struct GemFilename {
    /// Whether it is `Gemfile`.
    style: EnforcedStyle<bool>,
}

impl Cop for GemFilename {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start(&self, cx: &mut Cx<'_>) {
        let path = cx.path();
        let wants_gemfile = self.style.chosen();
        let found = match path.rsplit('/').next().unwrap_or_default() {
            "gems.rb" if wants_gemfile => "`gems.rb` file was found but `Gemfile` is required",
            "gems.locked" if wants_gemfile => {
                "Expected a `Gemfile.lock` with `Gemfile` but found `gems.locked` file"
            }
            "Gemfile" if !wants_gemfile => "`Gemfile` was found but `gems.rb` file is required",
            "Gemfile.lock" if !wants_gemfile => {
                "Expected a `gems.locked` file with `gems.rb` but found `Gemfile.lock`"
            }
            _ => return,
        };
        cx.global_offense(format!("{found} (file path: {path})."));
    }
}
