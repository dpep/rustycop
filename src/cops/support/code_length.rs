//! How many lines of code there are in a method, block, class or module: RuboCop's
//! `CodeLength` and `CodeLengthCalculator`.
//!
//! Adapted from RuboCop's `mixin/code_length.rb` and
//! `metrics/utils/code_length_calculator.rb` (MIT, Copyright (c) Bozhidar Batsov).

use super::method_complexity::max;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, LineTally, Node, Part, Span, Value};
use std::ops::RangeInclusive;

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

    /// Whether a node may have more lines than allowed. Ask this first. RuboCop does too, so
    /// a heredoc whose text comes after the node's last line can't make it too long.
    pub fn may_exceed(&self, node: Node<'_>) -> bool {
        // Every line but the last has a byte at least.
        f64::from(node.span().len()) >= self.max && f64::from(node.line_count()) > self.max
    }

    /// `check_code_length`. The offense is at `at`.
    pub fn check<'a>(&self, node: Node<'a>, at: impl Into<Span>, label: &str, cx: &mut Cx<'a>) {
        if !self.may_exceed(node) {
            return;
        }
        let mut length = self.code_length(node, cx);
        if !self.folds.is_empty() {
            self.fold(node, &mut length, cx);
        }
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
    fn fold<'a>(&self, node: Node<'a>, length: &mut i64, cx: &Cx<'a>) {
        for child in node.children() {
            let fold = match child.kind() {
                Kind::Class | Kind::Module => continue,
                Kind::Array => Fold::Array,
                Kind::Hash => Fold::Hash,
                Kind::Str | Kind::Dstr => Fold::Heredoc,
                Kind::Send | Kind::Csend => Fold::MethodCall,
                _ => {
                    self.fold(child, length, cx);
                    continue;
                }
            };
            if !self.folds.contains(&fold) {
                self.fold(child, length, cx);
            } else if fold != Fold::Heredoc || child.is_heredoc() {
                *length -= self.code_length(child, cx) - 1;
                if fold == Fold::Hash && !child.has_braces() {
                    *length -= lines_of_parentheses(child);
                }
            }
        }
    }

    fn code_length<'a>(&self, node: Node<'a>, cx: &Cx<'a>) -> i64 {
        if matches!(node.kind(), Kind::Class | Kind::Module) {
            return self.class_length(node, cx);
        }
        if let Some(text) = node.loc(Part::HeredocBody) {
            let mut tally = LineTally::default();
            cx.text(text).split('\n').for_each(|line| tally.add(line));
            return self.relevant(tally) + 2;
        }
        let Some(body) = body_of(node) else { return 0 };
        let (first, last) = (body.first_line(), body.last_line());
        if body.heredocs().any(|node| node.kind() != Kind::Xstr) {
            let last_line = |node: Node<'_>| match node.loc(Part::HeredocEnd) {
                Some(end) => cx.line(end.start),
                None => node.last_line(),
            };
            let nodes = body.descendants().filter(|node| node.has_span());
            return self.lines(first..=nodes.map(last_line).max().unwrap_or_default(), cx);
        }
        // The first and the last line may hold other code as well.
        let source = body.source();
        let mut ends = LineTally::default();
        ends.add(source.split('\n').next().unwrap_or_default());
        if first < last {
            ends.add(source.rsplit('\n').next().unwrap_or_default());
        }
        self.relevant(ends) + self.lines(first + 1..=last.saturating_sub(1), cx)
    }

    fn class_length(&self, node: Node<'_>, cx: &Cx<'_>) -> i64 {
        let is_class = |node: Node<'_>| matches!(node.kind(), Kind::Class | Kind::Module);
        if node.body().is_some_and(is_class) {
            return 0;
        }
        // RuboCop looks at the line below each: it takes the number for an index.
        let lines = |first: u32, last: u32| self.lines(first + 1..=last + 1, cx);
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

    fn lines(&self, lines: RangeInclusive<u32>, cx: &Cx<'_>) -> i64 {
        self.relevant(cx.source().tally(lines))
    }

    fn relevant(&self, tally: LineTally) -> i64 {
        let comments = if self.counts_comments {
            tally.comments
        } else {
            0
        };
        i64::from(tally.code + comments)
    }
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
