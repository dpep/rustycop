//! Adapted from RuboCop's `style/variable_interpolation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/VariableInterpolation", |_config| {
        Ok(VariableInterpolation)
    })
}

struct VariableInterpolation;

impl Cop for VariableInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr, Kind::Xstr, Kind::Dsym, Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        for variable in node.children().filter(|it| it.is_any(&VARIABLES)) {
            let name = variable.source();
            let message =
                format!("Replace interpolated variable `{name}` with expression `#{{{name}}}`.");
            cx.offense_with_fix(variable, message, |fixer, _| {
                fixer.replace(variable, format!("{{{name}}}"));
            });
        }
    }
}

const VARIABLES: [Kind; 5] = [
    Kind::Ivar,
    Kind::Gvar,
    Kind::Cvar,
    Kind::NthRef,
    Kind::BackRef,
];
