//! Adapted from RuboCop's `style/file_empty.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/FileEmpty", |_| Ok(FileEmpty)).min_ruby(2, 4)
}

struct FileEmpty;

impl Cop for FileEmpty {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["File", "FileTest"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_file = node.is_global_const("File") || node.is_global_const("FileTest");
        let Some(call) = is_file.then_some(node).and_then(sent_to) else {
            return;
        };
        let mut arguments = call.arguments();
        let Some(path) = arguments.next().filter(|_| arguments.is_empty()) else {
            return;
        };
        let Some((check, is_negated)) = check(call) else {
            return;
        };
        let (file, path) = (node.source(), path.source());
        let bang = match check.method_name() {
            Some("==") if is_negated => "!",
            Some(">=" | "!=") if !is_negated => "!",
            _ => "",
        };
        let message = format!("Use `{file}.empty?({path})` instead.");
        cx.offense_with_fix(check, message, |fixer, _| {
            fixer.replace(check, format!("{bang}{file}.empty?({path})"));
        });
    }
}

/// `offensive?`: the call that asks whether the file has anything in it, and whether it asks
/// a `!`, as in `!File.size(a) == 0`.
fn check(call: Node<'_>) -> Option<(Node<'_>, bool)> {
    let (question, operators, nothing) = match call.method_name()? {
        "zero?" => return Some((call, false)),
        "size" => ("zero?", ["==", ">="], Literal::Int(0)),
        "read" | "binread" => ("empty?", ["==", "!="], Literal::Str("")),
        _ => return None,
    };
    let next = sent_to(call)?;
    if next.is_method(question) && !next.has_arguments() {
        return Some((next, false));
    }
    let is_negated = next.is_method("!") && !next.has_arguments();
    let comparison = if is_negated { sent_to(next)? } else { next };
    let mut arguments = comparison.arguments();
    let value = arguments.next().filter(|_| arguments.is_empty())?;
    let is_nothing = value.kind() != Kind::Sym && value.value() == Some(nothing);
    (operators.contains(&comparison.method_name()?) && is_nothing)
        .then_some((comparison, is_negated))
}
