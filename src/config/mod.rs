//! `.rubocop.yml`, read the way RuboCop reads it.

mod glob;
mod paths;
mod regexp;
mod value;
mod yaml;

pub use regexp::RubyRegex;
pub use value::{Map, Value};

#[derive(Debug)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// One cop's options, with a way to read the others'.
#[derive(Clone, Debug)]
pub struct CopConfig {}

impl CopConfig {
    pub fn get(&self, _key: &str) -> Option<&Value> {
        unimplemented!()
    }

    pub fn for_cop(&self, _name: &str) -> CopConfig {
        unimplemented!()
    }

    pub fn target_ruby(&self) -> (u8, u8) {
        unimplemented!()
    }
}
