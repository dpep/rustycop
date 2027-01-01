//! Comments, and how `processed_source` finds them.

use super::methods::{Args, Method};
use super::run::{Flow, Run};
use super::value::{List, Value};
use crate::source::Comment;

type Found<'r> = Flow<'r, Option<Value<'r>>>;

impl<'r> Run<'r, '_, '_> {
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
