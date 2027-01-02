//! Adapted from RuboCop's `style/empty_literal.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::frozen_string_literal::FrozenStringLiteral;
use crate::cops::support::magic_comment::{MagicComment, leading_comment_lines};
use crate::cops::support::parentheses::has_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyLiteral", |config| {
        const QUOTES: &str = "Style/StringLiterals";
        let quotes = config.for_cop(QUOTES);
        let style = quotes.get("EnforcedStyle").and_then(Value::as_str);
        let has_double = config.is_enabled(QUOTES) && style == Some("double_quotes");
        let by_default = config.all_cops("StringLiteralsFrozenByDefault");
        Ok(EmptyLiteral {
            string: if has_double { "\"\"" } else { "''" },
            frozen: FrozenStringLiteral::new(config),
            will_be_frozen: config.is_enabled("Style/FrozenStringLiteralComment")
                && by_default.is_none_or(|it| *it == Value::Null),
        })
    })
}

struct EmptyLiteral {
    string: &'static str,
    frozen: FrozenStringLiteral,
    /// Another cop adds a comment that freezes them, unless one says otherwise.
    will_be_frozen: bool,
}

#[derive(Clone, Copy)]
enum Empty {
    Array,
    Hash,
    String,
}

impl Cop for EmptyLiteral {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["new", "[]", "Array", "Hash"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let current = node.source();
        match made_by(node) {
            Some(Empty::Array) => {
                let message = format!("Use array literal `[]` instead of `{current}`.");
                cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, "[]"));
            }
            Some(Empty::Hash) => {
                let message = format!("Use hash literal `{{}}` instead of `{current}`.");
                cx.offense_with_fix(node, message, |fixer, _| {
                    let Some(call) = node.parent().filter(|call| is_first_argument(node, *call))
                    else {
                        return fixer.replace(node, "{}");
                    };
                    // `{}` would be a block.
                    let arguments: Vec<Node<'_>> = call.arguments().collect();
                    let rest = arguments[1..].iter().map(|it| it.source());
                    let all: Vec<&str> = std::iter::once("{}").chain(rest).collect();
                    let end = arguments[arguments.len() - 1].span().end;
                    let at = Span::new(node.span().start - 1, end);
                    fixer.replace(at, format!("({})", all.join(", ")));
                });
            }
            Some(Empty::String) if !self.is_frozen(cx) => {
                let literal = self.string;
                let message = format!("Use string literal `{literal}` instead of `String.new`.");
                cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, literal));
            }
            _ => {}
        }
    }
}

impl EmptyLiteral {
    fn is_frozen(&self, cx: &mut Cx<'_>) -> bool {
        let is_thawed = |line| MagicComment::parse(line).frozen_string_literal() == Some(false);
        self.frozen.is_enabled(cx)
            || self.will_be_frozen && !leading_comment_lines(cx).any(is_thawed)
    }
}

fn made_by(node: Node<'_>) -> Option<Empty> {
    let argument = node.first_argument();
    let is_empty_array = |it: Node<'_>| {
        it.kind() == Kind::Array && it.first_child().is_none() && it.right_sibling().is_none()
    };
    let Some(class) = node.receiver() else {
        return match node.method_name()? {
            "Array" if argument.is_some_and(is_empty_array) => Some(Empty::Array),
            "Hash" if argument.is_some_and(is_empty_array) => Some(Empty::Hash),
            _ => None,
        };
    };
    let class_name = class.name().filter(|_| class.kind() == Kind::Const)?;
    let (empty, allows_array) = match class_name {
        "Array" => (Empty::Array, true),
        "Hash" => (Empty::Hash, false),
        "String" => (Empty::String, false),
        _ => return None,
    };
    let is_new = node.is_method("new");
    let is_called_so = match empty {
        Empty::String => is_new,
        _ => is_new && !is_in_new(node, class_name) || node.is_method("[]"),
    };
    let is_empty = argument.is_none_or(|it| is_new && allows_array && is_empty_array(it));
    (is_called_so && is_empty && class.is_global_const(class_name)).then_some(empty)
}

/// Its parent is a block given to the class's `new`, if not by this call.
fn is_in_new(node: Node<'_>, class: &str) -> bool {
    let block = node.parent().filter(|parent| parent.kind().is_any_block());
    block.and_then(Node::send_node).is_some_and(|call| {
        call.kind() == Kind::Send
            && call.is_method("new")
            && !call.has_arguments()
            && call.receiver().is_some_and(|it| it.is_global_const(class))
    })
}

/// `first_argument_unparenthesized?`
fn is_first_argument(node: Node<'_>, call: Node<'_>) -> bool {
    call.is_any(&[Kind::Send, Kind::Super, Kind::Zsuper])
        && (call.loc(Part::Dot).is_some() || !call.is_operator_method())
        && call.first_argument().is_some_and(|it| it.is(node))
        && !has_parentheses(call)
}
