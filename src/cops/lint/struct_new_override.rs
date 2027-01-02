//! Adapted from RuboCop's `lint/struct_new_override.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::{inspect, inspect_symbol};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/StructNewOverride", |_config| Ok(StructNewOverride))
}

struct StructNewOverride;

impl Cop for StructNewOverride {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["new"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node
            .receiver()
            .is_some_and(|it| it.is_global_const("Struct"))
        {
            return;
        }
        for (index, member) in node.arguments().enumerate() {
            let (name, written) = match member.kind() {
                Kind::Str if index > 0 => match member.str_value() {
                    Some(name) => (name, inspect(name)),
                    None => continue,
                },
                Kind::Sym => match member.name() {
                    Some(name) => (name, inspect_symbol(name)),
                    None => continue,
                },
                _ => continue,
            };
            if STRUCT_METHODS.binary_search(&name).is_ok() {
                let message = format!(
                    "`{written}` member overrides `Struct#{name}` and it may be unexpected."
                );
                cx.offense(member, message);
            }
        }
    }
}

const STRUCT_METHODS: [&str; 124] = [
    "!",
    "!=",
    "!~",
    "<=>",
    "==",
    "===",
    "[]",
    "[]=",
    "__id__",
    "__send__",
    "all?",
    "any?",
    "chain",
    "chunk",
    "chunk_while",
    "class",
    "clone",
    "collect",
    "collect_concat",
    "compact",
    "count",
    "cycle",
    "deconstruct",
    "deconstruct_keys",
    "define_singleton_method",
    "detect",
    "dig",
    "display",
    "drop",
    "drop_while",
    "dup",
    "each",
    "each_cons",
    "each_entry",
    "each_pair",
    "each_slice",
    "each_with_index",
    "each_with_object",
    "entries",
    "enum_for",
    "eql?",
    "equal?",
    "extend",
    "filter",
    "filter_map",
    "find",
    "find_all",
    "find_index",
    "first",
    "flat_map",
    "freeze",
    "frozen?",
    "grep",
    "grep_v",
    "group_by",
    "hash",
    "include?",
    "inject",
    "inspect",
    "instance_eval",
    "instance_exec",
    "instance_of?",
    "instance_variable_defined?",
    "instance_variable_get",
    "instance_variable_set",
    "instance_variables",
    "is_a?",
    "itself",
    "kind_of?",
    "lazy",
    "length",
    "map",
    "max",
    "max_by",
    "member?",
    "members",
    "method",
    "methods",
    "min",
    "min_by",
    "minmax",
    "minmax_by",
    "nil?",
    "none?",
    "object_id",
    "one?",
    "partition",
    "private_methods",
    "protected_methods",
    "public_method",
    "public_methods",
    "public_send",
    "reduce",
    "reject",
    "remove_instance_variable",
    "respond_to?",
    "reverse_each",
    "select",
    "send",
    "singleton_class",
    "singleton_method",
    "singleton_methods",
    "size",
    "slice_after",
    "slice_before",
    "slice_when",
    "sort",
    "sort_by",
    "sum",
    "take",
    "take_while",
    "tally",
    "tap",
    "then",
    "to_a",
    "to_enum",
    "to_h",
    "to_s",
    "to_set",
    "uniq",
    "values",
    "values_at",
    "yield_self",
    "zip",
];
