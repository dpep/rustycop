//! Adapted from RuboCop's `style/redundant_fetch_block.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::frozen_string_literal::FrozenStringLiteral;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantFetchBlock", |config| {
        Ok(RedundantFetchBlock {
            checks_constants: config.is_on("SafeForConstants"),
            frozen: FrozenStringLiteral::new(config),
        })
    })
}

struct RedundantFetchBlock {
    checks_constants: bool,
    frozen: FrozenStringLiteral,
}

impl Cop for RedundantFetchBlock {
    fn interests(&self) -> Interests {
        Interests::new().blocks_of(&["fetch"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() != Kind::Block || node.has_arguments() {
            return;
        }
        let body = node.body();
        let is_allowed = match body.map(Node::kind) {
            None => true,
            Some(Kind::Const) => self.checks_constants,
            Some(Kind::Str) => self.frozen.is_enabled(cx),
            Some(kind) => kind.is_basic_literal(),
        };
        if !is_allowed {
            return;
        }
        let Some(call) = node.send_node() else {
            return;
        };
        let mut arguments = call.arguments();
        let (Some(key), None) = (arguments.next(), arguments.next()) else {
            return;
        };
        if takes_no_default(key) || call.receiver().is_some_and(is_rails_cache) {
            return;
        }
        let (Some(selector), Some(end)) = (call.selector(), node.loc(Part::End)) else {
            return;
        };
        let default = body.map_or("nil", Node::source);
        let block = body.map_or("{}".to_owned(), |body| format!("{{ {} }}", body.source()));
        let key = key.source();
        let good = format!("fetch({key}, {default})");
        let message = format!("Use `{good}` instead of `fetch({key}) {block}`.");
        let at = Span::new(selector.start, end.end);
        cx.offense_with_fix(at, message, |fixer, _| fixer.replace(at, good));
    }
}

/// `unappendable_argument?`
fn takes_no_default(key: Node<'_>) -> bool {
    key.is_any(&[Kind::Splat, Kind::ForwardedRestarg])
        || key.kind() == Kind::Hash && key.loc(Part::Begin).is_none()
}

fn is_rails_cache(receiver: Node<'_>) -> bool {
    receiver.kind() == Kind::Send
        && receiver.is_method("cache")
        && !receiver.has_arguments()
        && receiver
            .receiver()
            .is_some_and(|it| it.kind() == Kind::Const && it.name() == Some("Rails"))
}
