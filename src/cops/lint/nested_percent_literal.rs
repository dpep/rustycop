//! Adapted from RuboCop's `lint/nested_percent_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::percent_literal::percent_type;
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Literal, Node, RubyRegex};

const MESSAGE: &str = "Within percent literals, nested percent literals do not function and may \
                       be unwanted in the result.";

/// The whole text is one sequence of `format`: `RuboCop::Cop::Utils::FormatString::SEQUENCE`.
const FORMAT_SEQUENCE: &str = r"(?x)\A(?:
    %%
  | %(?:[ \#0+-]|\d+\$)*
    (?:
      (?: N? (?:\.N?)? (?:<\w+>)?
        | N? <\w+> (?:\.N?)?
        | <\w+> (?:[ \#0+-]|\d+\$)* N? (?:\.N?)?
      ) [bBdiouxXeEfgGaAcps]
      | N? (?:\.N?)? (?<!\#)\{\w+\}
    )
)\z";

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/NestedPercentLiteral", |_| {
        let number = r"(?:\d+|\*(?:\d+\$)?|\#\{.*?\})";
        let sequence = FORMAT_SEQUENCE.replace('N', number);
        Ok(NestedPercentLiteral {
            literal: RubyRegex::new(r"\A%[iIqQrswWx]?\W").map_err(ConfigError)?,
            sequence: RubyRegex::new(&sequence).map_err(ConfigError)?,
        })
    })
}

struct NestedPercentLiteral {
    literal: RubyRegex,
    sequence: RubyRegex,
}

impl Cop for NestedPercentLiteral {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if percent_type(cx, node).is_none() {
            return;
        }
        let is_nested = |item: Node<'_>| {
            let text = match item.value() {
                Some(Literal::Str(text)) => text.into(),
                Some(Literal::Bytes(bytes)) => String::from_utf8_lossy(bytes),
                _ => item.name().unwrap_or_default().into(),
            };
            text.starts_with('%') && self.literal.is_match(&text) && !self.sequence.is_match(&text)
        };
        if node.children().any(is_nested) {
            cx.offense(node, MESSAGE);
        }
    }
}
