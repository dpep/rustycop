//! The `MinBodyLength` option: RuboCop's `MinBodyLength`.

use crate::plugin::{ConfigError, CopConfig, Cx, Node, Part};

#[derive(Clone, Copy, Debug)]
pub struct MinBodyLength(u32);

impl MinBodyLength {
    /// # Errors
    /// Unless it is a positive integer.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        let length = match config
            .get("MinBodyLength")
            .filter(|value| value.is_truthy())
        {
            None => Some(1),
            Some(value) => value.as_int().and_then(|length| u32::try_from(length).ok()),
        };
        let error = || ConfigError("MinBodyLength needs to be a positive integer!".into());
        length
            .filter(|&length| length > 0)
            .map(Self)
            .ok_or_else(error)
    }

    /// Whether what is between the keyword and the `end` has as many lines.
    pub fn is_met(self, cx: &Cx<'_>, node: Node<'_>) -> bool {
        let (Some(keyword), Some(end)) = (node.loc(Part::Keyword), node.loc(Part::End)) else {
            return false;
        };
        cx.line(end.start) - cx.line(keyword.start) > self.0
    }
}
