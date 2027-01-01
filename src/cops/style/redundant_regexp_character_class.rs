//! Adapted from RuboCop's `style/redundant_regexp_character_class.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::regexp_tree::{Part, Regexp};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantRegexpCharacterClass", |_| {
        Ok(RedundantRegexpCharacterClass)
    })
}

struct RedundantRegexpCharacterClass;

impl Cop for RedundantRegexpCharacterClass {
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
        let is_extended = node.has_regexp_option('x');
        for set in regexp.exprs() {
            let [single] = &set.children[..] else {
                continue;
            };
            let is_set = |part| matches!(part, Part::Set | Part::Range | Part::Intersection);
            if set.part != Part::Set
                || set.is_negative
                || is_set(single.part)
                || single.part == Part::Posix
            {
                continue;
            }
            let element = regexp.text(single);
            let is_reference = element.len() == 2
                && element.starts_with('\\')
                && element.ends_with(|c| matches!(c, '1'..='9'));
            if is_extended && element.contains(is_space)
                || element == "\\b"
                || is_reference
                || element.starts_with("\\u{") && element.contains(' ')
                || ".*+?{}()|$".contains(element)
            {
                continue;
            }
            let body = regexp.body(set);
            let class = cx.text(body);
            let mut element = class[1..class.len() - 1].to_owned();
            if class == "[#]" {
                element.insert(0, '\\');
            }
            let message = format!(
                "Redundant single-element character class, `{class}` can be replaced with \
                 `{element}`."
            );
            cx.offense_with_fix(body, message, |fixer, _| fixer.replace(body, element));
        }
    }
}
