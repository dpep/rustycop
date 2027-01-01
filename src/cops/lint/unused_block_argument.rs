//! Adapted from RuboCop's `lint/unused_block_argument.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::unused_argument;
use crate::plugin::{Cop, CopDef, Cx, Interests, Value, Variable};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnusedBlockArgument", |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        Ok(UnusedBlockArgument {
            ignores_empty_blocks: is_on("IgnoreEmptyBlocks"),
            allows_unused_keywords: is_on("AllowUnusedKeywordArguments"),
        })
    })
}

struct UnusedBlockArgument {
    ignores_empty_blocks: bool,
    allows_unused_keywords: bool,
}

impl Cop for UnusedBlockArgument {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for variable in cx.scopes().flat_map(|scope| scope.variables()) {
            if !unused_argument::is_unused(variable) || self.allows(variable) {
                continue;
            }
            cx.offense_with_fix(variable.name_span(), message(variable), |fixer, cx| {
                unused_argument::fix(variable, fixer, cx);
            });
        }
    }
}

impl UnusedBlockArgument {
    fn allows(&self, variable: Variable<'_>) -> bool {
        !variable.is_block_argument()
            || (self.ignores_empty_blocks && variable.scope().body().is_none())
            || (self.allows_unused_keywords && variable.is_keyword_argument())
            || (variable.is_block_local() && variable.assignments().len() > 0)
    }
}

fn message(variable: Variable<'_>) -> String {
    let name = variable.name();
    if variable.is_block_local() {
        return format!("Unused block local variable - `{name}`.");
    }
    format!("Unused block argument - `{name}`. {}", advice(variable))
}

fn advice(variable: Variable<'_>) -> String {
    let block = variable.scope().node();
    let arguments = || {
        let variables = variable.scope().variables();
        variables.filter(|variable| variable.is_block_argument())
    };
    let any_used = arguments().any(Variable::is_referenced);
    if !any_used && !block.is_lambda() && !block.is_method("define_method") {
        return if arguments().count() > 1 {
            "You can omit all the arguments if you don't care about them.".into()
        } else {
            "You can omit the argument if you don't care about it.".into()
        };
    }
    let mut advice = format!(
        "If it's necessary, use `_` or `_{}` as an argument name to indicate that it won't be used.",
        variable.name()
    );
    if !any_used && block.is_lambda() {
        advice += " Also consider using a proc without arguments instead of a lambda if you want \
                   it to accept any arguments but don't care about them.";
    }
    advice
}
