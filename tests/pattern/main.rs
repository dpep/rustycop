//! Our matcher against rubocop-ast's, over patterns and matches that were
//! recorded by `script/pattern`. See `tests/fixtures/pattern/README.md`.

mod allocations;
mod api;
mod harness;
mod rules;

use harness::{Tried, crc32, with_nodes};
use rustycop::dev::{Ast, Scan};
use rustycop::plugin::{Cop, Cx, Interests, Node, NodeId, Pattern};
use serde_json::Value;
use std::fmt::Write;
use std::sync::{Arc, Mutex};

#[test]
fn matches_what_rubocop_ast_matches() {
    let recorded: Value =
        serde_json::from_str(include_str!("../fixtures/pattern/recorded.json")).unwrap();
    let patterns = recorded["patterns"].as_array().unwrap();
    let sources = recorded["sources"].as_array().unwrap();
    assert!(patterns.len() > 1000, "only {} patterns", patterns.len());
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let shares = patterns.chunks(patterns.len().div_ceil(4));
        let threads: Vec<_> = shares
            .map(|share| scope.spawn(|| disagreeing(share, sources)))
            .collect();
        let wrong = threads.into_iter().map(|thread| thread.join().unwrap());
        wrong.flatten().collect()
    });
    assert!(
        wrong.is_empty(),
        "{} disagree\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn disagreeing(patterns: &[Value], sources: &[Value]) -> Vec<String> {
    let tried: Vec<Tried> = patterns
        .iter()
        .map(|json| Tried::new(json).unwrap_or_else(|err| panic!("{err}")))
        .collect();
    let mut found = vec![(0, String::new()); tried.len()];
    let mut ast = Ast::default();
    for (place, text) in sources.iter().enumerate() {
        let parsed = with_nodes(&mut ast, text.as_str().unwrap(), |nodes, ids| {
            for (pattern, (matches, lines)) in tried.iter().zip(&mut found) {
                pattern.run(nodes, ids, |node, captures| {
                    *matches += 1;
                    writeln!(lines, "{place} {node} {}", crc32(&captures)).unwrap();
                });
            }
        });
        assert!(parsed.is_some(), "{text} does not parse");
    }
    let results = patterns.iter().zip(&found);
    let wrong = results.filter_map(|(json, (matches, lines))| {
        let expected = json["matches"].as_u64().unwrap();
        let agrees = *matches == expected && json["crc"] == crc32(lines.as_bytes());
        (!agrees).then(|| format!("{}: {matches} matches, not {expected}", json["text"]))
    });
    wrong.collect()
}

/// Notes the nodes that a cop made of one pattern is called with.
struct Called {
    pattern: Arc<Pattern>,
    nodes: Arc<Mutex<Vec<NodeId>>>,
}

impl Cop for Called {
    fn interests(&self) -> Interests {
        Interests::patterns(&[&self.pattern])
    }

    fn on_node<'a>(&self, node: Node<'a>, _: &mut Cx<'a>) {
        self.nodes.lock().unwrap().push(node.id());
    }
}

/// A cop is called once with each node that its pattern matches.
#[test]
fn interests_leave_out_no_match() {
    let recorded: Value =
        serde_json::from_str(include_str!("../fixtures/pattern/recorded.json")).unwrap();
    let patterns = recorded["patterns"].as_array().unwrap();
    let tried: Vec<Tried> = patterns
        .iter()
        .map(|json| Tried::new(json).unwrap())
        .collect();
    let called: Vec<_> = tried
        .iter()
        .map(|tried| Called {
            pattern: tried.pattern.clone(),
            nodes: Arc::default(),
        })
        .collect();
    let nodes: Vec<_> = called.iter().map(|cop| cop.nodes.clone()).collect();
    let cops = called.into_iter().enumerate();
    let mut scan = Scan::new(cops.map(|(i, cop)| (format!("Test/Cop{i}"), cop)));
    let mut ast = Ast::default();
    let narrow = tried
        .iter()
        .filter(|tried| tried.pattern.is_broad().is_none());
    let share = narrow.count() * 100 / tried.len();
    assert!(share > 75, "only {share}% narrowed");
    for text in recorded["sources"].as_array().unwrap() {
        with_nodes(&mut ast, text.as_str().unwrap(), |_, _| ()).unwrap();
        scan.run(&ast);
        let all: Vec<Node> = ast.root().unwrap().each_node().collect();
        let ids = harness::ids(&all);
        for (tried, nodes) in tried.iter().zip(&nodes) {
            let mut nodes = std::mem::take(&mut *nodes.lock().unwrap());
            let times = nodes.len();
            nodes.sort();
            nodes.dedup();
            assert_eq!(times, nodes.len(), "{:?} is called twice", tried.pattern);
            tried.run(&all, &ids, |node, _| {
                let id = all[node].id();
                assert!(
                    nodes.contains(&id),
                    "{:?} misses {:?}",
                    tried.pattern,
                    all[node].source()
                );
            });
        }
    }
}
