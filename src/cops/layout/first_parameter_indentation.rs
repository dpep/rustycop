//! Adapted from RuboCop's `layout/first_parameter_indentation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::parameters_have_fixed_indentation;
use crate::cops::support::multiline_element_indentation::{
    ElementIndentation, ElementStyle, Place,
};
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/FirstParameterIndentation", |config| {
        Ok(FirstParameterIndentation {
            indentation: ElementIndentation::new(config, "align_parentheses")?,
            others_are_fixed: parameters_have_fixed_indentation(config),
        })
    })
}

struct FirstParameterIndentation {
    indentation: ElementIndentation,
    /// `Layout/ParameterAlignment` indents by a fixed width.
    others_are_fixed: bool,
}

impl Cop for FirstParameterIndentation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(args) = node.args() else {
            return;
        };
        let (Some(first), Some(parenthesis)) = (args.first_child(), args.loc(Part::Begin)) else {
            return;
        };
        let aligns = self.indentation.style.chosen() == ElementStyle::AlignWithBracket;
        if same_line(cx, first, parenthesis)
            || aligns && self.others_are_fixed && args.children().nth(1).is_some()
        {
            return;
        }
        let place = Place::of(args, parenthesis, false, cx);
        let width = self.indentation.alignment.width;
        let base = match aligns {
            true => "the position of the opening parenthesis",
            false => "the start of the line where the left parenthesis is",
        };
        let message =
            format!("Use {width} spaces for indentation in method args, relative to {base}.");
        self.indentation.check_first(
            first,
            place,
            0,
            cx,
            |_| message,
            |fixer, by, cx| {
                self.indentation.alignment.shift(fixer, first, by, cx);
            },
        );
    }
}
