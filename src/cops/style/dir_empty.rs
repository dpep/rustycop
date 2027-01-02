//! Adapted from RuboCop's `style/dir_empty.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/DirEmpty", |_| Ok(DirEmpty)).min_ruby(2, 4)
}

struct DirEmpty;

impl Cop for DirEmpty {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Dir"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let listing = Some(node).filter(|it| it.is_global_const("Dir"));
        let Some(listing) = listing.and_then(sent_to) else {
            return;
        };
        let mut arguments = listing.arguments();
        let Some(path) = arguments.next().filter(|_| arguments.is_empty()) else {
            return;
        };
        // A block gives `none?` another meaning.
        let Some(check) = check(listing).filter(|it| !it.has_block()) else {
            return;
        };
        let bang = match check.method_name() {
            Some("!=" | ">") => "!",
            _ => "",
        };
        let replacement = format!("{bang}{}.empty?({})", node.source(), path.source());
        let message = format!("Use `{replacement}` instead.");
        cx.offense_with_fix(check, message, |fixer, _| fixer.replace(check, replacement));
    }
}

/// The call that asks whether there is anything in what `Dir` lists
fn check(listing: Node<'_>) -> Option<Node<'_>> {
    let call = sent_to(listing)?;
    let (is_asked, size) = match listing.method_name()? {
        "entries" => (false, 2),
        "children" => (call.is_method("empty?"), 0),
        "each_child" => return (call.is_method("none?") && !call.has_arguments()).then_some(call),
        _ => return None,
    };
    if call.has_arguments() {
        return None;
    }
    if is_asked {
        return Some(call);
    }
    let comparison = sent_to(call).filter(|_| call.is_method("size"))?;
    let mut arguments = comparison.arguments();
    let number = arguments.next().filter(|_| arguments.is_empty())?;
    let is_comparison = matches!(comparison.method_name()?, "==" | "!=" | ">");
    (is_comparison && number.value() == Some(Literal::Int(size))).then_some(comparison)
}
