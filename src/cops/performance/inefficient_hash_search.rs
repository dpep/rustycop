//! Adapted from rubocop-performance's `performance/inefficient_hash_search.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/InefficientHashSearch", |config| {
        let preferred = "Style/PreferredHashMethods";
        let style = config.for_cop(preferred);
        let style = style.get("EnforcedStyle").and_then(Value::as_str);
        Ok(InefficientHashSearch {
            is_long: config.is_enabled(preferred) && style == Some("long"),
        })
    })
}

struct InefficientHashSearch {
    /// `has_key?` for `key?`
    is_long: bool,
}

impl Cop for InefficientHashSearch {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["include?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(list) = node.receiver().filter(|it| it.kind().is_call()) else {
            return;
        };
        let current = list.method_name().unwrap_or_default();
        let prefer = match (current, self.is_long) {
            ("keys", true) => "has_key?",
            ("keys", false) => "key?",
            ("values", true) => "has_value?",
            ("values", false) => "value?",
            _ => return,
        };
        let (Some(hash), Some(searched)) = (list.receiver(), only(node.arguments())) else {
            return;
        };
        if list.has_arguments() {
            return;
        }
        let message = format!("Use `#{prefer}` instead of `#{current}.include?`.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            let dot = list.loc(Part::Dot).map_or(".", |dot| cx.text(dot));
            let (hash, searched) = (hash.source(), searched.source());
            fixer.replace(node, format!("{hash}{dot}{prefer}({searched})"));
        });
    }
}
