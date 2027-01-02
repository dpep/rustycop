//! Adapted from RuboCop's `naming/binary_operator_parameter_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/BinaryOperatorParameterName", |_config| {
        let word = RubyRegex::new(r"\A[[:word:]]").map_err(ConfigError)?;
        Ok(BinaryOperatorParameterName { word })
    })
}

struct BinaryOperatorParameterName {
    /// The start of a name that isn't an operator.
    word: RubyRegex,
}

impl Cop for BinaryOperatorParameterName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Def])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(operator) = node.name().filter(|name| self.is_operator(name)) else {
            return;
        };
        let Some(parameter) = node.first_argument().filter(|it| it.kind() == Kind::Arg) else {
            return;
        };
        let name = parameter.source();
        if parameter.right_sibling().is_some() || matches!(name, "other" | "_other") {
            return;
        }
        let message =
            format!("When defining the `{operator}` operator, name its argument `other`.");
        cx.offense_with_fix(parameter, message, |fixer, _| {
            fixer.replace(parameter, "other");
            for variable in node.descendants() {
                if !variable.is_any(&[Kind::Lvar, Kind::Lvasgn]) || variable.name() != Some(name) {
                    continue;
                }
                let mut around = variable.ancestors().take_while(|it| !it.is(node));
                if !around.any(|it| it.kind() == Kind::Block && has_parameter(it, name)) {
                    fixer.replace(variable.loc(Part::Name).unwrap_or(variable.span()), "other");
                }
            }
        });
    }
}

impl BinaryOperatorParameterName {
    /// `op_method?`
    fn is_operator(&self, name: &str) -> bool {
        let excluded = ["+@", "-@", "[]", "[]=", "<<", "===", "`", "=~"];
        matches!(name, "eql?" | "equal?")
            || !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && !excluded.contains(&name)
                && !self.word.is_match(name)
    }
}

/// `redeclares?`
fn has_parameter(block: Node<'_>, name: &str) -> bool {
    block.arguments().any(|it| it.name() == Some(name))
}
