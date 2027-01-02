//! Adapted from RuboCop's `style/redundant_interpolation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_literal::percent_type;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantInterpolation", |config| {
        let has_void_patterns = config.target_ruby() >= (3, 0);
        Ok(RedundantInterpolation { has_void_patterns })
    })
}

struct RedundantInterpolation {
    /// `a => b` has no value.
    has_void_patterns: bool,
}

impl Cop for RedundantInterpolation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut parts = node.children();
        let (Some(part), None) = (parts.next(), parts.next()) else {
            return;
        };
        let is_in = |kind| node.parent().is_some_and(|parent| parent.kind() == kind);
        if !(part.kind() == Kind::Begin || is_variable(part))
            || is_in(Kind::Dstr)
            || is_in(Kind::Array)
                && node
                    .parent()
                    .is_some_and(|it| percent_type(cx, it).is_some())
            || self.is_void(part)
        {
            return;
        }
        let message = "Prefer `to_s` over string interpolation.";
        cx.offense_with_fix(node, message, |fixer, _| {
            if part.kind() != Kind::Begin {
                fixer.replace(node, format!("{}.to_s", part.source()));
            } else if let Some(only) = simple_part(part) {
                replace_with(fixer, node, only);
            } else {
                let delimiters = [node, part].map(|it| it.loc(Part::Begin).zip(it.loc(Part::End)));
                let [Some((quote, end_quote)), Some((begin, end))] = delimiters else {
                    return;
                };
                fixer.replace(quote, "");
                fixer.replace(end_quote, "");
                fixer.replace(begin, "(");
                fixer.replace(end, ").to_s");
            }
        });
    }
}

impl RedundantInterpolation {
    /// `void_value?`
    fn is_void(&self, node: Node<'_>) -> bool {
        use Kind::*;
        let is_void = |it: Option<Node<'_>>| it.is_some_and(|it| self.is_void(it));
        match node.kind() {
            Return | Break | Next | Redo | Retry => true,
            MatchPattern => self.has_void_patterns,
            Begin | Kwbegin => is_void(node.children().last()),
            If => is_void(node.if_branch()) && is_void(node.else_branch()),
            Rescue => {
                is_void(node.body())
                    && match node.loc(Part::Else) {
                        Some(_) => is_void(node.else_branch()),
                        None => node.resbody_branches().all(|it| is_void(it.body())),
                    }
            }
            Ensure => is_void(node.place(0)) || is_void(node.place(1)),
            _ => false,
        }
    }
}

fn is_variable(node: Node<'_>) -> bool {
    use Kind::*;
    node.is_any(&[Ivar, Gvar, Cvar, Lvar, NthRef, BackRef])
}

/// `single_variable_interpolation?`: what is inside, if it needs no parentheses.
fn simple_part(part: Node<'_>) -> Option<Node<'_>> {
    let mut inside = part.children();
    let only = inside.next().filter(|_| inside.next().is_none())?;
    let is_call = only.kind() == Kind::Send && !only.is_operator_method();
    (only.last_line() == part.last_line() && (is_variable(only) || is_call)).then_some(only)
}

fn replace_with(fixer: &mut Fixer, node: Node<'_>, only: Node<'_>) {
    let mut suffix = ".to_s";
    let first = only.first_argument().filter(|_| !only.is_parenthesized());
    if only.kind() == Kind::Send
        && let Some((first, selector)) = first.zip(only.selector())
    {
        fixer.replace(Span::new(selector.end, first.span().start), "(");
        suffix = ").to_s";
    }
    fixer.remove(Span::new(node.span().start, only.span().start));
    fixer.replace(Span::new(only.span().end, node.span().end), suffix);
}
