//! Adapted from RuboCop's `style/class_equality_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ClassEqualityComparison", |config| {
        Ok(ClassEqualityComparison {
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

struct ClassEqualityComparison {
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for ClassEqualityComparison {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==", "equal?", "eql?"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((class_call, by_name)) = node.receiver().and_then(class_call) else {
            return;
        };
        let Some(class) = node
            .first_argument()
            .filter(|it| it.right_sibling().is_none() && it.kind() != Kind::Dstr)
        else {
            return;
        };
        let method = node.ancestors().find(|it| it.kind().is_any_def());
        if let Some(name) = method.and_then(Node::name)
            && (self.methods.allow(name) || self.patterns.allow(name))
        {
            return;
        }
        let Some(selector) = class_call.selector() else {
            return;
        };
        let code = class_code(class, by_name).map(|code| format!("instance_of?({code})"));
        let message = format!(
            "Use `{}` instead of comparing classes.",
            code.as_deref().unwrap_or("instance_of?")
        );
        let at = selector.to(node.span());
        cx.offense_with_fix(at, message, |fixer, _| {
            if let Some(code) = code {
                fixer.replace(at, code);
            }
        });
    }
}

/// `a.class`, and whether this is its name.
fn class_call(node: Node<'_>) -> Option<(Node<'_>, bool)> {
    let by_name = is_name(node);
    let call = if by_name { node.receiver()? } else { node };
    (is_bare_call(call) && call.is_method("class")).then_some((call, by_name))
}

/// `a.b`
fn is_bare_call(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && !node.has_arguments()
}

/// `a.name`
fn is_name(node: Node<'_>) -> bool {
    is_bare_call(node) && has_name_method(node)
}

fn has_name_method(node: Node<'_>) -> bool {
    matches!(node.method_name(), Some("name" | "to_s" | "inspect"))
}

/// `class_name`: the code for the class, if it is known.
fn class_code(class: Node<'_>, by_name: bool) -> Option<String> {
    use Kind::{Csend, Cvar, Gvar, Ivar, Lvar, Send, Str};
    if !by_name {
        return (class.kind() != Str).then(|| class.source().to_owned());
    }
    if let Some(receiver) = class.receiver().filter(|_| has_name_method(class)) {
        return Some(receiver.source().to_owned());
    }
    if class.kind() == Str {
        let name = class.source().replace(['"', '\''], "");
        let is_nested = |it: Node<'_>| it.is_any(&[Kind::Class, Kind::Module]);
        let needs_base = !name.starts_with("::") && class.ancestors().any(is_nested);
        return Some(if needs_base {
            format!("::{name}")
        } else {
            name
        });
    }
    let is_unknown = class.is_any(&[Lvar, Ivar, Cvar, Gvar, Send, Csend]);
    (!is_unknown).then(|| class.source().to_owned())
}
