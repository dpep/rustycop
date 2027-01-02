//! Adapted from rubocop-performance's `performance/delete_suffix.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::delete_affix::{replaced_by_nothing, report};
use crate::cops::support::regexp_metacharacter::Anchors;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/DeleteSuffix", |config| {
        Ok(DeleteSuffix {
            anchors: Anchors::new(config),
        })
    })
    .min_ruby(2, 5)
}

struct DeleteSuffix {
    anchors: Anchors,
}

impl Cop for DeleteSuffix {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["gsub", "gsub!", "sub", "sub!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(regexp) = replaced_by_nothing(node)
            && let Some(text) = self.anchors.text_at_end(regexp)
        {
            report(node, "delete_suffix", text, cx);
        }
    }
}
