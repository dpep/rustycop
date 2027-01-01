//! Adapted from RuboCop's `lint/underscore_prefixed_variable_name.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnderscorePrefixedVariableName", |config| {
        let allowed = config.get("AllowKeywordBlockArguments");
        Ok(UnderscorePrefixedVariableName {
            allows_block_keywords: allowed.is_some_and(Value::is_truthy),
        })
    })
}

struct UnderscorePrefixedVariableName {
    allows_block_keywords: bool,
}

impl Cop for UnderscorePrefixedVariableName {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        for variable in cx.scopes().flat_map(|scope| scope.variables()) {
            let is_read = || {
                variable
                    .references()
                    .any(|reference| reference.is_explicit())
            };
            let is_allowed = || {
                self.allows_block_keywords
                    && variable.is_block_argument()
                    && variable.is_keyword_argument()
            };
            if variable.should_be_unused() && is_read() && !is_allowed() {
                let message = "Do not use prefix `_` for a variable that is used.";
                cx.offense(variable.name_span(), message);
            }
        }
    }
}
