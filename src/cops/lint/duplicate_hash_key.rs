use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateHashKey", |_config| Ok(DuplicateHashKey))
}

struct DuplicateHashKey;

/// Comparing so many keys with each other is cheaper than sorting them.
const FEW: usize = 8;

impl Cop for DuplicateHashKey {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Hash])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.children().nth(1).is_none() {
            return;
        }
        let keys = node.pairs().filter_map(Node::key);
        let keys = keys.filter(|key| key.kind() == Kind::Const || is_recursive_basic_literal(*key));
        let keys: Vec<Node<'a>> = keys.collect();
        if keys.len() <= FEW {
            report_repeated(&keys, cx);
            return;
        }
        // A hash can have thousands of keys: equal ones end up side by side.
        let mut keys: Vec<(u64, Node<'a>)> =
            keys.into_iter().map(|key| (digest(key), key)).collect();
        keys.sort_unstable_by_key(|(digest, key)| (*digest, key.id()));
        for same in keys
            .chunk_by(|a, b| a.0 == b.0)
            .filter(|same| same.len() > 1)
        {
            let same: Vec<Node<'a>> = same.iter().map(|(_, key)| *key).collect();
            report_repeated(&same, cx);
        }
    }
}

fn report_repeated<'a>(keys: &[Node<'a>], cx: &mut Cx<'a>) {
    for (index, key) in keys.iter().enumerate() {
        if keys[..index].iter().any(|first| first.same_code(*key)) {
            cx.offense(*key, "Duplicated key in hash literal.");
        }
    }
}

/// Equal for the same code.
fn digest(key: Node<'_>) -> u64 {
    let mut hasher = FxHasher::default();
    for node in key.each_node() {
        node.kind().hash(&mut hasher);
        match node.value() {
            Some(Literal::Str(text)) => text.hash(&mut hasher),
            Some(Literal::Int(value)) => value.hash(&mut hasher),
            // Equal numbers can be written in several ways.
            Some(_) => {}
            None => node.name().hash(&mut hasher),
        }
    }
    hasher.finish()
}

fn is_recursive_basic_literal(node: Node<'_>) -> bool {
    use Kind::{And, Array, Begin, Dstr, Dsym, Erange, Hash, Irange, Or, Pair, Regexp, Xstr};
    match node.kind() {
        Kind::Send => {
            let operators = ["==", "===", "!=", "<=", ">=", ">", "<", "*", "!", "<=>"];
            node.method_name()
                .is_some_and(|name| operators.contains(&name))
                && node.children().all(is_recursive_basic_literal)
        }
        And | Or | Dstr | Xstr | Dsym | Array | Hash | Irange | Erange | Regexp | Begin | Pair => {
            node.children().all(is_recursive_basic_literal)
        }
        kind => kind.is_basic_literal(),
    }
}
