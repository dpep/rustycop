//! How many lines of code there are in a method, block, class or module: RuboCop's
//! `CodeLength` and `CodeLengthCalculator`.
//!
//! Adapted from RuboCop's `mixin/code_length.rb` and
//! `metrics/utils/code_length_calculator.rb` (MIT, Copyright (c) Bozhidar Batsov).

use super::method_complexity::max;
use super::util::is_space;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Node, NodeId, Part, Span, Value};

/// The options of these cops.
#[derive(Debug)]
pub struct CodeLength {
    max: f64,
    counts_comments: bool,
    /// What counts as one line, however long it is.
    folds: Vec<Fold>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fold {
    Array,
    Hash,
    Heredoc,
    MethodCall,
}

impl CodeLength {
    /// # Errors
    /// On a `Max` that isn't a number, or something to fold that RuboCop doesn't know.
    pub fn new(config: &CopConfig) -> Result<Self, ConfigError> {
        let names = match config.get("CountAsOne") {
            Some(Value::List(names)) => names.as_slice(),
            Some(Value::Null) | None => &[],
            Some(one) => std::slice::from_ref(one),
        };
        let fold = |value: &Value| match value {
            Value::Str(name) | Value::Symbol(name) => match name.as_str() {
                "array" => Ok(Fold::Array),
                "hash" => Ok(Fold::Hash),
                "heredoc" => Ok(Fold::Heredoc),
                "method_call" => Ok(Fold::MethodCall),
                _ => Err(ConfigError(format!("Unknown foldable type: :{name}."))),
            },
            _ => Err(ConfigError("CountAsOne is not a list of names".into())),
        };
        Ok(Self {
            max: max(config)?,
            counts_comments: config.get("CountComments").is_some_and(Value::is_truthy),
            folds: names.iter().map(fold).collect::<Result<_, _>>()?,
        })
    }

    /// Whether a node may have more lines than allowed. Ask this first.
    pub fn may_exceed(&self, node: Node<'_>) -> bool {
        let source = node.source();
        // Every line but the last has a byte at least.
        (source.len() as f64 >= self.max && f64::from(node.line_count()) > self.max)
            || has_heredoc_below(source)
    }

    /// `check_code_length`. The offense is at `at`.
    pub fn check<'a>(&self, node: Node<'a>, at: impl Into<Span>, label: &str, cx: &mut Cx<'a>) {
        if !self.may_exceed(node) {
            return;
        }
        let known = cx.state::<Option<Index>>().take();
        let index = known.unwrap_or_else(|| Index::new(self.counts_comments, cx));
        let mut length = index.code_length(node, cx);
        if !self.folds.is_empty() {
            self.fold(node, &mut length, &index, cx);
        }
        *cx.state() = Some(index);
        if length as f64 <= self.max {
            return;
        }
        let message = format!(
            "{label} has too many lines. [{length}/{}]",
            self.max.trunc()
        );
        cx.offense_with_fix(at, message, |_, cx| cx.exclude_limit("Max", length));
    }

    /// Takes the lines of what is folded from the length.
    fn fold<'a>(&self, node: Node<'a>, length: &mut i64, index: &Index, cx: &Cx<'a>) {
        for child in node.children() {
            let fold = match child.kind() {
                Kind::Class | Kind::Module => continue,
                Kind::Array => Fold::Array,
                Kind::Hash => Fold::Hash,
                Kind::Str | Kind::Dstr => Fold::Heredoc,
                Kind::Send | Kind::Csend => Fold::MethodCall,
                _ => {
                    self.fold(child, length, index, cx);
                    continue;
                }
            };
            if !self.folds.contains(&fold) {
                self.fold(child, length, index, cx);
            } else if fold != Fold::Heredoc || child.is_heredoc() {
                *length -= index.code_length(child, cx) - 1;
                if fold == Fold::Hash && !child.has_braces() {
                    *length -= lines_of_parentheses(child);
                }
            }
        }
    }
}

/// What the lengths in a file are worked out from, since nodes inside each other share
/// most of their lines.
struct Index {
    counts_comments: bool,
    /// How many of the lines up to each one count, from none at all.
    relevant: Vec<u32>,
    /// In the order of the tree.
    heredocs: Vec<NodeId>,
}

impl Index {
    fn new(counts_comments: bool, cx: &Cx<'_>) -> Self {
        let lines = cx.source().code_line_count();
        let mut index = Self {
            counts_comments,
            relevant: Vec::with_capacity(lines as usize + 1),
            heredocs: Vec::new(),
        };
        let mut count = 0;
        index.relevant.push(count);
        for line in 1..=lines {
            count += u32::from(index.is_relevant(cx.line_text(line)));
            index.relevant.push(count);
        }
        if let Some(root) = cx.root().filter(|root| may_have_heredoc(root.source())) {
            let heredocs = root.each_node().filter(|&node| is_heredoc(node));
            index.heredocs.extend(heredocs.map(Node::id));
        }
        index
    }

