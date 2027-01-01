//! Comments, and how `processed_source` finds them. `associate` follows the parser
//! gem's `Comment::Associator` (MIT).

use super::methods::{Args, Method};
use super::regex::Regex;
use super::run::{Flow, Run};
use super::value::{List, Value};
use crate::source::{Comment, Source};
use crate::tree::{Kind, Node, NodeId};
use rustc_hash::FxHashMap;
use std::sync::LazyLock;

type Found<'r> = Flow<'r, Option<Value<'r>>>;

/// The comments that belong to each node, by their place among all.
pub(super) type Associated<'r> = FxHashMap<NodeId, Vec<&'r Comment>>;

struct Associator<'r> {
    comments: std::slice::Iter<'r, Comment>,
    source: &'r Source,
    found: Associated<'r>,
}

impl<'r> Associator<'r> {
    fn current(&self) -> Option<&'r Comment> {
        self.comments.as_slice().first()
    }

    /// The first line, and those that set something for the file, belong to no node.
    fn skip_magic(&mut self) {
        static MAGIC: LazyLock<[Regex; 2]> = LazyLock::new(|| {
            let magic = r"^#\s*(-\*-|)\s*(frozen_string_literal|warn_indent|warn_past_scope):.*\1$";
            let name = r"(utf8-mac)|(([A-Za-z0-9_-]+?)(-unix|-dos|-mac)|([A-Za-z0-9_-]+))";
            let encoding = format!(r"[\s#](en)?coding\s*[:=]\s*({name})");
            [magic, &encoding].map(|regex| Regex::new(regex, "").expect("it is valid"))
        });
        let [magic, encoding] = &*MAGIC;
        let matches = |regex: &Regex, text: &str| regex.is_match(text).unwrap_or(false);
        let tests: [&dyn Fn(&str) -> bool; 3] = [
            &|text| text.starts_with("#!"),
            &|text| matches(magic, text),
            &|text| matches(encoding, text),
        ];
        for test in tests {
            let text = self
                .current()
                .map(|comment| self.source.slice(comment.span));
            if text.is_some_and(test) {
                self.comments.next();
            }
        }
    }

    fn take_while(&mut self, node: Node<'r>, is_its: impl Fn(&Comment) -> bool) {
        while let Some(comment) = self.current().filter(|comment| is_its(comment)) {
            self.found.entry(node.id()).or_default().push(comment);
            self.comments.next();
        }
    }

    fn visit(&mut self, node: Node<'r>) {
        let (span, last_line) = (node.span(), node.last_line());
        if node.kind() != Kind::Begin {
            self.take_while(node, |comment| comment.span.end <= span.start);
        }
        let Some(comment) = self.current() else {
            return;
        };
        if comment.line > last_line && !node.is_heredoc() {
            return;
        }
        let mut children: Vec<Node<'r>> =
            node.children().filter(|child| child.has_span()).collect();
        if let Kind::If
        | Kind::While
        | Kind::WhilePost
        | Kind::Until
        | Kind::UntilPost
        | Kind::Masgn = node.kind()
        {
            children.sort_by_key(|child| child.span().start);
        }
        for child in children {
            self.visit(child);
        }
        self.take_while(node, |comment| comment.span.end <= span.end);
        self.take_while(node, |comment| comment.line == last_line);
    }
}

impl<'r> Run<'r, '_, '_> {
    /// `ast_with_comments[node]`
    pub(super) fn comments_at(&self, key: &Value<'r>) -> Value<'r> {
        let associated = self.associated.get_or_init(|| {
            let mut associator = Associator {
                comments: self.comments.iter(),
                source: self.source(),
                found: FxHashMap::default(),
            };
            associator.skip_magic();
            if let Some(root) = self.root {
                associator.visit(root);
            }
            associator.found
        });
        let comments = match key {
            Value::Node(node) => associated.get(&node.id()),
            _ => None,
        };
        let comments = comments.into_iter().flatten();
        Value::Array(List::frozen(
            comments.map(|one| Value::Comment(one)).collect(),
        ))
    }

    /// RuboCop has one comment for each line, the last one.
    fn on_line(&self, line: i64) -> Option<&'r Comment> {
        let after = self
            .comments
            .partition_point(|comment| i64::from(comment.line) <= line);
        let last = &self.comments[..after].last()?;
        (i64::from(last.line) == line).then_some(*last)
    }

