//! Names of the modules that code defines and is in, as rubocop-ast has them.

use crate::plugin::{Kind, Node};

/// The namespace and the name of `class A::B`, `module A::B` or `A::B = Class.new`.
/// In Ruby `defined_module`.
pub fn defined_module(node: Node<'_>) -> Option<(Option<Node<'_>>, &str)> {
    let named = match node.kind() {
        Kind::Class | Kind::Module => node.identifier().filter(|id| id.kind() == Kind::Const)?,
        Kind::Casgn => {
            let value = node.rhs()?;
            let call = match value.kind() {
                Kind::Block => value.send_node()?,
                _ => value,
            };
            let on = call.receiver().filter(|_| call.kind() == Kind::Send)?;
            let makes_one = on.is_global_const("Class") || on.is_global_const("Module");
            (makes_one && call.is_method("new")).then_some(node)?
        }
        _ => return None,
    };
    Some((named.namespace(), named.name()?))
}

/// The module that code is in, such as `A::B` or `#<Class:A>`, and `Object` outside of
/// any. `None` if a block may have changed it.
pub fn parent_module_name(node: Node<'_>) -> Option<String> {
    let mut names = Vec::new();
    for around in node.ancestors() {
        match around.kind() {
            Kind::Class | Kind::Module | Kind::Casgn => {
                names.extend(defined_module(around).map(|(namespace, name)| {
                    match namespace.filter(|outer| outer.kind() != Kind::Cbase) {
                        Some(outer) => {
                            format!("{}::{name}", outer.const_name().unwrap_or_default())
                        }
                        None => name.to_owned(),
                    }
                }));
            }
            Kind::Sclass => {
                let subject = around.identifier()?;
                let name = match subject.kind() {
                    Kind::Const => subject.const_name(),
                    Kind::SelfRef => parent_module_name(around),
                    _ => return None,
                };
                names.push(format!("#<Class:{}>", name.unwrap_or_default()));
            }
            Kind::Block if around.is_method("class_eval") => match around.receiver() {
                Some(receiver) if receiver.kind() == Kind::Const => {
                    names.extend(receiver.const_name());
                }
                Some(_) => return None,
                None => {}
            },
            Kind::Block => {
                let is_value = around.parent().is_some_and(|p| p.kind() == Kind::Casgn);
                let has_arguments = || around.send_node().is_some_and(Node::has_arguments);
                if !is_value || !is_new_module(around) || has_arguments() {
                    return None;
                }
            }
            _ => {}
        }
    }
    names.reverse();
    Some(if names.is_empty() {
        "Object".to_owned()
    } else {
        names.join("::")
    })
}

/// `Class.new { }` or `Module.new { }`, whatever `Class` is in.
pub fn is_new_module(block: Node<'_>) -> bool {
    is_new(block, &["Class", "Module"])
}

pub fn is_new_class(block: Node<'_>) -> bool {
    is_new(block, &["Class"])
}

fn is_new(block: Node<'_>, names: &[&str]) -> bool {
    let call = block.send_node().filter(|_| block.kind() == Kind::Block);
    let call = call.filter(|call| call.kind() == Kind::Send && call.is_method("new"));
    let on = call.and_then(Node::receiver);
    on.is_some_and(|on| on.kind() == Kind::Const && on.name().is_some_and(|n| names.contains(&n)))
}
