//! Adapted from RuboCop's `style/redundant_sort.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantSort", |_config| Ok(RedundantSort))
}

struct RedundantSort;

impl Cop for RedundantSort {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["sort", "sort_by"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let parents = node.ancestors().take(2);
        let found = parents
            .filter_map(|accessor| Some((accessor, redundant_sort(accessor)?)))
            .next();
        let Some((accessor, (sort, takes_least))) = found else {
            return;
        };
        let (Some(receiver), Some(name), Some(sorter)) =
            (accessor.receiver(), accessor.selector(), sort.selector())
        else {
            return;
        };
        let start = accessor.loc(Part::Dot).unwrap_or(name).start;
        let between = cx.text(Span::new(receiver.span().end, start));
        let has_break = between.contains('\n');
        let is_blank = between.chars().all(is_space);
        let operator = accessor
            .parent()
            .filter(|parent| parent.is_any(&[Kind::And, Kind::Or]))
            .and_then(|parent| parent.loc(Part::Operator));
        if operator.is_none() && has_break && !is_blank && has_code_after(accessor, cx) {
            return;
        }
        let method = sort.method_name().unwrap_or_default();
        let suggestion = format!(
            "{}{}",
            if takes_least { "min" } else { "max" },
            method.strip_prefix("sort").unwrap_or_default()
        );
        let end = accessor.span().end;
        let message = format!(
            "Use `{suggestion}` instead of `{method}...{}`.",
            cx.text(Span::new(name.start, end))
        );
        cx.offense_with_fix(Span::new(sorter.start, end), message, |fixer, cx| {
            fixer.replace(sorter, suggestion);
            if has_break && is_blank {
                fixer.remove(Span::new(receiver.span().end, end));
                return;
            }
            fixer.remove(Span::new(start, end));
            if let Some(operator) = operator {
                fixer.insert_after(receiver, format!(" {}", cx.text(operator)));
                fixer.remove(operator);
            }
        });
    }
}

/// The `sort` of `a.sort.first` and the like, and whether the least element is taken.
fn redundant_sort(accessor: Node<'_>) -> Option<(Node<'_>, bool)> {
    if !accessor.kind().is_call() {
        return None;
    }
    let mut arguments = accessor.arguments();
    let index = (arguments.next(), arguments.next());
    let takes_least = match (accessor.method_name()?, index) {
        ("first", (None, None)) => true,
        ("last", (None, None)) => false,
        ("[]" | "at" | "slice", (Some(index), None)) => match index.value() {
            Some(Literal::Int(0)) => true,
            Some(Literal::Int(-1)) => false,
            _ => return None,
        },
        _ => return None,
    };
    let receiver = accessor.receiver()?;
    let sort = receiver.send_node().unwrap_or(receiver);
    let given = match (sort.kind().is_call(), sort.method_name()?) {
        (true, "sort") => 0,
        (true, "sort_by") => usize::from(!receiver.kind().is_any_block()),
        _ => return None,
    };
    (sort.arguments().count() == given).then_some((sort, takes_least))
}

/// Something that would end up after the comment.
fn has_code_after(accessor: Node<'_>, cx: &Cx<'_>) -> bool {
    let end = accessor.span().end;
    let rest = cx
        .source()
        .slice(Span::new(end, cx.source().text().len() as u32));
    let rest = rest.split('\n').next().unwrap_or_default();
    let rest = rest.trim_matches(is_space);
    !rest.is_empty() && !rest.starts_with(['#', '.', ')', ']', '}']) && !rest.starts_with("&.")
}
