//! The built-in cops as the cops of another crate, which doesn't compile if they
//! call what is private here. Their imports are for `../cops_use_the_plugin_api.rs`,
//! as modules that are private there are missing here.

#![allow(dead_code, unreachable_pub, unused_imports)]

mod plugin {
    pub use rustycop::plugin::*;
}
#[path = "../../src/cops/mod.rs"]
mod cops;

fn main() {}
