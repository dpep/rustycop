//! Adapted from RuboCop's `style/send_with_literal_method_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SendWithLiteralMethodName", |config| {
        let allows_send = config.is_on("AllowSend");
        Ok(SendWithLiteralMethodName { allows_send })
    })
}

struct SendWithLiteralMethodName {
    allows_send: bool,
}

impl Cop for SendWithLiteralMethodName {
    fn interests(&self) -> Interests {
        let names = ["public_send", "send", "__send__"];
        Interests::new().calls(&names[..if self.allows_send { 1 } else { 3 }])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let first = arguments.next();
        let name = first.filter(|it| matches!(it.kind(), Kind::Sym | Kind::Str));
        let (Some(name), Some(selector)) = (name, node.selector()) else {
            return;
        };
        let Some(Literal::Str(method)) = name.value() else {
            return;
        };
        // RuboCop compares a string with symbols.
        let is_reserved = name.kind() == Kind::Sym && RESERVED_WORDS.contains(&method);
        if is_reserved || !is_method_name(method) {
            return;
        }
        let at = selector.to(node.span());
        let message = format!("Use `{method}` method call directly instead.");
        cx.offense_with_fix(at, message, |fixer, _| match arguments.next() {
            Some(second) => {
                fixer.replace(selector, method);
                fixer.remove(Span::new(name.span().start, second.span().start));
            }
            None => fixer.replace(at, method),
        });
    }
}

const RESERVED_WORDS: [&str; 38] = [
    "BEGIN", "END", "alias", "and", "begin", "break", "case", "class", "def", "defined?", "do",
    "else", "elsif", "end", "ensure", "false", "for", "if", "in", "module", "next", "nil", "not",
    "or", "redo", "rescue", "retry", "return", "self", "super", "then", "true", "undef", "unless",
    "until", "when", "while", "yield",
];

fn is_method_name(name: &str) -> bool {
    let word = name.strip_suffix(['!', '?']).unwrap_or(name);
    word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
