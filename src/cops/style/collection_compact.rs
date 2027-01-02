//! Adapted from RuboCop's `style/collection_compact.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_receivers::AllowedReceivers;
use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CollectionCompact", |config| {
        Ok(CollectionCompact {
            allowed: AllowedReceivers::new(config),
            ruby: config.target_ruby(),
        })
    })
    .min_ruby(2, 4)
}

struct CollectionCompact {
    allowed: AllowedReceivers,
    ruby: (u8, u8),
}

impl Cop for CollectionCompact {
    fn interests(&self) -> Interests {
        let interests =
            Interests::new().calls(&["reject", "reject!", "select", "select!", "grep_v"]);
        match self.ruby < (2, 6) {
            true => interests,
            false => interests.calls(&["filter", "filter!"]),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let whole = match keeps_all_but_nil(node) {
            Ok(Some(whole)) => whole,
            Ok(None) => return,
            Err(reason) => return cx.hand_over(reason),
        };
        let Some(receiver) = node.receiver() else {
            return cx.hand_over("`grep_v(nil)` without a receiver");
        };
        let is_enumerator = receiver.kind().is_call()
            && (receiver.is_method("to_enum") || receiver.is_method("lazy"));
        if self.allowed.allow(receiver) || self.ruby <= (3, 0) && is_enumerator {
            return;
        }
        let Some(name) = node.selector() else {
            return;
        };
        let good = if node.is_bang_method() {
            "compact!"
        } else {
            "compact"
        };
        let at = name.to(whole.span());
        let message = format!("Use `{good}` instead of `{}`.", cx.text(at));
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, good));
    }
}

/// The call with its block, if it leaves out every `nil`, and no more
fn keeps_all_but_nil(call: Node<'_>) -> Result<Option<Node<'_>>, &'static str> {
    let argument = only(call.arguments());
    if call.is_method("grep_v") {
        let is_nil = |it: Node<'_>| it.kind() == Kind::Nil || it.is_global_const("NilClass");
        return Ok(argument.filter(|it| is_nil(*it)).map(|_| call));
    }
    if call.receiver().is_none() {
        return Ok(None);
    }
    let rejects = call.is_method("reject") || call.is_method("reject!");
    if let Some(argument) = argument {
        let method = Some(argument).filter(|it| rejects && it.kind() == Kind::BlockPass);
        let method = method.and_then(Node::first_child);
        let is_nil = method
            .is_some_and(|it| it.kind() == Kind::Sym && it.value() == Some(Literal::Str("nil?")));
        return Ok(is_nil.then_some(call));
    }
    let Some(block) = call.block_node().filter(|_| !call.has_arguments()) else {
        return Ok(None);
    };
    let without_arguments = |it: &Node<'_>| it.kind().is_call() && !it.has_arguments();
    let mut question = block.body().filter(without_arguments);
    if !rejects {
        let negated = question.filter(|it| it.is_method("!"));
        question = negated.and_then(Node::receiver).filter(without_arguments);
    }
    let asked = question
        .filter(|it| it.is_method("nil?"))
        .and_then(Node::receiver);
    let Some(asked) = asked.filter(|it| it.kind() == Kind::Lvar) else {
        return Ok(None);
    };
    let parameter = match block.kind() {
        Kind::Numblock => "_1",
        Kind::Itblock => "it",
        _ => match block.last_argument() {
            Some(last) => last.source(),
            None => return Err("a `nil?` of another variable in a block without parameters"),
        },
    };
    Ok((asked.source() == parameter).then_some(block))
}
