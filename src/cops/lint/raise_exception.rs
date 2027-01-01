//! Adapted from RuboCop's `lint/raise_exception.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RaiseException", |config| {
        let allowed = config.get("AllowedImplicitNamespaces");
        let allowed = allowed.into_iter().flat_map(Value::strings);
        Ok(RaiseException {
            namespaces: allowed.map(str::to_owned).collect(),
        })
    })
}

struct RaiseException {
    /// Modules that may have an `Exception` of their own.
    namespaces: Vec<String>,
}

impl Cop for RaiseException {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["raise", "fail"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(raised) = node.first_argument().filter(|_| node.receiver().is_none()) else {
            return;
        };
        let class = match raised.kind() == Kind::Send && raised.is_method("new") {
            true if node.arguments().nth(1).is_some() => return,
            true => raised.receiver(),
            false => Some(raised),
        };
        let Some(class) = class.filter(|class| class.is_global_const("Exception")) else {
            return;
        };
        let is_absolute = class.namespace().is_some();
        if !is_absolute && self.is_in_namespace(node) {
            return;
        }
        let message = "Use `StandardError` over `Exception`.";
        cx.offense_with_fix(class, message, |fixer, _| {
            let colons = if is_absolute { "::" } else { "" };
            fixer.replace(class, format!("{colons}StandardError"));
        });
    }
}

impl RaiseException {
    fn is_in_namespace(&self, node: Node<'_>) -> bool {
        let mut modules = node.ancestors().filter(|node| node.kind() == Kind::Module);
        modules.any(|module| {
            let name = module.identifier().map(Node::source);
            self.namespaces.iter().any(|known| name == Some(known))
        })
    }
}
