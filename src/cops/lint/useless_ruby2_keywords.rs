//! Adapted from RuboCop's `lint/useless_ruby2_keywords.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::only;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessRuby2Keywords", |_| Ok(UselessRuby2Keywords))
}

struct UselessRuby2Keywords;

impl Cop for UselessRuby2Keywords {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["ruby2_keywords"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(argument) = node.first_argument() else {
            return;
        };
        let (at, definition): (Option<Span>, _) = match argument.kind() {
            Kind::Def => (node.selector(), Some(argument)),
            Kind::Sym => (Some(node.span()), definition(node, argument.name())),
            _ => return,
        };
        let useless = definition.filter(|it| !needs_keywords(*it));
        if let (Some(at), Some(_), Some(name)) = (at, useless, argument.name()) {
            let message = format!("`ruby2_keywords` is unnecessary for method `{name}`.");
            cx.offense(at, message);
        }
    }
}

/// `find_method_definition`: beside the call or what it is in, up to the class
fn definition<'a>(node: Node<'a>, name: Option<&str>) -> Option<Node<'a>> {
    let defines = |it: &Node<'_>| match it.kind() {
        Kind::Def => it.name() == name,
        kind => {
            let call = it.send_node().filter(|_| kind.is_any_block());
            let call = call.filter(|it| it.kind() == Kind::Send && it.is_method("define_method"));
            let method = call.and_then(|it| only(it.arguments()));
            method.is_some_and(|it| it.kind() == Kind::Sym && it.name() == name)
        }
    };
    for around in node.ancestors() {
        if let Some(found) = around.children().find(defines) {
            return Some(found);
        }
        if matches!(around.kind(), Kind::Class | Kind::Module | Kind::Sclass) {
            return None;
        }
    }
    None
}

/// `allowed_arguments?`: a method that takes any arguments, but no keywords
fn needs_keywords(method: Node<'_>) -> bool {
    let has = |kinds: &[Kind]| method.arguments().any(|it| it.is_any(kinds));
    has(&[Kind::Restarg]) && !has(&[Kind::Kwarg, Kind::Kwoptarg, Kind::Kwrestarg])
}
