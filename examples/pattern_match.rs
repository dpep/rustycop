//! Prints what `script/pattern/match.rb` prints, by our matcher, to compare
//! them with `script/pattern/compare.py`.
//!
//!     cargo run --release --example pattern_match -- patterns.json sources.jsonl
//!
//! With `FULL=1` captures are text, not a CRC. With `SABOTAGE=1` no pattern
//! matches, which the comparison has to notice.

#[path = "../tests/pattern/harness.rs"]
mod harness;

use harness::{Tried, crc32, with_nodes};
use rustycop::dev::Ast;
use serde_json::Value;
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_set = |name| std::env::var_os(name).is_some();
    let (full, sabotage) = (is_set("FULL"), is_set("SABOTAGE"));
    let text = std::fs::read_to_string(&args[0]).unwrap();
    let patterns: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut tried = Vec::new();
    for (i, json) in patterns.iter().enumerate() {
        match Tried::new(json) {
            Ok(pattern) => tried.push((i, pattern)),
            Err(err) => writeln!(out, "X {i} {}", err.message).unwrap(),
        }
    }
    if sabotage {
        tried.clear();
    }

    let sources = std::fs::read_to_string(&args[1]).unwrap();
    let mut ast = Ast::default();
    for (file, line) in sources.lines().enumerate() {
        let json: Value = serde_json::from_str(line).unwrap();
        let text = json["source"].as_str().unwrap();
        let parsed = with_nodes(&mut ast, text, |nodes, ids| {
            writeln!(out, "F {file} {}", nodes.len()).unwrap();
            for (i, pattern) in &tried {
                pattern.run(nodes, ids, |node, captures| {
                    if full {
                        let text = String::from_utf8_lossy(&captures);
                        writeln!(out, "{i} {node} {text}").unwrap();
                    } else {
                        writeln!(out, "{i} {node} {}", crc32(&captures)).unwrap();
                    }
                });
            }
        });
        if parsed.is_none() {
            writeln!(out, "F {file} -").unwrap();
        }
    }
}
