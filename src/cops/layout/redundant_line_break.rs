use crate::cops::support::check_single_line_suitability::{SingleLineSuitability, to_single_line};
use crate::cops::support::reparsed_equivalence::{Oversized, Reparsed, verified_by_reparse};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Literal, Node, NodeId, Part, Slot};
use crate::plugin::{RubyRegex, Value};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const MESSAGE: &str = "Redundant line break detected.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/RedundantLineBreak", |config| {
        Ok(RedundantLineBreak {
            single_line: SingleLineSuitability::new(config)?,
            inspects_blocks: config.get("InspectBlocks").is_some_and(Value::is_truthy),
            breaks_block_chains: config.is_enabled("Layout/SingleLineBlockChain"),
        })
    })
}

struct RedundantLineBreak {
    single_line: SingleLineSuitability,
    inspects_blocks: bool,
    /// Another cop puts what follows a block on its own line.
    breaks_block_chains: bool,
}

#[derive(Default)]
struct Found {
    /// The whole expressions that were looked at.
    seen: HashSet<NodeId>,
    /// What could be on one line.
    candidates: Vec<NodeId>,
}

impl Cop for RedundantLineBreak {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new()
            .every_call()
            .kinds(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn, Masgn])
            .kinds(&[OpAsgn, OrAsgn, AndAsgn])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.kind().is_call() {
            let ends_oddly = || cx.source().text().ends_with("%\n\n");
            if node.kind() != Kind::Lvasgn || !ends_oddly() {
                self.check(node, cx);
            }
            return;
        }
        // The call around it came first, and has the same whole expression.
        if node.parent().is_some_and(|p| p.kind() == Kind::Send) {
            return;
        }
        let whole = whole_expression(node);
        if is_multiline(whole) && cx.state::<Found>().seen.insert(whole.id()) {
            self.check(whole, cx);
        }
    }

    /// Whether a fix changes the meaning takes parsing the file again, so that is asked
    /// about all of them at once. RuboCop asks one by one, which decides what the next
    /// ones are, so each answer that is no starts a new round.
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let found = std::mem::take(&mut cx.state::<Found>().candidates);
        let candidates: Vec<Node<'a>> = found.into_iter().map(|id| cx.node(id)).collect();
        let mut answers: HashMap<NodeId, bool> = HashMap::new();
        let chosen = loop {
            let is_same = |node: Node<'_>| *answers.get(&node.id()).unwrap_or(&true);
            let chosen = self.choose(&candidates, cx, is_same);
            let new = chosen.iter().copied();
            let new: Vec<_> = new.filter(|n| !answers.contains_key(&n.id())).collect();
            if new.is_empty() {
                break chosen;
            }
            answers.extend(new.iter().map(|node| (node.id(), false)));
            let same = verified_by_reparse(cx, &new, Oversized::Verify, &OnOneLine);
            answers.extend(same.iter().map(|node| (node.id(), true)));
        };
        for node in chosen {
            cx.offense_with_fix(node, MESSAGE, |fixer, cx| {
                OnOneLine.correct(fixer, node, cx);
            });
        }
    }
}

impl RedundantLineBreak {
    fn check<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if is_multiline(node)
            && self.single_line.is_suitable(node, cx)
            && self.is_inspected(node, cx)
        {
            cx.state::<Found>().candidates.push(node.id());
        }
    }

    /// Those of the candidates to report, if `is_same` is right about which can change.
    fn choose<'a>(
        &self,
        candidates: &[Node<'a>],
        cx: &Cx<'a>,
        is_same: impl Fn(Node<'a>) -> bool,
    ) -> Vec<Node<'a>> {
        let mut chosen: Vec<Node<'a>> = Vec::new();
        // The first and last lines of each group that fixes would join.
        let mut joined: Vec<(u32, u32)> = Vec::new();
        for &node in candidates {
            let is_inside = |outer: &Node<'_>| outer.span().contains(node.span());
            if chosen.iter().any(is_inside) {
                continue;
            }
            let (first, last) = (node.first_line(), node.last_line());
            let mut lines = (first, last);
            for &(from, to) in &joined {
                if from <= last && first <= to {
                    lines = (lines.0.min(from), lines.1.max(to));
                }
            }
            if !self.single_line.is_too_long(lines, cx) && is_same(node) {
                joined.retain(|&(from, to)| from < lines.0 || to > lines.1);
                joined.push(lines);
                chosen.push(node);
            }
        }
        chosen
    }

    fn is_inspected<'a>(&self, node: Node<'a>, cx: &Cx<'a>) -> bool {
        if matches!(node.kind(), Kind::And | Kind::Or) {
            let operator = node.loc(Part::Operator);
            return operator.is_some_and(|at| cx.line_text(cx.line(at.start)).ends_with('\\'));
        }
        let is_index = |node: Node<'_>| node.kind() == Kind::Send && node.is_method("[]");
        if is_index(node) && node.receiver().is_some_and(is_index) {
            return false;
        }
        let blocks = || node.descendants().filter(|n| n.kind().is_any_block());
        let is_chained = |block: Node<'_>| {
            let call = block.parent().filter(|parent| parent.kind().is_call());
            call.is_some_and(|call| call.loc(Part::Dot).is_some()) && block.is_single_line_block()
        };
        if self.breaks_block_chains && blocks().any(is_chained) {
            return false;
        }
        self.inspects_blocks
            || !node.kind().is_any_block() && !blocks().any(|block| !block.is_single_line_block())
    }
}