    fn has_heredoc(&self, node: Node<'_>, cx: &Cx<'_>) -> bool {
        let next = self.heredocs.partition_point(|&id| id <= node.id());
        let next = self.heredocs.get(next);
        next.is_some_and(|&id| node.contains(cx.node(id)))
    }

    /// How many lines count, of these and those between.
    fn lines(&self, first: u32, last: u32) -> i64 {
        let up_to = |line: u32| self.relevant[(line as usize).min(self.relevant.len() - 1)];
        i64::from(up_to(last.max(first - 1))) - i64::from(up_to(first - 1))
    }

    fn code_length<'a>(&self, node: Node<'a>, cx: &Cx<'a>) -> i64 {
        if matches!(node.kind(), Kind::Class | Kind::Module) {
            return self.class_length(node);
        }
        if let Some(text) = node.loc(Part::HeredocBody) {
            let lines = cx.text(text).split('\n');
            return lines.filter(|line| self.is_relevant(line)).count() as i64 + 2;
        }
        let Some(body) = body_of(node) else { return 0 };
        let (first, last) = (body.first_line(), body.last_line());
        if self.has_heredoc(body, cx) {
            let last_line = |node: Node<'_>| match node.loc(Part::HeredocEnd) {
                Some(end) => cx.line(end.start),
                None => node.last_line(),
            };
            let nodes = body.descendants().filter(|node| node.has_span());
            return self.lines(first, nodes.map(last_line).max().unwrap_or_default());
        }
        let source = body.source();
        if first == last {
            return i64::from(self.is_relevant(source));
        }
        // The first and the last line may hold other code as well.
        let first_line = source.split('\n').next().unwrap_or_default();
        let last_line = source.rsplit('\n').next().unwrap_or_default();
        let ends = [first_line, last_line].map(|line| i64::from(self.is_relevant(line)));
        self.lines(first + 1, last - 1) + ends[0] + ends[1]
    }

    fn class_length(&self, node: Node<'_>) -> i64 {
        let is_class = |node: Node<'_>| matches!(node.kind(), Kind::Class | Kind::Module);
        if node.body().is_some_and(is_class) {
            return 0;
        }
        // RuboCop looks at the line below each: it takes the number for an index.
        let lines = |first: u32, last: u32| self.lines(first + 1, last + 1);
        let end = node.last_line() - 1;
        let mut next = node.first_line() + 1;
        let mut length = 0;
        let mut below = node.descendants();
        while let Some(inner) = below.next() {
            if !is_class(inner) {
                continue;
            }
            below.skip_children();
            let first = inner.first_line();
            if first > next {
                length += lines(next, (first - 1).min(end));
            }
            next = next.max(inner.last_line() + 1);
        }
        if next <= end {
            length += lines(next, end);
        }
        length
    }

    /// Neither blank, which Ruby says of a null byte as well, nor a comment.
    fn is_relevant(&self, line: &str) -> bool {
        let mut code = line.bytes().skip_while(|&byte| is_space(byte.into()));
        match code.next() {
            None => false,
            Some(b'#') => self.counts_comments,
            Some(0) => code.any(|byte| byte != 0 && !is_space(byte.into())),
            Some(_) => true,
        }
    }
}

fn is_heredoc(node: Node<'_>) -> bool {
    matches!(node.kind(), Kind::Str | Kind::Dstr) && node.is_heredoc()
}

/// Whether there is a `<<`.
fn may_have_heredoc(mut source: &str) -> bool {
    while let Some(at) = source.find('<') {
        source = &source[at + 1..];
        if source.starts_with('<') {
            return true;
        }
    }
    false
}

/// Whether a heredoc may start on the last line, which puts its text below the node.
fn has_heredoc_below(source: &str) -> bool {
    let last_line = source.rfind('\n').map_or(source, |at| &source[at..]);
    may_have_heredoc(last_line)
}

/// The code inside, or the node itself if it isn't of a kind that has a body.
fn body_of(node: Node<'_>) -> Option<Node<'_>> {
    use Kind::*;
    match node.kind() {
        Class | Module | Sclass | Block | Numblock | Itblock | Def | Defs => node.body(),
        Casgn => node.rhs().and_then(body_of),
        _ => Some(node),
    }
}

/// A hash without braces leaves the lines of the parentheses around it.
fn lines_of_parentheses(hash: Node<'_>) -> i64 {
    let Some(call) = hash.parent().filter(|call| call.kind().is_call()) else {
        return 0;
    };
    let parentheses = call.loc(Part::Begin).zip(call.loc(Part::End));
    let Some((begin, end)) = parentheses.filter(|_| call.is_parenthesized()) else {
        return 0;
    };
    if call.arguments().count() > 1 {
        return 0;
    }
    i64::from(begin.end != hash.span().start) + i64::from(end.start != hash.span().end)
}
