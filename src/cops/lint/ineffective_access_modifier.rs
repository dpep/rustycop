//! Adapted from RuboCop's `lint/ineffective_access_modifier.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/IneffectiveAccessModifier", |_config| {
        Ok(IneffectiveAccessModifier)
    })
}

struct IneffectiveAccessModifier;

impl Cop for IneffectiveAccessModifier {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(body) = node.body().filter(|body| body.kind() == Kind::Begin) {
            check(body, body, None, cx);
        }
    }
}

fn check<'a>(body: Node<'a>, node: Node<'a>, mut modifier: Option<Node<'a>>, cx: &mut Cx<'a>) {
    for child in node.children() {
        match child.kind() {
            Kind::Send => {
                if child.is_bare_access_modifier() && !child.is_method("module_function") {
                    modifier = Some(child);
                }
            }
            Kind::Defs => {
                let modifier = modifier.filter(|it| !it.is_method("public"));
                if let Some(modifier) = modifier.filter(|_| !is_made_private(body, child)) {
                    report(child, modifier, cx);
                }
            }
            Kind::Kwbegin => check(body, child, modifier, cx),
            _ => {}
        }
    }
}

/// `private_class_method` has its name.
fn is_made_private(body: Node<'_>, method: Node<'_>) -> bool {
    let mut calls = body.each_node().filter(|it| {
        it.kind() == Kind::Send && it.receiver().is_none() && it.is_method("private_class_method")
    });
    calls.any(|call| {
        let mut names = call.arguments().filter(|it| it.kind() == Kind::Sym);
        names.any(|name| name.name() == method.method_name())
    })
}

fn report<'a>(method: Node<'a>, modifier: Node<'a>, cx: &mut Cx<'a>) {
    let (Some(keyword), Some(name)) = (method.loc(Part::Keyword), modifier.method_name()) else {
        return;
    };
    let alternative = match name {
        "private" => "`private_class_method` or `private` inside a `class << self` block",
        _ => "`protected` inside a `class << self` block",
    };
    let line = modifier.first_line();
    let message = format!(
        "`{name}` (on line {line}) does not make singleton methods {name}. Use {alternative} instead."
    );
    cx.offense(keyword, message);
}
