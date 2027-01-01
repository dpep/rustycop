use crate::cops::support::alignment::elements_have_fixed_indentation;
use crate::cops::support::multiline_element_indentation::{
    BaseKind, ElementIndentation, ElementStyle, Place,
};
use crate::cops::support::util::{begins_its_line, same_line};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/FirstArrayElementIndentation", |config| {
        Ok(FirstArrayElementIndentation {
            indentation: ElementIndentation::new(config, "align_brackets")?,
            others_are_fixed: elements_have_fixed_indentation(config),
        })
    })
}

struct FirstArrayElementIndentation {
    indentation: ElementIndentation,
    /// `Layout/ArrayAlignment` indents by a fixed width.
    others_are_fixed: bool,
}

impl Cop for FirstArrayElementIndentation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, array: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(begin), Some(end)) = (array.loc(Part::Begin), array.loc(Part::End)) else {
            return;
        };
        let first = array.first_child();
        if first.is_some_and(|first| same_line(cx, first, begin))
            || first.is_none() && !begins_its_line(cx, end)
        {
            return;
        }
        let place = Place::of(array, begin, true, cx);
        if self.others_are_fixed && self.conflicts_with_array_alignment(array, place, cx) {
            return;
        }
        if let Some(first) = first {
            let message = |kind| self.message(kind);
            self.indentation
                .check_first(first, place, 0, cx, message, |fixer, by, cx| {
                    self.indentation.alignment.shift(fixer, first, by, cx);
                });
        }
        self.indentation
            .check_closing_bracket(end, first, place, cx, bracket_message);
    }
}

impl FirstArrayElementIndentation {
    fn conflicts_with_array_alignment(&self, array: Node<'_>, place: Place, cx: &Cx<'_>) -> bool {
        if self.indentation.style.chosen() != ElementStyle::Consistent {
            return true;
        }
        // `Layout/ArrayAlignment` leaves an array with one element alone.
        let has_several = array.children().nth(1).is_some();
        let base = || self.indentation.base(array.first_child(), place, cx);
        has_several && base().1 != BaseKind::StartOfLine
    }

    fn message(&self, base: BaseKind) -> String {
        let width = self.indentation.alignment.width;
        let base = match base {
            BaseKind::Bracket => "the position of the opening bracket",
            BaseKind::AfterParenthesis => "the first position after the preceding left parenthesis",
            BaseKind::ParentKey => "the parent hash key",
            BaseKind::StartOfLine => "the start of the line where the left square bracket is",
        };
        format!("Use {width} spaces for indentation in an array, relative to {base}.")
    }
}

fn bracket_message(base: BaseKind) -> String {
    let base = match base {
        BaseKind::Bracket => "left bracket",
        BaseKind::AfterParenthesis => "first position after the preceding left parenthesis",
        BaseKind::ParentKey => "parent hash key",
        BaseKind::StartOfLine => "start of the line where the left bracket is",
    };
    format!("Indent the right bracket the same as the {base}.")
}
