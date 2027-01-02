//! Adapted from RuboCop's `style/class_vars.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ClassVars", |_config| Ok(ClassVars))
}

struct ClassVars;

impl Cop for ClassVars {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Cvasgn])
            .sends(&["class_variable_set"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (at, name) = match node.kind() {
            Kind::Cvasgn => (node.loc(Part::Name), node.name()),
            _ => {
                let name = node.first_argument();
                (name.map(Node::span), name.map(Node::source))
            }
        };
        if let (Some(at), Some(name)) = (at, name) {
            let message = format!("Replace class var {name} with a class instance var.");
            cx.offense(at, message);
        }
    }
}
