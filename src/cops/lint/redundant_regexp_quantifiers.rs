//! Adapted from RuboCop's `lint/redundant_regexp_quantifiers.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::regexp_tree::{Expr, Part, Quantifier, Regexp};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/RedundantRegexpQuantifiers", |_| {
        Ok(RedundantRegexpQuantifiers)
    })
}

struct RedundantRegexpQuantifiers;

impl Cop for RedundantRegexpQuantifiers {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Regexp])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.has_interpolation() {
            return;
        }
        let Some(regexp) = Regexp::of(node, cx) else {
            return;
        };
        let mut seen: HashSet<*const Expr> = HashSet::new();
        for group in regexp.exprs() {
            if seen.contains(&std::ptr::from_ref(group)) || !is_redundant_group(group) {
                continue;
            }
            let Some(outer) = mergeable(group) else {
                continue;
            };
            for inside in group.inside() {
                seen.insert(inside);
                if !is_redundant_group(inside) && inside.part != Part::Set && !inside.is_terminal()
                {
                    break;
                }
                let Some(inner) = mergeable(inside) else {
                    continue;
                };
                let merged = if inner.1 == outer.1 { inner.1 } else { "*" };
                let message = format!(
                    "Replace redundant quantifiers `{}` and `{}` with a single `{merged}`.",
                    cx.text(regexp.span(inner.0.start, inner.0.end)),
                    cx.text(regexp.span(outer.0.start, outer.0.end)),
                );
                let at = regexp.span(inner.0.start, outer.0.end);
                cx.offense_with_fix(at, message, |fixer, _| {
                    fixer.remove(regexp.span(outer.0.start, outer.0.end));
                    fixer.replace(regexp.span(inner.0.start, inner.0.end), merged);
                });
            }
        }
    }
}

fn is_redundant_group(expr: &Expr) -> bool {
    let mut code = expr.children.iter().filter(|e| e.part != Part::FreeSpace);
    expr.part == Part::Passive && code.next().is_some() && code.next().is_none()
}

/// The quantifier and its short form.
fn mergeable(expr: &Expr) -> Option<(&Quantifier, &'static str)> {
    let quantifier = expr.quantifier.as_ref().filter(|q| q.is_greedy)?;
    let short = match (quantifier.min, quantifier.max) {
        (0, None) => "*",
        (0, Some(1)) => "?",
        (1, None) => "+",
        _ => return None,
    };
    Some((quantifier, short))
}
