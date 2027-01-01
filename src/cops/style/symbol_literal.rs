use crate::cops::support::util::byte_at;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SymbolLiteral", |_config| Ok(SymbolLiteral))
}

struct SymbolLiteral;

impl Cop for SymbolLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Sym])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !matches!(byte_at(cx, node.span().start + 1), Some(b'"' | b'\'')) {
            return;
        }
        let quote = ['"', '\''];
        let inside = node.source().strip_prefix(':');
        let inside = inside.and_then(|rest| rest.strip_prefix(quote)?.strip_suffix(quote));
        let Some(name) = inside.filter(|name| is_word(name)) else {
            return;
        };
        let message = "Do not use strings for word-like symbol literals.";
        cx.offense_with_fix(node, message, |fixer, _| {
            fixer.replace(node, format!(":{name}"))
        });
    }
}

fn is_word(name: &str) -> bool {
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    name.bytes().all(is_word) && name.starts_with(|c: char| !c.is_ascii_digit())
}
