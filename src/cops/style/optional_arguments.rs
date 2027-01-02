//! Adapted from RuboCop's `style/optional_arguments.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/OptionalArguments", |_config| Ok(OptionalArguments))
}

struct OptionalArguments;

impl Cop for OptionalArguments {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Optarg])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let of = node.parent().and_then(Node::parent);
        if of.is_some_and(|it| it.kind().is_any_def())
            && node.right_siblings().any(|it| it.kind() == Kind::Arg)
        {
            let message = "Optional arguments should appear at the end of the argument list.";
            cx.offense(node, message);
        }
    }
}
