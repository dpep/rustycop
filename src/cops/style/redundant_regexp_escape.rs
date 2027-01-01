//! Adapted from RuboCop's `style/redundant_regexp_escape.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::range_help::contents;
use crate::cops::support::regexp_tree::{Expr, Part, Regexp};
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Part as Loc, RubyRegex};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantRegexpEscape", |_| {
        Ok(RedundantRegexpEscape {
            alphanumeric: RubyRegex::new("[[:alnum:]]").map_err(ConfigError)?,
        })
    })
}

struct RedundantRegexpEscape {
    alphanumeric: RubyRegex,
}

impl Cop for RedundantRegexpEscape {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.source().contains('\\') {
            return;
        }
        let (Some(begin), Some(end)) = (node.loc(Loc::Begin), node.loc(Loc::End)) else {
            return;
        };
        let delimiters = [
            cx.text(begin).chars().next_back(),
            cx.text(end).chars().next(),
        ];
        let Some(regexp) = Regexp::of(node, cx) else {
            return;
        };
        let content = contents(node).map_or("", |inside| cx.text(inside));
        let mut escapes = Vec::new();
        regexp
            .tree
            .iter()
            .for_each(|tree| collect(tree, false, &mut escapes));
        for (escape, in_set) in escapes {
            let Some(c) = regexp.text(escape)[1..].chars().next() else {
                continue;
            };
            let index = escape.start;
            let is_sigil = || matches!(c, '@' | '$') && content[..index].ends_with('#');
            let is_needed = || match in_set {
                true => c == '-' && !is_at_edge(content, index),
                false => ".*+?{}()|$".contains(c),
            };
            if " \n[]^\\#".contains(c)
                || delimiters.contains(&Some(c))
                || self.alphanumeric.is_match(c.encode_utf8(&mut [0; 4]))
                || is_sigil()
                || is_needed()
            {
                continue;
            }
            let at = regexp.span(index, index + 1 + c.len_utf8());
            cx.offense_with_fix(at, "Redundant escape inside regexp literal", |fixer, _| {
                fixer.remove_leading(at, 1);
            });
        }
    }
}

/// The escapes, and whether each is in a set.
fn collect<'t>(expr: &'t Expr, in_set: bool, escapes: &mut Vec<(&'t Expr, bool)>) {
    let is_set = matches!(expr.part, Part::Set | Part::Range | Part::Intersection);
    for child in &expr.children {
        if child.part == Part::Escape {
            escapes.push((child, in_set || is_set));
        }
        collect(child, in_set || is_set, escapes);
    }
}

/// `char_class_begins_or_ends_with_escaped_hyphen?`
fn is_at_edge(content: &str, index: usize) -> bool {
    let before = &content[..index];
    content[index + 2..].starts_with(']') || before.ends_with('[') && !before.ends_with("\\[")
}
