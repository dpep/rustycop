//! Adapted from rubocop-performance's `performance/reverse_first.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ReverseFirst", |_| Ok(ReverseFirst))
}

struct ReverseFirst;

impl Cop for ReverseFirst {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["first"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_reverse =
            |it: &Node<'_>| it.kind().is_call() && it.is_method("reverse") && !it.has_arguments();
        let Some(reverse) = node.receiver().filter(is_reverse) else {
            return;
        };
        let mut arguments = node.arguments();
        let count = arguments.next();
        if count.is_some_and(|it| it.kind() != Kind::Int) || arguments.next().is_some() {
            return;
        }
        let (Some(at), Some(dot)) = (from_selector(reverse, node), node.loc(Part::Dot)) else {
            return;
        };
        let good = match count {
            Some(count) => format!("last({}){}reverse", count.source(), cx.text(dot)),
            None => "last".to_owned(),
        };
        let message = format!("Use `{good}` instead of `{}`.", cx.text(at));
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, good));
    }
}
