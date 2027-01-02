//! Adapted from RuboCop's `style/redundant_each.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantEach", |_| Ok(RedundantEach))
}

struct RedundantEach;

impl Cop for RedundantEach {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["each", "each_with_index", "each_with_object"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(other) = other_loop(node) else {
            return;
        };
        let Some(name) = node.selector() else {
            return;
        };
        let (message, prefer) = match node.method_name() {
            Some("each_with_index") => {
                let message = "Use `with_index` to remove redundant `each`.";
                (message, "with_index")
            }
            Some("each_with_object") => {
                let message = "Use `with_object` to remove redundant `each`.";
                (message, "with_object")
            }
            _ => {
                let next = node.parent().filter(|_| node.is_chained());
                let (at, between) = match next.and_then(|it| it.loc(Part::Dot)) {
                    Some(dot) => (name.to(dot), Span::new(name.end, dot.start)),
                    None => match node.loc(Part::Dot) {
                        Some(dot) => (dot.to(name), Span::new(dot.end, name.start)),
                        None => {
                            return cx.hand_over("an `each` that looks like another's receiver");
                        }
                    },
                };
                cx.offense_with_fix(at, "Remove redundant `each`.", |fixer, cx| {
                    if is_removable(between, cx) {
                        remove_each(fixer, at, other, cx);
                    }
                });
                return;
            }
        };
        cx.offense_with_fix(name, message, |fixer, _| fixer.replace(name, prefer));
    }
}

/// `redundant_each_method`: the call that goes through the collection already
fn other_loop(node: Node<'_>) -> Option<Node<'_>> {
    let takes_block = |it: Node<'_>| {
        let last = it.last_argument();
        last.is_some_and(|last| last.kind() == Kind::BlockPass)
    };
    if takes_block(node) {
        return None;
    }
    let is_each = node.is_method("each");
    if is_each && !node.parent().is_some_and(|it| it.kind().is_any_block()) {
        let calls = node.ancestors().filter(|it| it.kind().is_call());
        let mut loops = calls.filter(|it| {
            let name = it.method_name().unwrap_or_default();
            matches!(
                name,
                "each" | "each_with_index" | "each_with_object" | "reverse_each"
            )
        });
        let next = loops.find(|it| it.receiver().is_some_and(|it| it.same_code(node)));
        if next.is_some() {
            return next;
        }
    }
    let before = node.receiver().filter(|it| it.kind().is_call())?;
    let name = before.method_name()?;
    let is_loop = name == "reverse_each" || !is_each && name.starts_with("each_");
    (is_loop && !takes_block(before)).then_some(before)
}

/// `removable_each?`: nothing, or `()`, is between the name and its dot.
fn is_removable(between: Span, cx: &Cx<'_>) -> bool {
    let trim = |text: &'_ str| text.trim_matches(|c| is_space(c) || c == '\\').to_owned();
    let between = trim(cx.text(between));
    let inside = between
        .strip_prefix('(')
        .and_then(|it| it.strip_suffix(')'));
    inside.map_or(between.is_empty(), |it| trim(it).is_empty())
}

fn remove_each(fixer: &mut Fixer, at: Span, other: Node<'_>, cx: &Cx<'_>) {
    let mut redundant = at;
    let end = other.span().end;
    if end < at.start {
        let gap = Span::new(end, at.start);
        if !cx.text(gap).trim_matches(is_space).is_empty() {
            return;
        }
        redundant.start = end;
    }
    fixer.remove(redundant);
    let prefer = match other.method_name() {
        Some("each_with_index") => "each.with_index",
        Some("each_with_object") => "each.with_object",
        _ => return,
    };
    if let Some(name) = other.selector() {
        fixer.replace(name, prefer);
    }
}
