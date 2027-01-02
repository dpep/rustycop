//! Adapted from RuboCop's `style/select_by_regexp.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::select_by::{grep, is_on_hash, report};
use crate::cops::support::util::{only, only_parameter};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SelectByRegexp", |config| {
        let ruby = config.target_ruby();
        Ok(SelectByRegexp {
            ruby,
            has_grep_v: ruby > (2, 2),
        })
    })
}

struct SelectByRegexp {
    ruby: (u8, u8),
    has_grep_v: bool,
}

impl Cop for SelectByRegexp {
    fn interests(&self) -> Interests {
        let interests = Interests::new().blocks_of(&["select", "find_all", "reject"]);
        match self.ruby < (2, 6) {
            true => interests,
            false => interests.blocks_of(&["filter"]),
        }
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some((regexp, is_negated)) = regexp(block) else {
            return;
        };
        if is_on_hash(block) || !self.has_grep_v && grep(block, is_negated) == "grep_v" {
            return;
        }
        report(block, is_negated, regexp, "regexp match", cx);
    }
}

/// The regexp that the block matches its parameter with, and whether it takes those that don't
fn regexp(block: Node<'_>) -> Option<(Node<'_>, bool)> {
    let body = block.body()?;
    let parameter = only_parameter(block)?;
    let is_negated = body.kind() == Kind::Send && body.is_method("!") && !body.has_arguments();
    let check = match is_negated {
        true => body.receiver().and_then(|it| match it.kind() {
            Kind::Begin => only(it.children()),
            _ => Some(it),
        })?,
        false => body,
    };
    let is_parameter = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == Some(parameter);
    if check.kind() == Kind::MatchWithLvasgn {
        let mut sides = check.children();
        let (regexp, text) = (sides.next()?, sides.next()?);
        return is_parameter(text).then_some((regexp, is_negated));
    }
    let text = only(check.arguments()).filter(|_| check.kind() == Kind::Send)?;
    let is_not_matched = check.is_method("!~") && !is_negated;
    if !is_not_matched && !check.is_method("match?") && !check.is_method("=~") {
        return None;
    }
    let receiver = check.receiver()?;
    if !is_parameter(receiver) && !is_parameter(text) {
        return None;
    }
    // `find_regexp` takes any variable for the parameter when that has no name.
    let is_text =
        is_parameter(receiver) || receiver.kind() == Kind::Lvar && block.kind() != Kind::Block;
    let regexp = if is_text { text } else { receiver };
    Some((regexp, is_negated || is_not_matched))
}