/// A block leaves out its call, as in RuboCop.
fn is_multiline(node: Node<'_>) -> bool {
    match node.kind().is_any_block() {
        true => !node.is_single_line_block(),
        false => node.is_multiline(),
    }
}

fn whole_expression(mut node: Node<'_>) -> Node<'_> {
    while let Some(parent) = node.parent() {
        let is_part = match parent.kind() {
            Kind::Send | Kind::And | Kind::Or => true,
            kind if kind.is_any_block() => {
                parent.send_node().is_some_and(|call| call.same_code(node))
                    && (node.is_parenthesized() || !node.has_arguments())
            }
            _ => false,
        };
        if !is_part {
            break;
        }
        node = parent;
    }
    node
}

fn on_one_line(node: Node<'_>) -> String {
    let code = to_single_line(node.source());
    code.trim_matches(is_space).to_owned()
}

struct OnOneLine;

impl Reparsed for OnOneLine {
    fn correct<'a>(&self, fixer: &mut Fixer, node: Node<'a>, _: &Cx<'a>) {
        fixer.replace(node, on_one_line(node));
    }

    /// Line breaks inside an expression are nothing to the code around it.
    fn alone(&self, node: Node<'_>) -> Option<String> {
        Some(on_one_line(node))
    }

    /// Line numbers change, and that is fine.
    fn preprocess<'t>(&self, code: &'t str) -> Cow<'t, str> {
        static LINE: LazyLock<RubyRegex> =
            LazyLock::new(|| RubyRegex::new(r"\b__LINE__\b").expect("the pattern is fixed"));
        if !code.contains("__LINE__") {
            return code.into();
        }
        let mut out = String::new();
        let mut done = 0;
        while let Some((start, end)) = LINE.find_from(code, done) {
            out.push_str(&code[done..start]);
            out.push_str("__LINE0__");
            done = end;
        }
        out.push_str(&code[done..]);
        out.into()
    }

    /// `"a" \` with `"b"` below it is `"ab"`, and with `'b'` it becomes `"a" + 'b'`.
    fn is_same(&self, before: Option<Node<'_>>, after: Option<Node<'_>>) -> bool {
        match (before, after) {
            (Some(before), Some(after)) => is_same_but_for_strings(before, after),
            (None, None) => true,
            _ => false,
        }
    }
}

fn is_same_but_for_strings(a: Node<'_>, b: Node<'_>) -> bool {
    if a.same_code(b) {
        return true;
    }
    match (Joint::parts(a), Joint::parts(b)) {
        (Some(a), Some(b)) => {
            return a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.is_same(b));
        }
        (None, None) => {}
        _ => return false,
    }
    let is_same = |pair| match pair {
        (Slot::Node(a), Slot::Node(b)) => is_same_but_for_strings(a, b),
        (Slot::Nil, Slot::Nil) => true,
        (Slot::Name(a), Slot::Name(b)) => a == b,
        (Slot::Value(a), Slot::Value(b)) => a == b,
        _ => false,
    };
    a.kind() == b.kind()
        && a.slots().count() == b.slots().count()
        && a.slots().zip(b.slots()).all(is_same)
}

/// A piece of a string that may be put together from several.
enum Joint<'a> {
    Text(Vec<u8>),
    Code(Node<'a>),
}

impl<'a> Joint<'a> {
    /// The pieces of a string, or of strings with `+` between them. Text next to text is
    /// one piece.
    fn parts(node: Node<'a>) -> Option<Vec<Self>> {
        let mut parts = Vec::new();
        Self::collect(node, &mut parts).then_some(parts)
    }

    fn collect(node: Node<'a>, parts: &mut Vec<Self>) -> bool {
        match node.kind() {
            Kind::Str => {
                let text = match node.value() {
                    Some(Literal::Str(text)) => text.as_bytes(),
                    Some(Literal::Bytes(bytes)) => bytes,
                    _ => return false,
                };
                match parts.last_mut() {
                    Some(Joint::Text(before)) => before.extend_from_slice(text),
                    _ => parts.push(Joint::Text(text.to_vec())),
                }
                true
            }
            Kind::Dstr => {
                for part in node.children() {
                    if !Self::collect(part, parts) {
                        parts.push(Joint::Code(part));
                    }
                }
                true
            }
            Kind::Send if Self::is_string(node) => {
                let strings = node.receiver().into_iter().chain(node.arguments());
                strings.for_each(|string| {
                    Self::collect(string, parts);
                });
                true
            }
            _ => false,
        }
    }

    fn is_string(node: Node<'_>) -> bool {
        match node.kind() {
            Kind::Str | Kind::Dstr => true,
            Kind::Send => {
                let receiver = node.receiver();
                node.is_method("+")
                    && receiver.is_some_and(Self::is_string)
                    && node.arguments().all(Self::is_string)
            }
            _ => false,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Code(a), Self::Code(b)) => is_same_but_for_strings(*a, *b),
            _ => false,
        }
    }
}
