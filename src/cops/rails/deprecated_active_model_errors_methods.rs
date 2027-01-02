//! Adapted from rubocop-rails' `rails/deprecated_active_model_errors_methods.rb` (MIT, Copyright (c)
//! 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

const MESSAGE: &str = "Avoid manipulating ActiveModel errors as hash directly.";

/// What changes the array of a key's errors.
#[rustfmt::skip]
const MANIPULATIVE: [&str; 32] = [
    "<<", "append", "clear", "collect!", "compact!", "concat", "delete", "delete_at", "delete_if", "drop",
    "drop_while", "fill", "filter!", "keep_if", "flatten!", "insert", "map!", "pop", "prepend", "push", "reject!",
    "replace", "reverse!", "rotate!", "select!", "shift", "shuffle!", "slice!", "sort!", "sort_by!", "uniq!",
    "unshift",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Rails/DeprecatedActiveModelErrorsMethods", |config| {
        Ok(DeprecatedErrors {
            has_old_methods: config.target_rails() <= 6.0,
        })
    })
}

struct DeprecatedErrors {
    /// `keys` and the like are the only way.
    has_old_methods: bool,
}

impl Cop for DeprecatedErrors {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["errors"])
    }

    fn on_node<'a>(&self, errors: Node<'a>, cx: &mut Cx<'a>) {
        let is_of_record = match errors.receiver() {
            Some(on) => on.is_any(&[Kind::Send, Kind::Ivar, Kind::Lvar]),
            None => cx.path().contains("/models/"),
        };
        if errors.has_arguments() || !is_of_record {
            return;
        }
        let Some(node) = self.deprecated(errors) else {
            return;
        };
        cx.offense_with_fix(node, MESSAGE, |fixer, cx| {
            let Some(at) = node.receiver() else {
                return;
            };
            let of_details = || at.receiver().is_some_and(|on| on.is_method("details"));
            let replacement = match node.method_name() {
                Some("keys") => ".attribute_names".to_owned(),
                Some("clear") => match at.first_argument() {
                    Some(key) => format!(".delete({})", key.source()),
                    None => return cx.hand_over("RuboCop fails on `errors[]`"),
                },
                Some("<<") if !of_details() => match at.first_argument().zip(node.first_argument())
                {
                    Some((key, value)) => format!(".add({}, {})", key.source(), value.source()),
                    None => return cx.hand_over("RuboCop fails on `errors[]`"),
                },
                _ => return,
            };
            fixer.replace(Span::new(errors.span().end, node.span().end), replacement);
        });
    }
}

impl DeprecatedErrors {
    /// The call that uses `errors` as the hash that it was before Rails 6.1.
    fn deprecated<'a>(&self, errors: Node<'a>) -> Option<Node<'a>> {
        let call = call_on(errors)?;
        if matches!(call.method_name()?, "keys" | "values" | "to_h" | "to_xml") {
            return (!self.has_old_methods && !call.has_arguments()).then_some(call);
        }
        let of_key = match call.method_name()? {
            "messages" | "details" if !call.has_arguments() => call_on(call)?,
            _ => call,
        };
        match of_key.method_name()? {
            "[]=" => Some(of_key),
            "[]" => call_on(of_key).filter(|it| {
                let method = it.method_name();
                method.is_some_and(|name| MANIPULATIVE.contains(&name))
            }),
            _ => None,
        }
    }
}

/// `a.b` around `a`
fn call_on(node: Node<'_>) -> Option<Node<'_>> {
    let call = node.parent().filter(|it| it.kind() == Kind::Send)?;
    call.receiver()?.is(node).then_some(call)
}
