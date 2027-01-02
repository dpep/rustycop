//! Built-in cops. They may import only `crate::plugin` and `cops::support`.
// Written by script/cops.py.

mod bundler;
mod gemspec;
mod layout;
mod lint;
mod metrics;
mod migration;
mod naming;
mod performance;
mod rails;
mod rspec;
mod security;
mod style;
pub mod support;

use crate::plugin::CopDef;

pub(crate) fn all() -> Vec<CopDef> {
    let mut cops = Vec::new();
    bundler::add_to(&mut cops);
    gemspec::add_to(&mut cops);
    layout::add_to(&mut cops);
    lint::add_to(&mut cops);
    metrics::add_to(&mut cops);
    migration::add_to(&mut cops);
    naming::add_to(&mut cops);
    performance::add_to(&mut cops);
    rails::add_to(&mut cops);
    rspec::add_to(&mut cops);
    security::add_to(&mut cops);
    style::add_to(&mut cops);
    cops
}
