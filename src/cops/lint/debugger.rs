//! Adapted from RuboCop's `lint/debugger.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, Value};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/Debugger", |config| {
        Ok(Debugger {
            methods: names(config, "DebuggerMethods"),
            requires: names(config, "DebuggerRequires"),
        })
    })
}

/// The option is a list, or a list for each group.
fn names(config: &CopConfig, option: &str) -> HashSet<String> {
    fn collect(value: &Value, names: &mut HashSet<String>) {
        match value {
            Value::Str(name) => {
                names.insert(name.clone());
            }
            Value::List(list) => list.iter().for_each(|value| collect(value, names)),
            _ => {}
        }
    }
    let mut names = HashSet::new();
    match config.get(option) {
        Some(Value::Map(groups)) => groups
            .iter()
            .for_each(|(_, group)| collect(group, &mut names)),
        Some(list) => collect(list, &mut names),
        None => {}
    }
    names
}

struct Debugger {
    /// With what they are called on: `binding.irb`.
    methods: HashSet<String>,
    requires: HashSet<String>,
}

impl Cop for Debugger {
    fn interests(&self) -> Interests {
        let last = |name: &String| name.rsplit('.').next().unwrap_or_default().to_owned();
        let mut names: Vec<String> = self.methods.iter().map(last).collect();
        if !self.requires.is_empty() {
            names.push("require".into());
        }
        names.sort();
        names.dedup();
        Interests::new().sends(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if (self.methods.contains(&chained_name(node)) || self.is_debugger_require(node))
            && !is_probably_used(node)
        {
            cx.offense(
                node,
                format!("Remove debugger entry point `{}`.", node.source()),
            );
        }
    }
}

impl Debugger {
    fn is_debugger_require(&self, node: Node<'_>) -> bool {
        let mut arguments = node.arguments();
        let library = arguments.next().and_then(Node::str_value);
        node.is_method("require")
            && arguments.is_empty()
            && library.is_some_and(|library| self.requires.contains(library))
    }
}

/// `binding.irb` for that call.
fn chained_name(node: Node<'_>) -> String {
    let mut name = node.method_name().unwrap_or_default().to_owned();
    let mut receiver = node.receiver();
    while let Some(on) = receiver {
        let on_name = match on.kind() {
            Kind::Send => on.method_name().map(str::to_owned),
            _ => on.const_name(),
        };
        name = format!("{}.{name}", on_name.unwrap_or_default());
        receiver = on.receiver();
    }
    name
}

/// Another method with the name of a debugger's: its value goes somewhere.
fn is_probably_used(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    if node.has_arguments() || !node.ancestors().any(|around| around.kind().is_call()) {
        return false;
    }
    let is_argument = parent.kind().is_call() || parent.is_literal() || parent.kind() == Kind::Pair;
    let has_statements =
        |around: Node<'_>| around.kind().is_any_block() || around.kind() == Kind::Kwbegin;
    is_argument || !node.ancestors().any(has_statements)
}
