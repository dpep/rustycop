//! Adapted from RuboCop's `layout/space_around_equals_in_parameter_default.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::surrounding_space::has_space_after;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/SpaceAroundEqualsInParameterDefault", |config| {
        let styles = [("space", true), ("no_space", false)];
        Ok(SpaceAroundEqualsInParameterDefault {
            wants_space: EnforcedStyle::new(config, &styles)?,
        })
    })
}

struct SpaceAroundEqualsInParameterDefault {
    wants_space: EnforcedStyle<bool>,
}

impl Cop for SpaceAroundEqualsInParameterDefault {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Optarg])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(name), Some(equals), Some(value)) = (
            node.loc(Part::Name),
            node.loc(Part::Operator),
            node.default_value(),
        ) else {
            return;
        };
        // RuboCop takes the three first tokens for these, and a comment is one too.
        let start = value.span().start;
        let between = Span::new(name.end, start);
        let mut tokens: Vec<Span> = cx.comments_in(between).iter().map(|c| c.span).collect();
        tokens.push(equals);
        tokens.sort_unstable_by_key(|token| token.start);
        let equals = tokens[0];
        let end = tokens.get(1).map_or(start, |token| token.start);
        let wants_space = self.wants_space.chosen();
        let spaces = [name, equals].map(|token| has_space_after(cx, token));
        if spaces == [wants_space; 2] {
            return self.wants_space.correct_style_detected(cx);
        }
        let space = Span::new(name.end, end);
        let kind = if wants_space { "missing" } else { "detected" };
        let message = format!("Surrounding space {kind} in default value assignment.");
        cx.offense_with_fix(space, message, |fixer, cx| {
            // A backslash at the end of the line.
            let after = cx
                .text(space)
                .split_once('=')
                .map_or("", |(_, after)| after);
            let rest = after.split(is_space).find(|part| !part.is_empty());
            let sign = if wants_space { " = " } else { "=" };
            fixer.replace(space, format!("{sign}{}", rest.unwrap_or_default()));
            self.wants_space.opposite_style_detected(cx);
        });
    }
}
