//! `a.reject { |k, v| k == :b }` and the like, which `except` or `slice` say: RuboCop's `HashSubset`.

use super::util::only;
use crate::plugin::{Cop, Cx, Interests, Kind, Node, Part, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// `except`
    Others,
    /// `slice`
    Named,
}

pub struct HashSubset {
    pub keeps: Keeps,
    pub has_active_support: bool,
}

impl Cop for HashSubset {
    fn interests(&self) -> Interests {
        Interests::new().plain_blocks_of(&["reject", "select", "filter"])
    }

    fn on_node<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some(check) = Check::of(block).filter(|it| self.supports(it.method)) else {
            return;
        };
        let keys = match check.keys() {
            Ok(Some(keys)) => keys,
            Ok(None) => return,
            Err(Raises) => {
                cx.hand_over("a check of the key without a receiver");
                return;
            }
        };
        let is_safe = match check.is_negated {
            true => true,
            false => !matches!(check.method, "==" | "!=") || keys.is_any(&[Kind::Sym, Kind::Str]),
        };
        if !is_safe || check.keeps(block) != self.keeps {
            return;
        }
        let Some(list) = list_of(keys) else {
            cx.hand_over("a key that isn't valid text");
            return;
        };
        let name = match self.keeps {
            Keeps::Others => "except",
            Keeps::Named => "slice",
        };
        let (Some(selector), Some(end)) = (
            block.send_node().and_then(Node::selector),
            block.loc(Part::End),
        ) else {
            return;
        };
        let prefer = format!("{name}({list})");
        let at = Span::new(selector.start, end.end);
        cx.offense_with_fix(at, format!("Use `{prefer}` instead."), |fixer, _| {
            fixer.replace(at, prefer);
        });
    }
}

impl HashSubset {
    /// `supported_subset_method?`
    fn supports(&self, method: &str) -> bool {
        matches!(method, "==" | "!=" | "eql?" | "include?")
            || self.has_active_support && matches!(method, "in?" | "exclude?")
    }
}

/// RuboCop's cop asks something of a node that isn't there.
struct Raises;

/// What the block asks about the key: `k == :a`, or `!a.include?(k)`.
struct Check<'a> {
    key: Node<'a>,
    value: Node<'a>,
    receiver: Option<Node<'a>>,
    method: &'a str,
    argument: Node<'a>,
    is_negated: bool,
}

impl<'a> Check<'a> {
    /// `block_with_first_arg_check?`
    fn of(block: Node<'a>) -> Option<Self> {
        let mut parameters = block.arguments();
        let (key, value) = (parameters.next()?, parameters.next()?);
        let is_arg = |it: Node<'_>| it.kind() == Kind::Arg;
        if !parameters.is_empty()
            || !is_arg(key)
            || !is_arg(value)
            || block.send_node()?.has_arguments()
        {
            return None;
        }
        let is_key = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == key.name();
        let asks = |call: Node<'a>| {
            let argument = only(call.arguments()).filter(|_| call.kind() == Kind::Send)?;
            (call.receiver().is_some_and(is_key) || is_key(argument)).then_some((call, argument))
        };
        let body = block.body()?;
        let ((call, argument), is_negated) = match asks(body) {
            Some(found) => (found, false),
            None if body.kind() == Kind::Send && body.is_method("!") && !body.has_arguments() => {
                (asks(body.receiver()?)?, true)
            }
            None => return None,
        };
        Some(Self {
            key,
            value,
            receiver: call.receiver(),
            method: call.method_name()?,
            argument,
            is_negated,
        })
    }

    /// `except_key`, if it is one
    fn keys(&self) -> Result<Option<Node<'a>>, Raises> {
        if self.argument.is_any(Kind::RANGE) {
            return Ok(None);
        }
        let receiver = self.receiver.ok_or(Raises)?;
        let mut inside = receiver;
        while inside.kind() == Kind::Begin {
            inside = inside.first_child().ok_or(Raises)?;
        }
        if inside.is_any(Kind::RANGE) {
            return Ok(None);
        }
        let key = self.key.source();
        let compared = match self.method {
            "include?" | "exclude?" => Some(self.argument),
            "in?" => Some(receiver),
            _ => None,
        };
        let is_value = |it: Node<'_>| it.kind() == Kind::Lvar && it.name() == self.value.name();
        if let Some(compared) = compared
            && (is_value(receiver) || is_value(self.argument) || compared.source() != key)
        {
            return Ok(None);
        }
        Ok(Some(match receiver.source() == key {
            true => self.argument,
            false => receiver,
        }))
    }

    /// `semantically_except_method?`, where a `!` before `==` counts for nothing
    fn keeps(&self, block: Node<'_>) -> Keeps {
        let includes = match self.method {
            "include?" | "in?" => Some(!self.is_negated),
            "exclude?" => Some(self.is_negated),
            _ => None,
        };
        let drops = match block.is_method("reject") {
            true => matches!(self.method, "==" | "eql?") || includes == Some(true),
            false => self.method == "!=" || includes == Some(false),
        };
        if drops { Keeps::Others } else { Keeps::Named }
    }
}

/// `except_key_source`. `None` for what isn't valid text.
fn list_of(keys: Node<'_>) -> Option<String> {
    let source = keys.source();
    if keys.kind() != Kind::Array {
        return Some(match keys.is_literal() {
            true => source.to_owned(),
            false => format!("*{source}"),
        });
    }
    let as_element = |it: Node<'_>| {
        let source = it.source();
        Some(match it.kind() {
            _ if !keys.is_percent_literal() => source.to_owned(),
            Kind::Dsym => format!(":\"{source}\""),
            Kind::Dstr => format!("\"{source}\""),
            Kind::Sym => format!(":{source}"),
            Kind::Str => {
                let value = it.str_value()?.replace('\\', r"\\").replace('\'', r"\'");
                format!("'{value}'")
            }
            _ => format!("'{source}'"),
        })
    };
    let elements: Vec<String> = keys.children().map(as_element).collect::<Option<_>>()?;
    Some(elements.join(", "))
}
