//! Adapted from RuboCop's `lint/non_atomic_file_operation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::heredoc;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Literal, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NonAtomicFileOperation", |_| {
        Ok(NonAtomicFileOperation)
    })
}

struct NonAtomicFileOperation;

impl Cop for NonAtomicFileOperation {
    fn interests(&self) -> Interests {
        Interests::new()
            .sends(&["mkdir"])
            .sends(&MAKES_ALWAYS)
            .sends(&REMOVES_FILE)
            .sends(&REMOVES_TREE)
            .sends(&REMOVES_ALWAYS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let has_constant = node.receiver().is_some_and(|it| it.kind() == Kind::Const);
        let Some(parent) = node
            .parent()
            .filter(|it| has_constant && it.kind() == Kind::If)
        else {
            return;
        };
        let (Some(condition), Some(keyword)) = (parent.condition(), parent.loc(Part::Keyword))
        else {
            return;
        };
        if condition.is_any(&[Kind::And, Kind::Or])
            || parent.else_branch().is_some()
            || has_force(node, Kind::False)
        {
            return;
        }
        let Some((check, class)) = parent.each_node().find_map(existence_check) else {
            return;
        };
        let is_same = match (check.first_argument(), node.first_argument()) {
            (Some(a), Some(b)) => a.same_code(b),
            (a, b) => a.is_none() && b.is_none(),
        };
        if !is_same {
            return;
        }
        let name = node.method_name().unwrap_or_default();
        let is_forced = MAKES_ALWAYS.contains(&name)
            || REMOVES_ALWAYS.contains(&name)
            || node.arguments().any(|it| has_force(it, Kind::True));
        if !is_forced {
            let prefer = replacement(name);
            let message = format!("Use atomic file operation method `FileUtils.{prefer}`.");
            cx.offense(node, message);
        }
        let question = check.method_name().unwrap_or_default();
        let message = format!("Remove unnecessary existence check `{class}.{question}`.");
        let at = keyword.join(condition.span());
        cx.offense_with_fix(at, message, |fixer, cx| {
            let Some(rest) = rest_to_remove(node, parent, keyword, cx) else {
                return;
            };
            if condition.is(node) && !is_forced {
                return cx.hand_over("the file operation is the condition itself");
            }
            fixer.remove(parent.loc(Part::Begin).map_or(at, |then| at.join(then)));
            if !is_forced {
                use_file_utils(fixer, node);
            }
            fixer.remove(rest);
        });
    }
}

const MAKES_ALWAYS: [&str; 3] = ["makedirs", "mkdir_p", "mkpath"];
const REMOVES_ALWAYS: [&str; 2] = ["rm_f", "rm_rf"];
const REMOVES_FILE: [&str; 7] = [
    "remove",
    "delete",
    "unlink",
    "remove_file",
    "rm",
    "rmdir",
    "safe_unlink",
];
const REMOVES_TREE: [&str; 3] = ["remove_dir", "remove_entry", "remove_entry_secure"];

fn replacement(method: &str) -> &str {
    match method {
        "mkdir" => "mkdir_p",
        _ if REMOVES_FILE.contains(&method) => "rm_f",
        _ if REMOVES_TREE.contains(&method) => "rm_rf",
        _ => method,
    }
}

/// `force: true` or `force: false`, as `value` says
fn has_force(node: Node<'_>, value: Kind) -> bool {
    node.each_node().any(|pair| {
        let key = pair.key().filter(|_| pair.kind() == Kind::Pair);
        let is_force =
            |it: Node<'_>| it.kind() == Kind::Sym && it.value() == Some(Literal::Str("force"));
        key.is_some_and(is_force) && pair.pair_value().is_some_and(|it| it.kind() == value)
    })
}

/// `send_exist_node`, with the name of the constant
fn existence_check(node: Node<'_>) -> Option<(Node<'_>, &str)> {
    let constant = node.receiver().filter(|_| node.kind() == Kind::Send)?;
    let class = constant.name().filter(|it| constant.is_global_const(it))?;
    let is_check = node.is_method("exist?") || node.is_method("exists?");
    (is_check && matches!(class, "FileTest" | "File" | "Dir" | "Shell")).then_some((node, class))
}

/// What to remove after the call, or before the `if` that follows it. `None` if the check
/// has to stay.
fn rest_to_remove(node: Node<'_>, parent: Node<'_>, keyword: Span, cx: &Cx<'_>) -> Option<Span> {
    let after = Span::new(node.span().end, node.span().end);
    if parent.is_elsif() {
        return None;
    }
    if parent.is_modifier_form() {
        return Some(after.join(Span::new(keyword.start, keyword.start)));
    }
    let end = parent.loc(Part::End)?;
    let heredoc = heredoc::ends_of(node).map(|it| it.end).max();
    let to_end = Span::new(heredoc.unwrap_or(0).max(after.end), end.end);
    let has_comment = (cx.line(to_end.start)..=cx.line(to_end.end))
        .any(|line| cx.comment_on_line(line).is_some());
    let line = cx.source().line_span(cx.line(end.start));
    let rest = cx
        .text(Span::new(end.end, line.end))
        .trim_start_matches(is_space);
    let is_followed = !rest.is_empty() && !rest.starts_with('#');
    if is_followed && (!node.is_parenthesized() || heredoc.is_some() || has_comment) {
        return None;
    }
    Some(if has_comment { end } else { to_end })
}

/// `autocorrect_replace_method`
fn use_file_utils(fixer: &mut Fixer, node: Node<'_>) {
    let Some(receiver) = node.receiver() else {
        return;
    };
    let (Some(class), Some(name)) = (receiver.loc(Part::Name), node.selector()) else {
        return;
    };
    let prefer = replacement(node.method_name().unwrap_or_default());
    fixer.replace(class, "FileUtils");
    fixer.replace(name, prefer);
    let mut arguments = node.arguments();
    let mode = arguments.nth(1).filter(|_| arguments.is_empty());
    if let Some(mode) = mode
        && prefer == "mkdir_p"
        && receiver.const_name().as_deref() == Some("Dir")
    {
        fixer.insert_before(mode, "mode: ");
    }
}
