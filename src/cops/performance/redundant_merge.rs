//! Adapted from rubocop-performance's `performance/redundant_merge.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::util::{is_pure, is_space, only};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/RedundantMerge", |config| {
        Ok(RedundantMerge {
            max_pairs: config.limit_or("MaxKeyValuePairs", 2)?,
            width: Alignment::new(config).width.max(0) as usize,
        })
    })
}

struct RedundantMerge {
    max_pairs: i64,
    /// Of a level of indentation
    width: usize,
}

impl Cop for RedundantMerge {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["merge!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let hash = only(node.arguments()).filter(|it| it.kind() == Kind::Hash);
        let (Some(receiver), Some(hash)) = (node.receiver(), hash) else {
            return;
        };
        let pairs: Vec<Node<'_>> = hash.children().collect();
        if pairs.is_empty()
            || pairs.len() as i64 > self.max_pairs
            || pairs.len() > 1 && !is_pure(receiver)
            || pairs.iter().any(|it| it.kind() == Kind::Kwsplat)
        {
            return;
        }
        if node.is_value_used() {
            match is_memo_of_block(receiver, node) {
                Some(true) => {}
                Some(false) => return,
                None => return cx.hand_over("RuboCop fails on a memo in parentheses"),
            }
        }
        let assignment = |pair: &Node<'_>| {
            let (key, value) = (pair.place(0)?, pair.place(1)?);
            let colon = if key.kind() == Kind::Sym && pair.has_colon() {
                ":"
            } else {
                ""
            };
            let (receiver, key, value) = (receiver.source(), key.source(), value.source());
            Some(format!("{receiver}[{colon}{key}] = {value}"))
        };
        let Some(assignments) = pairs.iter().map(assignment).collect::<Option<Vec<_>>>() else {
            return cx.hand_over("RuboCop fails on `merge!(**)`");
        };
        let prefer = assignments.join("; ");
        let message = format!("Use `{prefer}` instead of `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, cx| {
            let code = assignments.join("\n");
            let Some(parent) = node.parent().filter(|_| assignments.len() > 1) else {
                return fixer.replace(node, code);
            };
            let line = cx.line_text(node.first_line());
            let leading = &line[..line.len() - line.trim_start_matches(is_space).len()];
            let is_modifier =
                parent.is_any(&[Kind::If, Kind::While, Kind::Until]) && parent.is_modifier_form();
            if !is_modifier {
                return fixer.replace(node, code.replace('\n', &format!("\n{leading}")));
            }
            let indent = " ".repeat(self.width);
            let body = code.replace('\n', &format!("\n{indent}{leading}"));
            let keyword = parent.loc(Part::Keyword).map_or("", |it| cx.text(it));
            let condition = parent.condition().map_or("", Node::source);
            let code = format!("{keyword} {condition}\n{leading}{indent}{body}\n{leading}end");
            fixer.replace(parent, code);
        });
    }
}

/// `EachWithObjectInspector#value_used?`: whether `receiver` is the object of the
/// `each_with_object` block that `node` is right inside. `None` where it raises.
fn is_memo_of_block(receiver: Node<'_>, node: Node<'_>) -> Option<bool> {
    let calls = std::iter::successors(Some(receiver), |it| {
        it.receiver().filter(|_| it.kind() == Kind::Send)
    });
    let Some(memo) = calls.last().filter(|it| it.kind() == Kind::Lvar) else {
        return Some(false);
    };
    let parent = node.parent().and_then(|it| match it.kind() {
        Kind::Begin => it.parent(),
        _ => Some(it),
    });
    let Some(block) = parent.filter(|it| it.kind() == Kind::Block) else {
        return Some(false);
    };
    let is_each_with_object = block.send_node().is_some_and(|it| {
        it.kind() == Kind::Send
            && it.is_method("each_with_object")
            && only(it.arguments()).is_some()
    });
    let mut parameters = block.arguments();
    let (Some(_), Some(object), None) = (parameters.next(), parameters.next(), parameters.next())
    else {
        return Some(false);
    };
    match is_each_with_object {
        true => Some(object.name()? == memo.name()?),
        false => Some(false),
    }
}