    fn on_lines(&self, from: i64, to: i64) -> impl Iterator<Item = &'r Comment> {
        let all = self.comments;
        let is_last = move |(n, comment): &(usize, &Comment)| {
            all.get(n + 1).is_none_or(|next| next.line != comment.line)
        };
        let all = all.iter().enumerate().filter(is_last);
        all.map(|(_, comment)| comment)
            .filter(move |comment| (from..=to).contains(&i64::from(comment.line)))
    }

    /// What `processed_source` knows of comments.
    pub(super) fn comments_of(&self, method: Method, x: &Args<'_, 'r>) -> Found<'r> {
        if !x.keywords.is_empty() {
            return Ok(None);
        }
        self.charge(self.comments.len() / 16, x.call.at)?;
        let comments = || self.comments.iter().map(Value::Comment);
        Ok(Some(match (method, x.args, &x.call.given) {
            (Method::AstWithComments, [], None) => match self.root {
                Some(_) => Value::Associated,
                None => Value::Nil,
            },
            (Method::Comments, [], None) => Value::Array(List::frozen(comments().collect())),
            (Method::EachComment | Method::FindComment, [], Some(_)) => {
                let all = List::frozen(comments().collect());
                let method = match method {
                    Method::EachComment => Method::Each,
                    _ => Method::Find,
                };
                return self.array(method, &all, x);
            }
            (Method::CommentAtLine, [Value::Int(line)], None) => {
                self.on_line(*line).map_or(Value::Nil, Value::Comment)
            }
            (Method::LineWithComment, [Value::Int(line)], None) => {
                Value::Bool(self.on_line(*line).is_some())
            }
            (Method::ContainsComment | Method::Commented, [Value::Range(span)], None) => {
                let source = self.source();
                let line = |at| i64::from(source.line(at));
                let found = self.on_lines(line(span.start), line(span.end)).next();
                Value::Bool(found.is_some())
            }
            (Method::EachCommentInLines, [Value::Ints(Some(from), Some(to), exclusive)], given) => {
                let to = if *exclusive { to - 1 } else { *to };
                let found: Vec<_> = self.on_lines(*from, to).map(Value::Comment).collect();
                if given.is_none() {
                    return Ok(Some(Value::Each(found.into())));
                }
                for comment in found {
                    let given = given.as_ref().expect("asked above");
                    self.run_given(given, &[comment], x.call.at, x.base)?;
                }
                Value::Opaque("the result of `each_comment_in_lines`")
            }
            (Method::CommentsBeforeLine, [Value::Int(line)], None) => {
                Value::array(self.on_lines(0, *line).map(Value::Comment))
            }
            _ => return Ok(None),
        }))
    }

    pub(super) fn comment(
        &self,
        method: Method,
        comment: &'r Comment,
        x: &Args<'_, 'r>,
    ) -> Found<'r> {
        if !x.is_bare() {
            return Ok(None);
        }
        let text = self.source().slice(comment.span);
        let is_document = text.starts_with("=begin");
        Ok(Some(match method {
            Method::Text | Method::Source => Value::str(text),
            Method::Loc | Method::Location => Value::Spot(comment.span),
            Method::SourceRange => Value::Range(comment.span),
            Method::IsDocument => Value::Bool(is_document),
            Method::IsInline => Value::Bool(!is_document),
            Method::Type => Value::sym(if is_document { "document" } else { "inline" }),
            _ => return Ok(None),
        }))
    }
}
