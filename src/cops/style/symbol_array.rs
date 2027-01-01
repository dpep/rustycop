//! Adapted from RuboCop's `style/symbol_array.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_array::PercentArrays;
use crate::cops::support::util::to_string_literal;
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, RubyRegex};

const DELIMITERS: [char; 4] = ['[', ']', '(', ')'];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SymbolArray", |config| {
        let regex = |source| RubyRegex::new(source).map_err(ConfigError);
        Ok(SymbolArray {
            arrays: PercentArrays::new(config, 'i', "symbols")?,
            pairs: regex(r"(\[[^\s\[\]]*\])|(\([^\s()]*\))")?,
            plain: regex(
                r##"(?x)\A(?:[a-zA-Z_]\w*[!?]? | @@?[a-zA-Z_]\w* | \$[1-9]\d* | \$[a-zA-Z_]\w*
                    | \$[!"$&'*+,/;:.<=>?@\\_`~0] | \$-[0FIKWadilpvw]
                    | [|^&><+*/%~`!-] | <=> | ===? | =~ | [><]= | << | >> | \*\* | [+-]@
                    | \[\]=? | !=  | !~)\z"##,
            )?,
        })
    })
    .min_ruby(2, 0)
}

struct SymbolArray {
    arrays: PercentArrays,
    /// A pair of brackets without spaces, which percent syntax can contain.
    pairs: RubyRegex,
    /// `symbol_without_quote?`
    plain: RubyRegex,
}

impl Cop for SymbolArray {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_percent_symbol_array() {
            let literal = |name: &str| match self.plain.is_match(name) {
                true => format!(":{name}"),
                false => format!(":{}", to_string_literal(name)),
            };
            let is_complex = self.is_complex(node);
            self.arrays.check_percent(node, is_complex, literal, cx);
        } else if node.has_square_brackets()
            && node.first_child().is_some()
            && node.children().all(|item| item.kind() == Kind::Sym)
            && !self.is_complex(node)
        {
            self.arrays.check_bracketed(node, cx);
        }
    }
}

impl SymbolArray {
    /// `complex_content?`: percent syntax can't say one of the symbols, or not well.
    fn is_complex(&self, node: Node<'_>) -> bool {
        for item in node.children() {
            // Any delimiter alone settles it.
            if let &[byte] = item.source().as_bytes()
                && DELIMITERS.contains(&char::from(byte))
            {
                return false;
            }
            let text = match item.name() {
                Some(name) => name.to_owned(),
                None => item.children().map(Node::source).collect(),
            };
            if text.contains(' ')
                || text.contains(DELIMITERS) && self.without_pairs(&text).contains(DELIMITERS)
            {
                return true;
            }
        }
        false
    }

    fn without_pairs(&self, text: &str) -> String {
        let (mut rest, mut from) = (String::new(), 0);
        while let Some((start, end)) = self.pairs.find_from(text, from) {
            rest.push_str(&text[from..start]);
            from = end;
        }
        rest + &text[from..]
    }
}
