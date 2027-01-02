//! RuboCop's `GemspecHelp`.

use crate::plugin::{Kind, Node};

/// `gem_specification?`: the block of a `Gem::Specification.new`, with the name of its
/// parameter.
pub fn gem_specification<'a>(node: Node<'a>) -> Option<&'a str> {
    if node.kind() != Kind::Block {
        return None;
    }
    let call = node.send_node()?;
    let class = call.receiver()?;
    let is_new = call.kind() == Kind::Send && call.is_method("new") && !call.has_arguments();
    let is_specification = class.kind() == Kind::Const
        && class.name() == Some("Specification")
        && class.namespace()?.is_global_const("Gem");
    let mut parameters = node.args()?.children();
    let parameter = parameters.next().filter(|it| it.kind() == Kind::Arg)?;
    (is_new && is_specification && parameters.next().is_none())
        .then(|| parameter.name())
        .flatten()
}
