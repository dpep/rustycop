//! The same code more than once: RuboCop's `Duplication`.

use crate::plugin::{Literal, Node};

use rustc_hash::FxHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Comparing so many nodes with each other is cheaper than sorting them.
const FEW: usize = 8;
/// How many nodes of each part count at first.
const START: usize = 8;

/// The nodes with the same code as one before them.
pub fn repeated<'a>(nodes: impl Iterator<Item = Node<'a>>) -> Vec<Node<'a>> {
    let groups = groups_of_same_code(nodes).into_iter();
    groups.flat_map(|group| group.into_iter().skip(1)).collect()
}

/// `grouped_duplicates`: those with code that is there at least twice.
pub fn groups_of_same_code<'a>(nodes: impl Iterator<Item = Node<'a>>) -> Vec<Vec<Node<'a>>> {
    groups_with_same(nodes, |node| ((), std::iter::once(node)))
}

/// The same for nodes of which only these parts count, and something besides code.
pub fn groups_with_same<'a, K: Hash + PartialEq, P: Iterator<Item = Node<'a>>>(
    nodes: impl Iterator<Item = Node<'a>>,
    parts: impl Fn(Node<'a>) -> (K, P),
) -> Vec<Vec<Node<'a>>> {
    let nodes: Vec<Node<'a>> = nodes.collect();
    if nodes.len() <= FEW {
        return compare(nodes, &parts);
    }
    // Most differ near their start or in size. The digest of whole nodes is for what is left.
    let groups = by_digest(nodes, &|node| digest(parts(node), START));
    let groups = groups
        .into_iter()
        .flat_map(|same| by_digest(same, &|node| digest(parts(node), usize::MAX)));
    groups.flat_map(|same| compare(same, &parts)).collect()
}

/// Those that may be the same, side by side. All together if they are few.
fn by_digest<'a>(nodes: Vec<Node<'a>>, digest: &impl Fn(Node<'a>) -> u64) -> Vec<Vec<Node<'a>>> {
    if nodes.len() <= FEW {
        return vec![nodes];
    }
    let mut nodes: Vec<(u64, Node<'a>)> =
        nodes.into_iter().map(|node| (digest(node), node)).collect();
    nodes.sort_by_key(|(digest, _)| *digest);
    let same = nodes
        .chunk_by(|a, b| a.0 == b.0)
        .filter(|same| same.len() > 1);
    same.map(|same| same.iter().map(|(_, node)| *node).collect())
        .collect()
}

/// A hash with nodes as keys, where the same code is the same key.
pub struct ByCode<'a, V>(HashMap<u64, Vec<(Node<'a>, V)>>);

impl<'a, V> ByCode<'a, V> {
    pub fn get(&self, node: Node<'_>) -> Option<&V> {
        let mut known = self.0.get(&digest_of(node))?.iter();
        known.find_map(|(key, value)| key.same_code(node).then_some(value))
    }
}

/// Of equal keys, the last one's value counts.
impl<'a, V> FromIterator<(Node<'a>, V)> for ByCode<'a, V> {
    fn from_iter<I: IntoIterator<Item = (Node<'a>, V)>>(entries: I) -> Self {
        let mut known: HashMap<u64, Vec<(Node<'a>, V)>> = HashMap::new();
        for (node, value) in entries {
            let same = known.entry(digest_of(node)).or_default();
            match same.iter_mut().find(|(key, _)| key.same_code(node)) {
                Some(entry) => entry.1 = value,
                None => same.push((node, value)),
            }
        }
        Self(known)
    }
}

fn digest_of(node: Node<'_>) -> u64 {
    digest(((), std::iter::once(node)), usize::MAX)
}

fn compare<'a, K: PartialEq, P: Iterator<Item = Node<'a>>>(
    nodes: Vec<Node<'a>>,
    parts: &impl Fn(Node<'a>) -> (K, P),
) -> Vec<Vec<Node<'a>>> {
    let is_same = |a, b| same_codes(parts(a), parts(b));
    let mut rest = nodes.as_slice();
    while let Some((node, others)) = rest.split_first()
        && !others.iter().any(|other| is_same(*node, *other))
    {
        rest = others;
    }
    if rest.is_empty() {
        return Vec::new();
    }
    let mut groups: Vec<Vec<Node<'a>>> = Vec::new();
    for node in nodes {
        match groups.iter_mut().find(|group| is_same(group[0], node)) {
            Some(group) => group.push(node),
            None => groups.push(vec![node]),
        }
    }
    groups.retain(|group| group.len() > 1);
    groups
}

fn same_codes<'a, K: PartialEq, P: Iterator<Item = Node<'a>>>(
    (a_key, mut a): (K, P),
    (b_key, mut b): (K, P),
) -> bool {
    if a_key != b_key {
        return false;
    }
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if a.same_code(b) => {}
            _ => return false,
        }
    }
}

/// Equal for the same code.
fn digest<'a>((key, parts): (impl Hash, impl Iterator<Item = Node<'a>>), limit: usize) -> u64 {
    let mut hasher = FxHasher::default();
    key.hash(&mut hasher);
    for node in parts.flat_map(|part| part.each_node().take(limit)) {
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
