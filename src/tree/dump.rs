//! The tree as text, in the format of `script/tree/dump.rb`.

use super::{Ast, Literal, Node, Slot};
use crate::source::{Source, Span};
use std::fmt::Write;

/// One line per node, in preorder: `type begin end name:begin-end ... | children`.
/// Offsets count characters.
pub fn dump(ast: &Ast) -> String {
    let mut out = String::new();
    for node in ast.root().into_iter().flat_map(Node::each_node) {
        // Writing to a `String` can't fail.
        let _ = write_node(node, ast.source(), &mut out);
    }
    out
}

fn write_node(node: Node<'_>, source: &Source, out: &mut String) -> std::fmt::Result {
    let place = |span: Span| (source.char_offset(span.start), source.char_offset(span.end));
    out.push_str(node.kind().name());
    if node.has_span() {
        let (start, end) = place(node.span());
        write!(out, " {start} {end}")?;
    } else {
        out.push_str(" - -");
    }
    let mut locs: Vec<String> = node
        .locs()
        .map(|(part, span)| {
            let (start, end) = place(span);
            format!("{}:{start}-{end}", snake_case(&format!("{part:?}")))
        })
        .collect();
    locs.sort();
    for loc in locs {
        write!(out, " {loc}")?;
    }
    out.push_str(" |");
    for slot in node.slots() {
        out.push(' ');
        match slot {
            Slot::Node(_) => out.push('N'),
            Slot::Nil => out.push_str("nil"),
            Slot::Name(name) => write!(out, ":{}", escape(name.as_bytes()))?,
            Slot::Value(value) => match value {
                Literal::Str(text) => write!(out, "\"{}\"", escape(text.as_bytes())),
                Literal::Bytes(bytes) => write!(out, "\"{}\"", escape(bytes)),
                Literal::Int(number) => write!(out, "{number}"),
                Literal::BigInt(text) => write!(out, "{}", text.replace('_', "")),
                Literal::Float(number) => write!(out, "f{:016x}", number.to_bits()),
                Literal::Rational(_) => write!(out, "R"),
                Literal::Complex(_) => write!(out, "C"),
            }?,
        }
    }
    out.push('\n');
    Ok(())
}

fn snake_case(name: &str) -> String {
    let mut snake = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !snake.is_empty() {
            snake.push('_');
        }
        snake.push(letter.to_ascii_lowercase());
    }
    snake
}

fn escape(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &byte in bytes {
        if byte.is_ascii_graphic() && byte != b'\\' {
            out.push(byte as char);
        } else {
            let _ = write!(out, "\\x{byte:02x}");
        }
    }
    out
}
