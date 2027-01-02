//! Adapted from rubocop-performance's `performance/string_identifier_argument.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::util::inspect_symbol;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

/// Without a receiver only, where every argument is a name.
const COMMANDS: [&str; 9] = [
    "attr_accessor",
    "attr_reader",
    "attr_writer",
    "private",
    "private_constant",
    "protected",
    "public",
    "public_constant",
    "module_function",
];

const METHODS: [&str; 34] = [
    "class_variable_defined?",
    "const_set",
    "define_method",
    "instance_method",
    "method_defined?",
    "private_class_method?",
    "private_method_defined?",
    "protected_method_defined?",
    "public_class_method",
    "public_instance_method",
    "public_method_defined?",
    "remove_class_variable",
    "remove_method",
    "undef_method",
    "class_variable_get",
    "class_variable_set",
    "deprecate_constant",
    "remove_const",
    "ruby2_keywords",
    "define_singleton_method",
    "instance_variable_defined?",
    "instance_variable_get",
    "instance_variable_set",
    "method",
    "public_method",
    "public_send",
    "remove_instance_variable",
    "respond_to?",
    "send",
    "singleton_method",
    "__send__",
    // Without a receiver too
    "alias_method",
    "autoload",
    "autoload?",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/StringIdentifierArgument", |_| {
        Ok(StringIdentifierArgument)
    })
}

struct StringIdentifierArgument;

impl Cop for StringIdentifierArgument {
    fn interests(&self) -> Interests {
        Interests::new().sends(&COMMANDS).sends(&METHODS)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let name = node.method_name().unwrap_or_default();
        let (count, is_command) = match name {
            "alias_method" => (2, true),
            "autoload" | "autoload?" => (1, true),
            _ if COMMANDS.contains(&name) => (usize::MAX, true),
            _ => (1, false),
        };
        if is_command && node.receiver().is_some() {
            return;
        }
        let strings = node.arguments().take(count);
        for string in strings.filter(|it| it.kind() == Kind::Str) {
            let Some(value) = string.str_value() else {
                return cx.hand_over("a name isn't UTF-8");
            };
            if value.contains(' ') || value.contains("::") {
                continue;
            }
            let symbol = inspect_symbol(value);
            let message = format!("Use `{symbol}` instead of `{}`.", string.source());
            cx.offense_with_fix(string, message, |fixer, _| fixer.replace(string, symbol));
        }
    }
}
