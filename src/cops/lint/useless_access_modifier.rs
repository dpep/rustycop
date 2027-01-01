//! Adapted from RuboCop's `lint/useless_access_modifier.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, NodeId, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessAccessModifier", |config| {
        let active_support = config.all_cops("ActiveSupportExtensionsEnabled");
        Ok(UselessAccessModifier {
            has_included: active_support.is_some_and(Value::is_truthy),
            context_creating: names(config, "ContextCreatingMethods"),
            method_creating: names(config, "MethodCreatingMethods"),
        })
    })
}

fn names(config: &CopConfig, option: &str) -> Vec<String> {
    let names = config.get(option).into_iter().flat_map(Value::strings);
    names
        .filter(|name| *name != "included")
        .map(str::to_owned)
        .collect()
}

struct UselessAccessModifier {
    /// A block of `included` is a scope of its own.
    has_included: bool,
    context_creating: Vec<String>,
    method_creating: Vec<String>,
}

/// The visibility of what comes next, and the modifier that set it if no method has come
/// after it.
#[derive(Clone, Copy)]
struct Visibility<'a> {
    /// RuboCop loses it after a `private_class_method` with arguments.
    name: Option<&'a str>,
    unused: Option<Node<'a>>,
}

/// The bare modifiers of the file, and the calls of `private_class_method`.
#[derive(Default)]
struct Modifiers(Vec<NodeId>);

impl Cop for UselessAccessModifier {
    fn interests(&self) -> Interests {
        Interests::new().sends(&[
            "public",
            "protected",
            "private",
            "module_function",
            "private_class_method",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_bare_access_modifier() || is_private_class_method(node) {
            cx.state::<Modifiers>().0.push(node.id());
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let modifiers = std::mem::take(&mut cx.state::<Modifiers>().0);
        if modifiers.is_empty() {
            return;
        }
        for &modifier in &modifiers {
            let modifier = cx.node(modifier);
            let is_top_level =
                |parent: Node<'_>| parent.kind() == Kind::Begin && parent.parent().is_none();
            if modifier.parent().is_some_and(is_top_level)
                && !(is_private_class_method(modifier) && modifier.has_arguments())
            {
                report(modifier, modifier.method_name(), cx);
            }
        }
        // From the outside in.
        let around = |&modifier: &NodeId| cx.node(modifier).ancestors();
        let mut scopes: Vec<NodeId> = modifiers
            .iter()
            .flat_map(around)
            .filter(|&node| self.is_scope(node) || self.is_included(node))
            .map(Node::id)
            .collect();
        scopes.sort_unstable();
        scopes.dedup();
        for scope in scopes {
            let Some(body) = cx.node(scope).body() else {
                continue;
            };
            if body.kind() == Kind::Begin {
                self.check_scope(body, &modifiers, cx);
            } else if body.is_bare_access_modifier() {
                report(body, body.method_name(), cx);
            }
        }
    }
}

fn report<'a>(modifier: Node<'a>, name: Option<&str>, cx: &mut Cx<'a>) {
    let message = format!("Useless `{}` access modifier.", name.unwrap_or_default());
    cx.offense_with_fix(modifier, message, |fixer, cx| {
        fixer.remove(by_whole_lines_with_newline(cx, modifier));
    });
}

fn is_private_class_method(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.is_method("private_class_method")
}

/// It is one of them, or has one inside.
fn has_modifier(node: Node<'_>, modifiers: &[NodeId]) -> bool {
    let at = modifiers.partition_point(|&modifier| modifier < node.id());
    let next = modifiers.get(at).map(|&modifier| node.other(modifier));
    next.is_some_and(|next| next.is(node) || node.contains(next))
}

impl UselessAccessModifier {
    fn is_scope(&self, node: Node<'_>) -> bool {
        matches!(node.kind(), Kind::Module | Kind::Class | Kind::Sclass) || self.is_eval(node)
    }

    fn check_scope<'a>(&self, scope: Node<'a>, modifiers: &[NodeId], cx: &mut Cx<'a>) {
        let public = Visibility {
            name: Some("public"),
            unused: None,
        };
        let last = self.check_children(scope, public, modifiers, cx);
        if let Some(unused) = last.unused {
            report(unused, last.name, cx);
        }
    }

    fn check_children<'a>(
        &self,
        node: Node<'a>,
        mut now: Visibility<'a>,
        modifiers: &[NodeId],
        cx: &mut Cx<'a>,
    ) -> Visibility<'a> {
        for child in node.children() {
            // A method in there would not change anything.
            if now.unused.is_none() && !has_modifier(child, modifiers) {
                continue;
            }
            if child.is_bare_access_modifier() {
                now = change(now, child, cx);
            } else if is_private_class_method(child) {
                if child.has_arguments() {
                    now = Visibility {
                        name: None,
                        unused: None,
                    };
                } else {
                    report(child, child.method_name(), cx);
                }
            } else if child.kind() == Kind::Block && self.is_included(child) {
                continue;
            } else if self.defines_method(child) {
                now.unused = None;
            } else if self.is_scope(child) {
                self.check_scope(child, modifiers, cx);
            } else if child.kind() != Kind::Defs {
                now = self.check_children(child, now, modifiers, cx);
            }
        }
        now
    }

    fn defines_method(&self, node: Node<'_>) -> bool {
        let call = match node.kind() {
            Kind::Def => return true,
            Kind::Send => node,
            kind if kind.is_any_block() => {
                let call = node.send_node();
                return call.is_some_and(|call| {
                    call.kind() == Kind::Send && call.is_command("define_method")
                });
            }
            _ => return false,
        };
        call.receiver().is_none()
            && call.method_name().is_some_and(|name| {
                matches!(
                    name,
                    "attr" | "attr_reader" | "attr_writer" | "attr_accessor" | "define_method"
                ) || self.method_creating.iter().any(|method| method == name)
            })
    }

    fn is_included(&self, block: Node<'_>) -> bool {
        self.has_included && block.kind().is_any_block() && block.is_method("included")
    }

    /// `self` is another class inside.
    fn is_eval(&self, node: Node<'_>) -> bool {
        if node.is_class_constructor() {
            return true;
        }
        let Some(call) = node.send_node().filter(|call| call.kind() == Kind::Send) else {
            return false;
        };
        let is_plain_receiver = || call.receiver().is_none_or(|on| on.kind() == Kind::Const);
        match call.method_name() {
            Some("class_eval" | "instance_eval") if !call.has_arguments() => true,
            Some(name) => {
                self.context_creating.iter().any(|method| method == name) && is_plain_receiver()
            }
            None => false,
        }
    }
}

fn change<'a>(now: Visibility<'a>, modifier: Node<'a>, cx: &mut Cx<'a>) -> Visibility<'a> {
    let name = modifier.method_name();
    if name == now.name {
        report(modifier, name, cx);
        return now;
    }
    if let Some(unused) = now.unused {
        report(unused, now.name, cx);
    }
    Visibility {
        name,
        unused: Some(modifier),
    }
}
