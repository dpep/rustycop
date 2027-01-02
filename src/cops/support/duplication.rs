//! The same code more than once: RuboCop's `Duplication`.

use crate::plugin::{Literal, Node};

use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

/// Comparing so many nodes with each other is cheaper than sorting them.
const FEW: usize = 8;

/// The nodes with the same code as one before them.
pub fn repeated<'a>(nodes: impl Iterator<Item = Node<'a>>) -> Vec<Node<'a>> {
    let groups = groups_of_same_code(nodes).into_iter();
    groups.flat_map(|group| group.into_iter().skip(1)).collect()
}

/// `grouped_duplicates`: those with code that is there at least twice.
pub fn groups_of_same_code<'a>(nodes: impl Iterator<Item = Node<'a>>) -> Vec<Vec<Node<'a>>> {
    groups_with_same(nodes, std::iter::once)
}

/// The same for nodes of which only these parts count.
pub fn groups_with_same<'a, P: Iterator<Item = Node<'a>>>(
    nodes: impl Iterator<Item = Node<'a>>,
    parts: impl Fn(Node<'a>) -> P,
) -> Vec<Vec<Node<'a>>> {
    let nodes: Vec<Node<'a>> = nodes.collect();
    if nodes.len() <= FEW {
        return compare(nodes, &parts);
    }
    // A literal can have thousands of parts: equal ones end up side by side.
    let mut nodes: Vec<(u64, Node<'a>)> = nodes
        .into_iter()
        .map(|node| (digest(parts(node)), node))
        .collect();
    nodes.sort_by_key(|(digest, _)| *digest);
    nodes
        .chunk_by(|a, b| a.0 == b.0)
        .filter(|same| same.len() > 1)
        .flat_map(|same| compare(same.iter().map(|(_, node)| *node).collect(), &parts))
        .collect()
}

fn compare<'a, P: Iterator<Item = Node<'a>>>(
    nodes: Vec<Node<'a>>,
    parts: &impl Fn(Node<'a>) -> P,
) -> Vec<Vec<Node<'a>>> {
    let is_same = |a, b| same_codes(parts(a), parts(b));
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

fn same_codes<'a>(
    mut a: impl Iterator<Item = Node<'a>>,
    mut b: impl Iterator<Item = Node<'a>>,
) -> bool {
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if a.same_code(b) => {}
            _ => return false,
        }
    }
}

/// Equal for the same code.
fn digest<'a>(parts: impl Iterator<Item = Node<'a>>) -> u64 {
    let mut hasher = FxHasher::default();
    for node in parts.flat_map(Node::each_node) {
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
