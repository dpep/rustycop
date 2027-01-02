//! Adapted from RuboCop's `lint/data_define_override.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{inspect, inspect_symbol, sent_to};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DataDefineOverride", |_| Ok(DataDefineOverride))
}

struct DataDefineOverride;

impl Cop for DataDefineOverride {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Data"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = sent_to(node) else {
            return;
        };
        if !node.is_global_const("Data") || !call.is_method("define") {
            return;
        }
        for member in call.arguments() {
            let Some(Literal::Str(name)) = member.value() else {
                continue;
            };
            if DATA_METHODS.contains(&name) {
                let member_name = match member.kind() {
                    Kind::Sym => inspect_symbol(name),
                    _ => inspect(name),
                };
                let message = format!(
                    "`{member_name}` member overrides `Data#{name}` and it may be unexpected."
                );
                cx.offense(member, message);
            }
        }
    }
}

#[rustfmt::skip]
const DATA_METHODS: [&str; 56] = [
    "!", "!=", "!~", "<=>", "==", "===", "__id__", "__send__", "class", "clone", "deconstruct",
    "deconstruct_keys", "define_singleton_method", "display", "dup", "enum_for", "eql?", "equal?",
    "extend", "freeze", "frozen?", "hash", "inspect", "instance_eval", "instance_exec",
    "instance_of?", "instance_variable_defined?", "instance_variable_get",
    "instance_variable_set", "instance_variables", "is_a?", "itself", "kind_of?", "members",
    "method", "methods", "nil?", "object_id", "private_methods", "protected_methods",
    "public_method", "public_methods", "public_send", "remove_instance_variable", "respond_to?",
    "send", "singleton_class", "singleton_method", "singleton_methods", "tap", "then", "to_enum",
    "to_h", "to_s", "with", "yield_self",
];
