//! Adapted from RuboCop's `style/bisected_attr_accessor.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/BisectedAttrAccessor", |_| Ok(BisectedAttrAccessor))
}

/// RuboCop corrects the macros once it is done with the class, apart from the offenses,
/// which are therefore not correctable.
struct BisectedAttrAccessor;

/// One argument of an `attr_reader` or `attr_writer`.
struct Attribute<'a> {
    node: Node<'a>,
    is_reader: bool,
    visibility: &'a str,
}

impl Cop for BisectedAttrAccessor {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Sclass, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let body = node.body();
        let Some(body) = body.filter(|body| !body.is_any(&[Kind::Def, Kind::Send])) else {
            return;
        };
        let attributes = attributes(body);
        let all = attributes
            .iter()
            .map(|it| (it.node.source(), it.is_reader, it.visibility));
        let all: HashSet<_> = all.collect();
        for attribute in &attributes {
            let name = attribute.node.source();
            if all.contains(&(name, !attribute.is_reader, attribute.visibility)) {
                let message = format!("Combine both accessors into `attr_accessor {name}`.");
                cx.offense(attribute.node, message);
            }
        }
    }
}

fn attributes(body: Node<'_>) -> Vec<Attribute<'_>> {
    let (mut attributes, mut visibility) = (Vec::<Attribute<'_>>::new(), "public");
    for call in body.children().filter(|child| child.kind() == Kind::Send) {
        match call.method_name() {
            Some(name @ ("attr_reader" | "attr" | "attr_writer")) => {
                let first = attributes.len();
                for node in call.arguments() {
                    // The last of two that are the same counts.
                    let mut others = attributes[first..].iter_mut();
                    match others.find(|other| other.node.source() == node.source()) {
                        Some(same) => same.node = node,
                        None => attributes.push(Attribute {
                            node,
                            is_reader: name != "attr_writer",
                            visibility,
                        }),
                    }
                }
            }
            Some(name @ ("public" | "protected" | "private"))
                if call.receiver().is_none() && !call.has_arguments() =>
            {
                visibility = name;
            }
            _ => {}
        }
    }
    attributes
}
