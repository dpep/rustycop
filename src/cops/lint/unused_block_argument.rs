//! Adapted from RuboCop's `lint/unused_block_argument.rb`, `mixin/unused_argument.rb`
//! and `correctors/unused_arg_corrector.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span, Value, Variable};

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
            if variable.is_referenced() || variable.should_be_unused() || self.allows(variable) {
                continue;
            }
            cx.offense_with_fix(variable.name_span(), message(variable), |fixer, cx| {
                let argument = variable.declaration();
                if argument.kind() == Kind::Blockarg {
                    fixer.remove(with_comma_and_space_before(argument, cx));
                } else if !variable.is_keyword_argument() {
                    fixer.replace(variable.name_span(), format!("_{}", variable.name()));
                }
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

/// The blanks before it, the newlines before those, and then the commas.
fn with_comma_and_space_before(argument: Node<'_>, cx: &Cx<'_>) -> Span {
    let at = argument.span();
    let before = &cx.source().text()[..at.start as usize];
    let before = before.trim_end_matches([' ', '\t']).trim_end_matches('\n');
    Span::new(before.trim_end_matches(',').len() as u32, at.end)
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
