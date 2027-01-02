//! Adapted from RuboCop's `lint/deprecated_class_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DeprecatedClassMethods", |_config| {
        Ok(DeprecatedClassMethods)
    })
}

struct DeprecatedClassMethods;

impl Cop for DeprecatedClassMethods {
    fn interests(&self) -> Interests {
        Interests::new().sends(&[
            "attr",
            "clone",
            "dup",
            "exists?",
            "freeze",
            "gethostbyaddr",
            "gethostbyname",
            "iterator?",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(method), Some(selector)) = (node.method_name(), node.selector()) else {
            return;
        };
        let count = node.arguments().count();
        let from_receiver = Span::new(node.span().start, selector.end);
        let Some(receiver) = node.receiver() else {
            if method == "iterator?" && count == 0 {
                let message = "`iterator?` is deprecated in favor of `block_given?`.";
                cx.offense_with_fix(selector, message, |fixer, _| {
                    fixer.replace(selector, "block_given?");
                });
            } else if method == "attr" && count == 2 {
                check_attr(node, selector, cx);
            }
            return;
        };
        let is = |name| receiver.is_global_const(name);
        let source = receiver.source();
        let better = match method {
            "clone" | "dup" if count == 0 && is("ENV") => format!("{source}.to_h"),
            "freeze" if count == 0 && is("ENV") => "ENV".to_owned(),
            "exists?" if count == 1 && (is("File") || is("Dir")) => format!("{source}.exist?"),
            "gethostbyaddr" if is("Socket") => "Addrinfo#getnameinfo".to_owned(),
            "gethostbyname" if is("Socket") => "Addrinfo.getaddrinfo".to_owned(),
            _ => return,
        };
        let message = format!(
            "`{}` is deprecated in favor of `{better}`.",
            cx.text(from_receiver)
        );
        cx.offense_with_fix(from_receiver, message, |fixer, _| match method {
            "gethostbyaddr" | "gethostbyname" => {}
            "freeze" => fixer.replace(node, "ENV"),
            _ => fixer.replace(from_receiver, better),
        });
    }
}

/// `attr :a, true`
fn check_attr<'a>(node: Node<'a>, selector: Span, cx: &mut Cx<'a>) {
    let (Some(name), Some(setter)) = (node.first_argument(), node.last_argument()) else {
        return;
    };
    let better = match setter.kind() {
        Kind::True => "attr_accessor",
        Kind::False => "attr_reader",
        _ => return,
    };
    let (source, name_source) = (node.source(), name.source());
    let message = format!("`{source}` is deprecated in favor of `{better} {name_source}`.");
    cx.offense_with_fix(node, message, |fixer, _| {
        fixer.replace(selector, better);
        fixer.remove(Span::new(name.span().end, setter.span().end));
    });
}
