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

/// What RuboCop takes for the specification, given the parameter of the file's first
/// `gem_specification?`
fn is_specification(node: Node<'_>, parameter: Option<&str>) -> bool {
    node.kind() == Kind::Lvar
        && (node.name() == parameter || matches!(node.name(), Some("_1" | "it")))
}

/// The name in `spec.name = value`, with its `=`
pub fn assigned_attribute<'a>(node: Node<'a>, parameter: Option<&str>) -> Option<&'a str> {
    let is_assignment = node.kind() == Kind::Send
        && node.is_assignment_method()
        && is_specification(node.receiver()?, parameter);
    is_assignment.then(|| node.method_name()).flatten()
}

/// The name and the key in `spec.name[key] = value`, if the key is a literal
pub fn assigned_key<'a>(node: Node<'a>, parameter: Option<&str>) -> Option<(&'a str, Node<'a>)> {
    let attribute = node.receiver()?;
    let is_attribute = attribute.kind() == Kind::Send
        && !attribute.has_arguments()
        && is_specification(attribute.receiver()?, parameter);
    let is_assignment =
        node.kind() == Kind::Send && node.is_method("[]=") && node.arguments().count() == 2;
    let key = node.first_argument().filter(|it| it.is_literal())?;
    (is_attribute && is_assignment).then_some((attribute.method_name()?, key))
}
