//! The end of a file's tokens, as RuboCop orders them.

use super::Ast;
use crate::source::{Source, Token, TokenKind};

impl Ast {
    /// Where RuboCop's last token starts. Those of a heredoc come before the rest of the
    /// line that it starts on, and a newline comes after the comments right below it.
    pub fn last_token_start(&self) -> Option<u32> {
        let (tokens, source) = (self.tokens(), self.source());
        let last = tokens.last()?;
        let is_comment = |token: &Token| token.kind == TokenKind::Comment;
        let comments = tokens.iter().rev().take_while(|token| is_comment(token));
        let (code, comments) = tokens.split_at(tokens.len() - comments.count());
        let end = code.last().map_or(0, |last| source.line(last.span.start));
        let code = match code.last() {
            Some(last) if last.kind == TokenKind::HeredocEnd => last_on_heredoc_line(code, source),
            last => last.copied(),
        };
        let Some(code) = code else {
            return Some(last.span.start);
        };
        let line = source.line(code.span.start);
        let below = comments
            .iter()
            .find(|comment| source.line(comment.span.start) > line);
        let is_last = match below {
            None => code.kind == TokenKind::Newline || comments.is_empty(),
            Some(_) if code.kind != TokenKind::Newline => false,
            Some(_) if self.version.is_before_prism() => {
                let lines = end..source.line(last.span.start);
                let is_skipped = |line: &str| {
                    !line.is_empty() && matches!(line.trim_start().chars().next(), None | Some('#'))
                };
                lines.skip(1).all(|line| is_skipped(source.line_text(line)))
                    && source.text().len() > last.span.end as usize
            }
            Some(comment) => {
                let mut next = &source.text()[source.line_span(end + 1).start as usize..];
                // Continued lines are no lines of their own.
                loop {
                    next = next.trim_start_matches([' ', '\t', '\x0b', '\x0c', '\r']);
                    match next.strip_prefix("\\\n") {
                        Some(rest) => next = rest,
                        None => break,
                    }
                }
                next.starts_with('#') && source.slice(*comment).starts_with('#')
            }
        };
        Some(if is_last {
            code.span.start
        } else {
            last.span.start
        })
    }
}

/// The last token on the line that the heredocs start on that end the tokens.
fn last_on_heredoc_line(tokens: &[Token], source: &Source) -> Option<Token> {
    let mut depth = 0;
    let begin = tokens.iter().rposition(|token| {
        match token.kind {
            TokenKind::HeredocEnd => depth += 1,
            TokenKind::HeredocBegin => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    let end = source.line_span(source.line(tokens[begin].span.start)).end;
    let rest = tokens[begin..].iter();
    let rest = rest.take_while(|token| token.span.start <= end);
    let last = rest.filter(|token| token.kind != TokenKind::Comment).last();
    // After `<<A \` there is nothing to come after the heredoc.
    last.filter(|last| last.kind != TokenKind::HeredocBegin)
        .or(tokens.last())
        .copied()
}
