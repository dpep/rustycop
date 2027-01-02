//! Adapted from RuboCop's `style/safe_navigation_chain_length.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SafeNavigationChainLength", |config| {
        let max = config.limit_or("Max", 2)?;
        Ok(SafeNavigationChainLength { max })
    })
}

struct SafeNavigationChainLength {
    max: i64,
}

impl Cop for SafeNavigationChainLength {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Csend])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let chain = node.ancestors().take_while(|it| it.kind() == Kind::Csend);
        let (length, last) = chain.fold((0, None), |(length, _), it| (length + 1, Some(it)));
        if length < self.max {
            return;
        }
        let Some(last) = last else {
            return cx.hand_over("no chain is allowed");
        };
        let message = format!(
            "Avoid safe navigation chains longer than {} calls.",
            self.max
        );
        cx.offense(last, message);
    }
}
