//! Adapted from RuboCop's `style/concat_array_literals.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{inspect, inspect_symbol};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Literal, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ConcatArrayLiterals", |_| Ok(ConcatArrayLiterals))
}

struct ConcatArrayLiterals;

impl Cop for ConcatArrayLiterals {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["concat"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_array = |it: Node<'_>| it.kind() == Kind::Array;
        if !node.has_arguments() || !node.arguments().all(is_array) {
            return;
        }
        let Some(selector) = node.selector() else {
            return;
        };
        let at = selector.to(node.span());
        let mut percent = node.arguments().filter(|it| it.is_percent_literal());
        let has_percent = percent.clone().next().is_some();
        let is_basic = |it: Node<'_>| matches!(it.kind(), Kind::Str | Kind::Sym);
        let prefer = match percent.all(|it| it.children().all(is_basic)) {
            true => {
                let Some(elements) = elements(node) else {
                    return cx.hand_over("an element that isn't valid UTF-8");
                };
                Some(format!("push({elements})"))
            }
            false => None,
        };
        let current = cx.text(at);
        let message = match &prefer {
            Some(prefer) => format!("Use `{prefer}` instead of `{current}`."),
            None => format!(
                "Use `push` with elements as arguments without array brackets instead of \
                 `{current}`."
            ),
        };
        cx.offense_with_fix(at, message, |fixer, cx| {
            let Some(prefer) = prefer else {
                return;
            };
            if has_percent || node.arguments().any(|it| it.children().is_empty()) {
                if cx.comments_in(at).is_empty() {
                    fixer.replace(at, prefer);
                }
            } else {
                remove_brackets(fixer, node, selector, cx);
            }
        });
    }
}

fn elements(node: Node<'_>) -> Option<String> {
    let arrays = node.arguments();
    let elements = arrays.flat_map(|array| {
        let is_percent = array.is_percent_literal();
        array.children().map(move |it| match it.value() {
            Some(Literal::Str(text)) if is_percent => Some(match it.kind() {
                Kind::Sym => inspect_symbol(text),
                _ => inspect(text),
            }),
            _ if is_percent => None,
            _ => Some(it.source().to_owned()),
        })
    });
    Some(elements.collect::<Option<Vec<_>>>()?.join(", "))
}

fn remove_brackets(fixer: &mut Fixer, node: Node<'_>, selector: Span, cx: &Cx<'_>) {
    let (Some(first), Some(last)) = (node.first_argument(), node.last_argument()) else {
        return;
    };
    let brackets = node.arguments().filter_map(|array| {
        let (open, close) = (array.loc(Part::Begin)?, array.loc(Part::End)?);
        let keeps_comma = array.is(last) && !has_trailing_comma(node, last, cx);
        let close = match array.children().last().filter(|_| !keeps_comma) {
            Some(element) => Span::new(element.span().end, close.end),
            None => close,
        };
        Some((open, close))
    });
    let brackets: Vec<(Span, Span)> = brackets.collect();
    // No comment or end of a heredoc may be lost.
    let is_plain = |close: Span| {
        let text = cx.text(close).strip_suffix(']').unwrap_or("-");
        text.chars().all(|c| matches!(c, ' ' | '\t'..='\r' | ','))
    };
    if !brackets.iter().all(|(_, close)| is_plain(*close)) {
        return;
    }
    if node.is_parenthesized() || node.is_single_line() {
        fixer.replace(selector, "push");
    } else {
        fixer.replace(Span::new(selector.start, first.span().start), "push(");
        fixer.insert_after(last.span().at_end(), ")");
    }
    for (open, close) in brackets {
        fixer.remove(open);
        fixer.remove(close);
    }
}

fn has_trailing_comma(node: Node<'_>, last: Node<'_>, cx: &Cx<'_>) -> bool {
    let rest = cx.text(Span::new(last.span().end, node.span().end));
    let rest = rest.trim_start_matches(|c| matches!(c, ' ' | '\t'..='\r' | '\\'));
    node.is_parenthesized() && rest.starts_with(',')
}
