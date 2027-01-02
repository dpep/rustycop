//! Methods that `nil` has too: RuboCop's `NilMethods`.

use super::allowed_methods::AllowedMethods;
use crate::plugin::CopConfig;

/// `nil.methods` in a RuboCop process on Ruby 3.4, and `to_d`. Sorted.
#[rustfmt::skip]
const NIL_METHODS: [&str; 64] = [
    "!", "!=", "!~", "&", "<=>", "==", "===", "=~", "^", "__id__", "__send__", "class", "clone",
    "define_singleton_method", "display", "dup", "enum_for", "eql?", "equal?", "extend",
    "freeze", "frozen?", "hash", "inspect", "instance_eval", "instance_exec", "instance_of?",
    "instance_variable_defined?", "instance_variable_get", "instance_variable_set",
    "instance_variables", "is_a?", "itself", "kind_of?", "method", "methods", "nil?",
    "object_id", "private_methods", "protected_methods", "public_method", "public_methods",
    "public_send", "rationalize", "remove_instance_variable", "respond_to?", "send",
    "singleton_class", "singleton_method", "singleton_methods", "tap", "then", "to_a", "to_c",
    "to_d", "to_enum", "to_f", "to_h", "to_i", "to_json", "to_r", "to_s", "to_yaml",
    "yield_self",
];

/// Whether `nil` has the method. `to_d` only comes with a library.
pub fn nil_has(name: &str) -> bool {
    name == "|" || name != "to_d" && NIL_METHODS.binary_search(&name).is_ok()
}

/// `nil_methods`, with those that `AllowedMethods` adds.
#[derive(Debug, Default)]
pub struct NilMethods(AllowedMethods);

impl NilMethods {
    pub fn new(config: &CopConfig) -> Self {
        Self(AllowedMethods::new(config))
    }

    pub fn has(&self, name: &str) -> bool {
        name == "to_d" || nil_has(name) || self.0.allow(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_can_be_searched() {
        assert!(NIL_METHODS.is_sorted());
        let none = NilMethods::default();
        assert!(none.has("|") && none.has("to_d") && !none.has("upcase"));
    }
}
