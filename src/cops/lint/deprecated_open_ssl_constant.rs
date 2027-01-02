//! Adapted from RuboCop's `lint/deprecated_open_ssl_constant.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DeprecatedOpenSSLConstant", |_config| {
        Ok(DeprecatedOpenSslConstant)
    })
}

struct DeprecatedOpenSslConstant;

impl Cop for DeprecatedOpenSslConstant {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["new", "digest"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(algorithm) = node.receiver().filter(|it| it.kind() == Kind::Const) else {
            return;
        };
        let Some(class) = algorithm.namespace().filter(|it| is_openssl_class(*it)) else {
            return;
        };
        if algorithm.name() == Some("Digest") || node.arguments().any(is_unknown) {
            return;
        }
        let Some(arguments) = arguments(node, algorithm, class) else {
            cx.hand_over("RuboCop fails on a cipher without a name");
            return;
        };
        let (Some(selector), Some(dot), Some(colons)) = (
            node.selector(),
            node.loc(Part::Dot),
            algorithm.loc(Part::DoubleColon),
        ) else {
            return;
        };
        let better = format!("{}({arguments})", cx.text(selector));
        let message = format!(
            "Use `{}.{better}` instead of `{}`.",
            class.source(),
            node.source()
        );
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.remove(colons);
            if let Some(name) = algorithm.loc(Part::Name) {
                fixer.remove(name);
            }
            fixer.replace(Span::new(dot.end, node.span().end), better);
        });
    }
}

/// `OpenSSL::Cipher` or `OpenSSL::Digest`
fn is_openssl_class(class: Node<'_>) -> bool {
    class.kind() == Kind::Const
        && matches!(class.name(), Some("Cipher" | "Digest"))
        && class
            .namespace()
            .is_some_and(|it| it.is_global_const("OpenSSL"))
}

fn is_unknown(argument: Node<'_>) -> bool {
    use Kind::*;
    argument.is_any(&[Lvar, Ivar, Gvar, Cvar, Send, Csend, Const])
}

fn takes_no_mode(algorithm: &str) -> bool {
    matches!(algorithm, "BF" | "DES" | "IDEA" | "RC4")
}

/// `replacement_args`
fn arguments(node: Node<'_>, algorithm: Node<'_>, class: Node<'_>) -> Option<String> {
    if algorithm.source() == "OpenSSL::Cipher::Cipher" {
        return Some(node.first_argument()?.source().to_owned());
    }
    let name = algorithm.name()?;
    if class.source() != "OpenSSL::Cipher" {
        let others = node.arguments().map(Node::source);
        let all = std::iter::once(format!("'{name}'")).chain(others.map(str::to_owned));
        return Some(all.collect::<Vec<_>>().join(", "));
    }
    let name = match takes_no_mode(name) {
        true => name.to_owned(),
        false => {
            let letters: Vec<char> = name.chars().collect();
            let parts = letters.as_chunks::<3>().0.iter().map(String::from_iter);
            parts.collect::<Vec<_>>().join("-")
        }
    };
    let mut parts: Vec<String> = split(&name.to_lowercase());
    if takes_no_mode(&parts.first()?.to_uppercase()) && !node.has_arguments() {
        return Some(format!("'{}'", parts[0]));
    }
    let size_and_mode: Vec<String> = node
        .arguments()
        .flat_map(|argument| {
            let text = argument.str_value().unwrap_or(argument.source());
            split(&text.replace([':', '\''], "").to_lowercase())
        })
        .collect();
    match size_and_mode.is_empty() {
        true => parts.push("cbc".to_owned()),
        false => parts.extend(size_and_mode),
    }
    parts.truncate(3);
    Some(format!("'{}'", parts.join("-")))
}

/// Ruby's `split('-')`, which leaves out empty parts at the end.
fn split(text: &str) -> Vec<String> {
    let text = text.trim_end_matches('-');
    if text.is_empty() {
        return Vec::new();
    }
    text.split('-').map(str::to_owned).collect()
}
