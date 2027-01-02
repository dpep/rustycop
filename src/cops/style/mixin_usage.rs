//! Adapted from RuboCop's `style/mixin_usage.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MixinUsage", |_config| Ok(MixinUsage))
}

struct MixinUsage;

impl Cop for MixinUsage {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["include", "extend", "prepend"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_statement = node.receiver().is_none()
            && node.has_arguments()
            && node.arguments().all(|it| it.kind() == Kind::Const);
        let wraps = [Kind::Kwbegin, Kind::Begin, Kind::If, Kind::Def];
        if let Some(method) = node.method_name().filter(|_| is_statement)
            && node.ancestors().all(|it| it.is_any(&wraps))
        {
            let message =
                format!("`{method}` is used at the top level. Use inside `class` or `module`.");
            cx.offense(node, message);
        }
    }
}
