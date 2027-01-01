//! Runs recorded patterns the way `script/pattern/match.rb` does, with the same
//! stand-ins for the functions and parameters that cops supply.

use rustycop::dev::{Ast, RubyVersion, Source};
use rustycop::plugin::{
    Arg, Capture, Literal, Node, NodeId, Pattern, PatternError, RubyRegex, Slot,
};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) type Ids = HashMap<NodeId, usize>;

pub(crate) struct Tried {
    pub(crate) pattern: Arc<Pattern>,
    consts: HashMap<String, Const>,
    /// `equal?(%1)` needs a node of the tree.
    by_identity: bool,
}

enum Const {
    AnyOf(Vec<Vec<u8>>),
    Regex(RubyRegex),
    Stub,
}

/// A parsed source with its nodes in order.
pub(crate) fn with_nodes<R>(
    ast: &mut Ast,
    text: &str,
    run: impl FnOnce(&[Node], &Ids) -> R,
) -> Option<R> {
    let source = Source::new("t.rb", text.into()).ok()?;
    ast.parse(source, RubyVersion(3, 4), false).ok()?;
    let nodes: Vec<Node> = ast.root()?.each_node().collect();
    Some(run(&nodes, &ids(&nodes)))
}

pub(crate) fn ids(nodes: &[Node]) -> Ids {
    nodes.iter().enumerate().map(|(i, n)| (n.id(), i)).collect()
}

fn constants(json: &Value) -> HashMap<String, Const> {
    let constant = |value: &Value| {
        if let Some(values) = value["any"].as_array() {
            let values = values.iter().map(|v| v.as_str().unwrap().into());
            Const::AnyOf(values.collect())
        } else if let Some(regexp) = value["regexp"].as_str() {
            Const::Regex(RubyRegex::from_literal(regexp).unwrap())
        } else {
            Const::Stub
        }
    };
    let consts = json.as_object().unwrap().iter();
    consts.map(|(k, v)| (k.clone(), constant(v))).collect()
}

/// What the harness stands in for one name with.
type Answer<'e, 'a> = Box<dyn Fn(Slot<'a>, &[Arg<'_, 'a>]) -> bool + 'e>;

impl Tried {
    /// From an entry of what `script/pattern/collect.rb` prints.
    pub(crate) fn new(json: &Value) -> Result<Self, PatternError> {
        let text = json["text"].as_str().unwrap();
        Ok(Self {
            pattern: Pattern::parse(text)?.into(),
            consts: constants(&json["consts"]),
            by_identity: text.contains("equal?(%1)"),
        })
    }

    /// Calls `found` with the place of each node that matches, and its captures.
    pub(crate) fn run<'a>(
        &self,
        nodes: &[Node<'a>],
        ids: &Ids,
        mut found: impl FnMut(usize, Vec<u8>),
    ) {
        let needs = self.pattern.needs();
        let answers: Vec<Answer<'_, 'a>> =
            needs.iter().map(|name| self.answer(name, ids)).collect();
        for (i, node) in nodes.iter().enumerate() {
            let mut supplied: Vec<(&str, Arg<'_, 'a>)> = needs
                .iter()
                .zip(&answers)
                .map(|(name, answer)| (&**name, Arg::Call(answer)))
                .collect();
            if self.by_identity {
                let first = node.children().next().map_or(Slot::Nil, Slot::Node);
                let given = supplied.iter_mut().find(|(name, _)| *name == "1");
                given.unwrap().1 = Arg::Slot(first);
            }
            let bound = self.pattern.with(&supplied);
            let Some(captures) = bound.capture_list(Slot::Node(*node)) else {
                continue;
            };
            let mut text = Vec::new();
            canon(&Capture::Many(captures), ids, &mut text);
            found(i, text);
        }
    }

    fn answer<'e, 'a: 'e>(&'e self, name: &'e str, ids: &'e Ids) -> Answer<'e, 'a> {
        match self.consts.get(name) {
            Some(Const::AnyOf(values)) => Box::new(move |slot, _| {
                let mut text = Vec::new();
                canon(&Capture::One(slot), ids, &mut text);
                values.contains(&text)
            }),
            Some(Const::Regex(regex)) => Box::new(|slot, _| Arg::Regex(regex).accepts(slot)),
            Some(Const::Stub) | None => Box::new(move |slot, args| {
                let is_number = name.starts_with(|c: char| c.is_ascii_digit());
                let is_param = is_number || self.pattern.text().contains(&format!("%{name}"));
                let mut text = if is_param { b"%".to_vec() } else { Vec::new() };
                text.extend(name.as_bytes());
                text.push(b'(');
                canon(&Capture::One(slot), ids, &mut text);
                text.push(b';');
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        text.push(b',');
                    }
                    match arg {
                        Arg::Name(name) => text.extend(format!(":{name}").as_bytes()),
                        Arg::Str(name) => text.extend(format!("\"{name}\"").as_bytes()),
                        Arg::Slot(slot) => canon(&Capture::One(*slot), ids, &mut text),
                        _ => text.push(b'P'),
                    }
                }
                text.push(b')');
                crc32(&text) % 4 != 0
            }),
        }
    }
}

/// As `Shared.canon` in `script/pattern/shared.rb`.
fn canon(capture: &Capture<'_>, ids: &Ids, out: &mut Vec<u8>) {
    let slot = match capture {
        Capture::One(slot) => slot,
        Capture::Many(captures) => {
            out.push(b'[');
            for (i, capture) in captures.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                canon(capture, ids, out);
            }
            return out.push(b']');
        }
    };
    let text = match slot {
        Slot::Nil => "nil".into(),
        Slot::Node(node) => format!("N{}", ids[&node.id()]),
        Slot::Name(name) => format!(":{name}"),
        Slot::Value(value) => match value {
            Literal::Str(text) => format!("\"{text}\""),
            Literal::Bytes(bytes) => {
                out.push(b'"');
                out.extend(*bytes);
                "\"".into()
            }
            Literal::Int(number) => format!("i{number}"),
            Literal::BigInt(_) => "B".into(),
            Literal::Float(number) => format!("f{:016x}", number.to_bits()),
            Literal::Rational(_) => "R".into(),
            Literal::Complex(_) => "C".into(),
        },
    };
    out.extend(text.as_bytes());
}

/// As Ruby's `Zlib.crc32`.
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
        })
    })
}
