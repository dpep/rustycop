//! Adapted from RuboCop's `lint/duplicate_regexp_character_class_element.rb` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::regexp_tree::{Part, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateRegexpCharacterClassElement", |_| {
        Ok(DuplicateRegexpCharacterClassElement)
    })
}

struct DuplicateRegexpCharacterClassElement;

impl Cop for DuplicateRegexpCharacterClassElement {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.source().contains('[') {
            return;
        }
        let Some(regexp) = Regexp::of(node, cx) else {
            return;
        };
        let interpolations = node.children().filter(|part| part.kind() == Kind::Begin);
        let interpolations: Vec<Span> = interpolations.map(Node::span).collect();
        let is_set = |part| matches!(part, Part::Set | Part::Range);
        for set in regexp.exprs().filter(|expr| is_set(expr.part)) {
            let mut seen = HashSet::new();
            for element in &set.children {
                let at = regexp.body(element);
                let overlaps = |it: &Span| it.start < at.end && at.start < it.end;
                if !interpolations.iter().any(overlaps) && !seen.insert(regexp.text(element)) {
                    let message = "Duplicate element inside regexp character class";
                    cx.offense_with_fix(at, message, |fixer, _| fixer.remove(at));
                }
            }
        }
    }
}
