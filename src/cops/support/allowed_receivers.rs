//! The `AllowedReceivers` option: RuboCop's `AllowedReceivers`.

use crate::plugin::{CopConfig, Kind, Node, Value};

#[derive(Debug, Default)]
pub struct AllowedReceivers(Vec<String>);

impl AllowedReceivers {
    pub fn new(config: &CopConfig) -> Self {
        let names = config.get("AllowedReceivers").into_iter();
        Self(names.flat_map(Value::strings).map(str::to_owned).collect())
    }

    /// `allowed_receiver?`
    pub fn allow(&self, receiver: Node<'_>) -> bool {
        !self.0.is_empty() && self.0.contains(&receiver_name(receiver))
    }
}

/// `a` for `a.b.c`, but `A.b` for `A.b.c`.
fn receiver_name(node: Node<'_>) -> String {
    let receiver = node.receiver();
    if let Some(receiver) = receiver.filter(|receiver| receiver.kind() != Kind::Const) {
        return receiver_name(receiver);
    }
    if node.kind() != Kind::Send {
        return node.source().to_owned();
    }
    let method = node.method_name().unwrap_or_default();
    match receiver {
        Some(constant) => format!("{}.{method}", constant.source()),
        None => method.to_owned(),
    }
}
