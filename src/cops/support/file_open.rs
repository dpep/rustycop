//! What RuboCop's cops for `File.open` have in common: `FileRead`, `FileWrite` and others.

use super::util::{only_parameter, sent_to};
use crate::plugin::{Kind, Node};

/// The `File.open(..)` of a `File`
pub fn file_open(file: Node<'_>) -> Option<Node<'_>> {
    let call = sent_to(file).filter(|_| file.is_global_const("File"))?;
    call.is_method("open").then_some(call)
}

/// `open(..).name(..)` or `open(..) { |file| file.name(..) }`: all of it, and the call of `name`
pub fn called_on_opened<'a>(open: Node<'a>, name: &str) -> Option<(Node<'a>, Node<'a>)> {
    let whole = open.parent()?;
    let call = match whole.kind().is_any_block() {
        true => whole.body().filter(|body| {
            let file = body.receiver().filter(|it| it.kind() == Kind::Lvar);
            file.is_some_and(|it| it.name() == only_parameter(whole))
        })?,
        false => whole,
    };
    (call.kind() == Kind::Send && call.is_method(name)).then_some((whole, call))
}

/// `&:name`
pub fn passes_method(argument: Node<'_>, name: &str) -> bool {
    let method = argument
        .first_child()
        .filter(|_| argument.kind() == Kind::BlockPass);
    method.is_some_and(|it| it.kind() == Kind::Sym && it.name() == Some(name))
}
