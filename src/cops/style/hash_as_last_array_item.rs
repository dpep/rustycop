//! Adapted from RuboCop's `style/hash_as_last_array_item.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/HashAsLastArrayItem", |config| {
        let styles = [("braces", true), ("no_braces", false)];
        Ok(HashAsLastArrayItem {
            wants_braces: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct HashAsLastArrayItem {
    wants_braces: bool,
}

impl Cop for HashAsLastArrayItem {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(array) = node.parent().filter(|array| array.kind() == Kind::Array) else {
            return;
        };
        let has_braces = node.has_braces();
        if has_braces == self.wants_braces || !array.has_square_brackets() {
            return;
        }
        let first = node.first_child();
        let is_hash = |item: Node<'_>| item.kind() == Kind::Hash;
        let fits = |item: Node<'_>| is_hash(item) && item.has_braces() == self.wants_braces;
        if first.is_some_and(|first| first.is_any(&[Kind::Kwsplat, Kind::ForwardedKwrestarg]))
            || node.right_sibling().is_some()
            || node.left_sibling().is_some_and(is_hash)
            || array.children().all(fits)
        {
            return;
        }
        if self.wants_braces {
            cx.offense_with_fix(node, "Wrap hash in `{` and `}`.", |fixer, cx| {
                if node.is_single_line() || node.first_line() == array.first_line() {
                    return fixer.wrap(node, "{", "}");
                }
                let indentation = " ".repeat(cx.column(node.span().start) as usize);
                fixer.wrap(
                    node,
                    format!("{{\n{indentation}"),
                    format!("\n{indentation}}}"),
                );
            });
        } else if let (Some(begin), Some(end), Some(_)) =
            (node.loc(Part::Begin), node.loc(Part::End), first)
        {
            cx.offense_with_fix(node, "Omit the braces around the hash.", |fixer, cx| {
                let after = Space {
                    side: Side::Right,
                    ..Space::default()
                };
                let comma = with_surrounding_space(cx, node, after).end;
                if cx.source().text()[comma as usize..].starts_with(',') {
                    fixer.remove(Span::new(comma, comma + 1));
                }
                fixer.remove(begin);
                fixer.remove(end);
            });
        }
    }
}
