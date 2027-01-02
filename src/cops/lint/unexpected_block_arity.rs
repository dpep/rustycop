//! Adapted from RuboCop's `lint/unexpected_block_arity.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Slot, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnexpectedBlockArity", |config| {
        let methods = config.get("Methods").and_then(Value::as_map);
        let methods = methods.into_iter().flat_map(|methods| methods.iter());
        let methods = methods.filter_map(|(name, arity)| Some((name.to_owned(), arity.as_int()?)));
        Ok(UnexpectedBlockArity {
            methods: methods.collect(),
        })
    })
}

struct UnexpectedBlockArity {
    methods: Vec<(String, i64)>,
}

impl Cop for UnexpectedBlockArity {
    fn interests(&self) -> Interests {
        let names: Vec<&str> = self.methods.iter().map(|(name, _)| name.as_str()).collect();
        Interests::new().blocks_of(&names)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(actual) = parameter_count(node).filter(|_| node.receiver().is_some()) else {
            return;
        };
        let mut methods = self.methods.iter();
        let Some((name, expected)) = methods.find(|(name, _)| node.is_method(name)) else {
            return;
        };
        if actual < *expected {
            let message =
                format!("`{name}` expects at least {expected} positional arguments, got {actual}.");
            cx.offense(node, message);
        }
    }
}

/// `None` if there can be any number of them.
fn parameter_count(node: Node<'_>) -> Option<i64> {
    use Kind::*;
    let maximum = |slot| match slot {
        Slot::Value(Literal::Int(number)) => Some(number),
        _ => None,
    };
    match node.kind() {
        Numblock => node.slots().find_map(maximum),
        Itblock => Some(1),
        _ if node.arguments().any(|it| it.kind() == Restarg) => None,
        _ => {
            let positional = node
                .arguments()
                .filter(|it| it.is_any(&[Arg, Optarg, Mlhs]));
            Some(positional.count() as i64)
        }
    }
}
