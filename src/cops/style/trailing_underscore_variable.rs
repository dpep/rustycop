//! Adapted from RuboCop's `style/trailing_underscore_variable.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::parentheses::has_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/TrailingUnderscoreVariable", |config| {
        let only_bare = config.is_on("AllowNamedUnderscoreVariables");
        Ok(TrailingUnderscoreVariable { only_bare })
    })
}

struct TrailingUnderscoreVariable {
    /// `_a` has a name worth keeping.
    only_bare: bool,
}

impl Cop for TrailingUnderscoreVariable {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Masgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(targets), Some(value)) = (node.lhs(), node.rhs()) else {
            return;
        };
        let mut unneeded = Vec::new();
        self.collect(targets, Some((node, value)), &mut unneeded);
        for (at, code) in unneeded {
            let closing = if code == "[" { "]" } else { "" };
            let before = cx.text(Span::new(node.span().start, at.start));
            let after = cx.text(Span::new(at.end, node.span().end));
            let message = format!(
                "Do not use trailing `_`s in parallel assignment. Prefer \
                 `{before}{code}{after}{closing}`."
            );
            cx.offense_with_fix(at, message, |fixer, _| {
                fixer.replace(at, code);
                if !closing.is_empty() {
                    fixer.insert_after(node, closing);
                }
            });
        }
    }
}

impl TrailingUnderscoreVariable {
    /// `unneeded_ranges`: what to replace, and with what. `whole` is the assignment and its
    /// value, if these targets are all it has.
    fn collect<'a>(
        &self,
        targets: Node<'a>,
        whole: Option<(Node<'a>, Node<'a>)>,
        out: &mut Vec<(Span, &'static str)>,
    ) {
        for nested in targets.children().filter(|it| it.kind() == Kind::Mlhs) {
            self.collect(nested, None, out);
        }
        let Some(first) = self.first_unneeded(targets) else {
            return;
        };
        let (at, from) = (targets.span(), first.span().start);
        let is_all = targets
            .first_child()
            .is_some_and(|it| it.span() == first.span());
        out.push(match whole {
            Some((_, value)) if is_all => {
                let needs_brackets = value.kind() == Kind::Array && !value.is_bracketed();
                let code = if needs_brackets { "[" } else { "" };
                (Span::new(at.start, value.span().start), code)
            }
            None if is_all => (at, "_"),
            _ if has_parentheses(targets) => (Span::new(from - 1, at.end - 1), ""),
            _ => {
                let operator = whole.and_then(|(node, _)| node.loc(Part::Operator));
                (Span::new(from, operator.map_or(at.end, |it| it.start)), "")
            }
        });
    }

    /// `find_first_offense`
    fn first_unneeded<'a>(&self, targets: Node<'a>) -> Option<Node<'a>> {
        let targets: Vec<Node<'a>> = targets.children().collect();
        let unneeded = targets.iter().rev().take_while(|it| self.is_unneeded(**it));
        let first = *unneeded.last()?;
        // RuboCop looks for it by its code.
        let index = targets.iter().rposition(|it| it.same_code(first))?;
        let has_splat = targets[..index].iter().any(|it| it.kind() == Kind::Splat);
        (!has_splat).then_some(first)
    }

    fn is_unneeded(&self, target: Node<'_>) -> bool {
        let variable = match target.kind() {
            Kind::Splat => target.first_child(),
            _ => Some(target),
        };
        let variable = variable.filter(|it| it.kind() == Kind::Lvasgn);
        variable.and_then(Node::name).is_some_and(|name| {
            if self.only_bare {
                name == "_"
            } else {
                name.starts_with('_')
            }
        })
    }
}
