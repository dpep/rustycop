//! Plans, the scan, and running files in parallel.

mod correct;
mod panic;
mod plan;
mod report;
mod run;
mod scan;
mod syntax;
#[cfg(test)]
mod tests;

pub(crate) use correct::{Correcting, Round};
pub(crate) use panic::{PANICKED, Panic, guarded};
pub(crate) use plan::{ActiveCop, Plan};
pub use report::{CopError, Correction, Edit, HandedOver, Location, Report, Reported};
pub(crate) use run::{STACK, Worker};
pub(crate) use scan::Scanner;

// For the command line.
#[allow(unused_imports)]
pub(crate) use {plan::Plans, report::sort, run::Failure, run::in_parallel};
