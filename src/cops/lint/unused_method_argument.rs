//! Adapted from RuboCop's `lint/unused_method_argument.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::unused_argument;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value, Variable};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnusedMethodArgument", |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        let exceptions = match config.get("NotImplementedExceptions") {
            Some(Value::List(names)) => names.iter().filter_map(name).collect(),
            Some(one) => name(one).into_iter().collect(),
            None => Vec::new(),
        };
        Ok(UnusedMethodArgument {
            allows_unused_keywords: is_on("AllowUnusedKeywordArguments"),
            ignores_empty_methods: is_on("IgnoreEmptyMethods"),
            ignores_not_implemented: is_on("IgnoreNotImplementedMethods"),
            exceptions,
        })
    })
}

fn name(value: &Value) -> Option<String> {
    match value {
        Value::Str(name) => Some(name.clone()),
        _ => None,
    }
}

struct UnusedMethodArgument {
    allows_unused_keywords: bool,
    ignores_empty_methods: bool,
    ignores_not_implemented: bool,
    /// Those that say a method is not implemented.
    exceptions: Vec<String>,
}

impl Cop for UnusedMethodArgument {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for scope in cx.scopes() {
            if !scope.node().kind().is_any_def() {
                continue;
            }
            for variable in scope.variables() {
                if !variable.is_argument()
                    || !unused_argument::is_unused(variable)
                    || self.allows(variable)
                {
                    continue;
                }
                cx.offense_with_fix(variable.name_span(), message(variable), |fixer, cx| {
                    unused_argument::fix(variable, fixer, cx);
                });
            }
        }
    }
}

impl UnusedMethodArgument {
    fn allows(&self, variable: Variable<'_>) -> bool {
        if variable.is_keyword_argument() && self.allows_unused_keywords {
            return true;
        }
        let Some(body) = variable.scope().node().body() else {
            return self.ignores_empty_methods;
        };
        (self.ignores_not_implemented && self.is_not_implemented(body))
            || (variable.declaration().kind() == Kind::Blockarg
                && body.each_node().any(|node| node.kind() == Kind::Yield))
    }

    fn is_not_implemented(&self, body: Node<'_>) -> bool {
        if body.kind() != Kind::Send {
            return false;
        }
        let is_exception = |class: Node<'_>| {
            let name = (class.kind() == Kind::Const).then(|| class.const_name());
            name.flatten()
                .is_some_and(|name| self.exceptions.contains(&name))
        };
        body.is_command("fail")
            || (body.is_command("raise") && body.first_argument().is_some_and(is_exception))
    }
}

fn message(variable: Variable<'_>) -> String {
    let name = variable.name();
    let mut message = format!("Unused method argument - `{name}`.");
    if !variable.is_keyword_argument() {
        message += &format!(
            " If it's necessary, use `_` or `_{name}` as an argument name to indicate that it \
             won't be used. If it's unnecessary, remove it."
        );
    }
    let scope = variable.scope();
    let mut arguments = scope.variables().filter(|variable| variable.is_argument());
    if !arguments.any(Variable::is_referenced) {
        message += &format!(
            " You can also write as `{}(*)` if you want the method to accept any arguments but \
             don't care about them.",
            scope.node().method_name().unwrap_or_default()
        );
    }
    message
}
