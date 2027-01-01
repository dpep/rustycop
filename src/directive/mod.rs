//! `# rubocop:disable` and friends.

/// A file's directives, resolved against the registry.
pub(crate) struct Directives {}

impl Directives {
    /// Whether a directive covers any line of `first..=last` for this cop.
    pub(crate) fn suppresses(&self, _cop: &str, _first: u32, _last: u32) -> bool {
        unimplemented!()
    }

    /// Cops the config disables and this file enables, sorted.
    pub(crate) fn opted_in(&self) -> &[String] {
        unimplemented!()
    }
}
