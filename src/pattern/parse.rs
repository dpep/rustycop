//! NodePattern's syntax.
//!
//! Adapted from rubocop-ast's `lexer.rex`, `parser.y` and `node.rb` (MIT,
//! Copyright (c) Bozhidar Batsov and contributors). Tokens end where theirs do,
//! surprising as that is for `{:a|:b}`, whose first symbol is `:a|`.

use super::PatternError;
use crate::config::RubyRegex;
use std::ops::Range;
use std::sync::Arc;

/// A piece of a pattern and where it was written.
#[derive(Debug)]
pub(super) struct Term {
    pub(super) syntax: Syntax,
    pub(super) at: Range<usize>,
}

#[derive(Debug)]
pub(super) enum Syntax {
    Wildcard,
    /// `...`
    Rest,
    Literal(Literal),
    Regex(Arc<RubyRegex>),
    Type(String),
    Predicate(String, Vec<Term>),
    Call(String, Vec<Term>),
    /// `%1`, `%name` or `NAME`, without the `%`.
    Param(String),
    /// `_name`
    Unify(String),
    Sequence(Vec<Term>),
    Intersection(Vec<Term>),
    Union(Vec<Vec<Term>>),
    Negation(Box<Term>),
    Parent(Box<Term>),
    Descend(Box<Term>),
    Capture(Box<Term>),
    Repeat(Box<Term>, Arity),
    /// Its terms, and a `...` or `$...` after them.
    AnyOrder(Vec<Term>, Option<Box<Term>>),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Literal {
    Symbol(Box<str>),
    Str(Box<str>),
    Int(i64),
    /// Past `i64`, without leading zeros or `+`.
    BigInt(Box<str>),
    Float(f64),
}

/// How many children a term can match. No `max` is any number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Arity {
    pub(super) min: u32,
    pub(super) max: Option<u32>,
}

impl Arity {
    pub(super) const ONE: Arity = Arity::exactly(1);
    pub(super) const ANY: Arity = Arity { min: 0, max: None };

    pub(super) const fn exactly(n: u32) -> Self {
        Self {
            min: n,
            max: Some(n),
        }
    }

    pub(super) fn plus(self, other: Arity) -> Self {
        Self {
            min: self.min + other.min,
            max: self.max.zip(other.max).map(|(a, b)| a + b),
        }
    }

    fn or(self, other: Arity) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.zip(other.max).map(|(a, b)| a.max(b)),
        }
    }

    pub(super) fn is_fixed(self) -> bool {
        self.max == Some(self.min)
    }

    pub(super) fn contains(self, n: u32) -> bool {
        self.min <= n && self.max.is_none_or(|max| n <= max)
    }
}

impl Term {
    pub(super) fn arity(&self) -> Arity {
        match &self.syntax {
            Syntax::Rest => Arity::ANY,
            Syntax::Repeat(_, arity) => *arity,
            Syntax::Capture(child) => child.arity(),
            Syntax::AnyOrder(terms, None) => Arity::exactly(terms.len() as u32),
            Syntax::AnyOrder(terms, Some(_)) => Arity {
                min: terms.len() as u32,
                max: None,
            },
            Syntax::Union(branches) => branches
                .iter()
                .map(|terms| total_arity(terms))
                .reduce(Arity::or)
                .unwrap_or(Arity::ONE),
            _ => Arity::ONE,
        }
    }

    /// What the error messages call it.
    pub(super) fn describe(&self) -> &'static str {
        match self.syntax {
            Syntax::Sequence(_) => "another sequence",
            Syntax::Repeat(..) => "a repetition",
            Syntax::AnyOrder(..) => "`<>`",
            _ => "this",
        }
    }
}

pub(super) fn total_arity(terms: &[Term]) -> Arity {
    let arities = terms.iter().map(Term::arity);
    arities.fold(Arity::exactly(0), Arity::plus)
}

pub(super) fn parse(text: &str) -> Result<Term, PatternError> {
    let tokens = lex(text)?;
    let mut parser = Parser {
        text,
        tokens,
        next: 0,
    };
    let term = parser.node_pattern()?;
    if let Some((_, at)) = parser.peek() {
        let message = match text.as_bytes()[at.start] {
            b')' | b']' | b'}' | b'>' => "this closes nothing",
            _ => "the pattern has already ended here; to match any of several, use `{ }`",
        };
        return Err(PatternError::new(text, at.clone(), message));
    }
    Ok(term)
}

#[derive(Clone, Debug)]
enum Token {
    Literal(Literal),
    Regex(Arc<RubyRegex>),
    Param(String),
    Unify(String),
    Wildcard,
    Call(String),
    Predicate(String),
    Type(String),
    /// A `(` that touches the name before it.
    Args,
    Rest,
    Sign(u8),
}

type Spanned = (Token, Range<usize>);

fn lex(text: &str) -> Result<Vec<Spanned>, PatternError> {
    let mut tokens = Vec::new();
    let mut lexer = Lexer { text, pos: 0 };
    while let Some(token) = lexer.token()? {
        let takes_arguments = matches!(token.0, Token::Call(_) | Token::Predicate(_));
        tokens.push(token);
        if takes_arguments && lexer.rest().starts_with('(') {
            tokens.push((Token::Args, lexer.pos..lexer.pos + 1));
            lexer.pos += 1;
        }
    }
    Ok(tokens)
}

struct Lexer<'t> {
    text: &'t str,
    pos: usize,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The length of the characters at the start that satisfy `test`.
fn run(text: &str, test: impl Fn(char) -> bool) -> usize {
    text.find(|c| !test(c)).unwrap_or(text.len())
}

/// The length of `[a-z][a-zA-Z0-9_]*` at the start, or 0.
fn identifier(text: &str) -> usize {
    if text.starts_with(|c: char| c.is_ascii_lowercase()) {
        run(text, is_word)
    } else {
        0
    }
}

/// The length of a constant's name, `::` included, or 0.
fn constant(text: &str) -> usize {
    if text.starts_with(|c: char| c.is_ascii_uppercase() || c == ':') {
        run(text, |c| is_word(c) || c == ':')
    } else {
        0
    }
}

impl<'t> Lexer<'t> {
    fn rest(&self) -> &'t str {
        &self.text[self.pos..]
    }

    fn token(&mut self) -> Result<Option<Spanned>, PatternError> {
        loop {
            self.pos += run(self.rest(), char::is_whitespace);
            // `#foo` calls a function, and `# foo` or `#Foo` is a comment.
            if self.rest().starts_with('#') && self.call().is_none() {
                self.pos += run(self.rest(), |c| c != '\n');
                continue;
            }
            break;
        }
        if self.rest().is_empty() {
            return Ok(None);
        }
        let start = self.pos;
        let (token, len) = self.read()?;
        self.pos += len;
        Ok(Some((token, start..self.pos)))
    }

    /// The name after a `#`, and its length.
    fn call(&self) -> Option<&'t str> {
        let name = self.rest().strip_prefix('#')?;
        let owner = match constant(name) {
            0 => 0,
            len if name[len..].starts_with('.') => len + 1,
            _ => return None,
        };
        let method = identifier(&name[owner..]);
        if method == 0 {
            return None;
        }
        let end = owner + method;
        let mark = name[end..].starts_with(['!', '?']);
        Some(&name[..end + usize::from(mark)])
    }

    /// The token here, and its length.
    fn read(&self) -> Result<(Token, usize), PatternError> {
        let rest = self.rest();
        let first = rest.as_bytes()[0];
        if let Some(name) = rest.strip_prefix(':') {
            let symbol = |c: char| is_word(c) || "+@*/?!<>=~|%^&-".contains(c);
            let len = match run(name, symbol) {
                0 if name.starts_with("[]=") => 3,
                0 if name.starts_with("[]") => 2,
                len => len,
            };
            if len > 0 {
                let symbol = Literal::Symbol(name[..len].into());
                return Ok((Token::Literal(symbol), 1 + len));
            }
            if !name.starts_with(':') {
                return Err(self.unexpected());
            }
        }
        if let Some(text) = rest.strip_prefix('"') {
            let end = text
                .find(['"', '\n'])
                .filter(|&i| text[i..].starts_with('"'));
            let end = end.ok_or_else(|| self.error(1, "this string is not closed on its line"))?;
            let string = Literal::Str(text[..end].into());
            return Ok((Token::Literal(string), end + 2));
        }
        if let Some((number, len)) = number(rest) {
            return Ok((Token::Literal(number), len));
        }
        if rest.starts_with("...") {
            return Ok((Token::Rest, 3));
        }
        if b"(){|}[]<>$!^`+*?,".contains(&first) {
            return Ok((Token::Sign(first), 1));
        }
        if first == b'/' {
            return self.regex();
        }
        let named = rest.strip_prefix('%').unwrap_or(rest);
        let prefix = rest.len() - named.len();
        match constant(named) {
            0 => {}
            len => return Ok((Token::Param(named[..len].into()), prefix + len)),
        }
        if first == b'%' {
            let name = run(named, |c| c.is_ascii_lowercase() || c == '_');
            if name > 0 {
                return Ok((Token::Param(named[..name].into()), 1 + name));
            }
            let digits = run(named, |c| c.is_ascii_digit());
            let number = if digits == 0 { "1" } else { &named[..digits] };
            return Ok((Token::Param(number.into()), 1 + digits));
        }
        if let Some(name) = rest.strip_prefix('_') {
            return Ok(match identifier(name) {
                0 => (Token::Wildcard, 1),
                len => (Token::Unify(name[..len].into()), 1 + len),
            });
        }
        if let Some(name) = self.call() {
            return Ok((Token::Call(name.into()), 1 + name.len()));
        }
        match identifier(rest) {
            0 => Err(self.unexpected()),
            len if rest[len..].starts_with('?') => {
                Ok((Token::Predicate(rest[..=len].into()), len + 1))
            }
            _ => {
                let len = run(rest, |c| is_word(c) || c == '-');
                Ok((Token::Type(rest[..len].into()), len))
            }
        }
    }

    fn regex(&self) -> Result<(Token, usize), PatternError> {
        let rest = self.rest();
        let bytes = rest.as_bytes();
        let end = (1..bytes.len()).find(|&i| bytes[i] == b'/' && bytes[i - 1] != b'\\');
        let end = end.ok_or_else(|| self.error(1, "this regexp is not closed"))?;
        let len = end + 1 + run(&rest[end + 1..], |c| "imxo".contains(c));
        let regex = RubyRegex::from_literal(&rest[..len]);
        let regex = regex.map_err(|err| self.error(len, err))?;
        Ok((Token::Regex(regex.into()), len))
    }

    fn error(&self, len: usize, message: impl Into<String>) -> PatternError {
        PatternError::new(self.text, self.pos..self.pos + len, message)
    }

    fn unexpected(&self) -> PatternError {
        let rest = self.rest();
        let first = rest.chars().next().unwrap_or(' ');
        let hint = match first {
            '\'' => "; strings are written with double quotes",
            ':' => "; a symbol with other characters needs a regexp, such as `/\\A\\$stdout\\z/`",
            '&' => "; to match all of several, use `[ ]`",
            '.' => "; any number of children is `...`",
            _ => "",
        };
        let message = format!("`{first}` means nothing here{hint}");
        self.error(first.len_utf8(), message)
    }
}

/// A number at the start, and its length.
fn number(text: &str) -> Option<(Literal, usize)> {
    let sign = usize::from(text.starts_with(['-', '+']));
    let whole = run(&text[sign..], |c| c.is_ascii_digit());
    if whole == 0 {
        return None;
    }
    let end = sign + whole;
    if let Some(after) = text[end..].strip_prefix('.') {
        let fraction = run(after, |c| c.is_ascii_digit());
        if fraction > 0 {
            let len = end + 1 + fraction;
            return Some((Literal::Float(text[..len].parse().ok()?), len));
        }
    }
    let number = match text[..end].parse() {
        Ok(int) => Literal::Int(int),
        Err(_) => {
            let digits = text[sign..end].trim_start_matches('0');
            let minus = if text.starts_with('-') { "-" } else { "" };
            Literal::BigInt(format!("{minus}{digits}").into())
        }
    };
    Some((number, end))
}

struct Parser<'t> {
    text: &'t str,
    tokens: Vec<Spanned>,
    next: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Spanned> {
        self.tokens.get(self.next)
    }

    fn sign(&self) -> Option<u8> {
        match self.peek() {
            Some((Token::Sign(sign), _)) => Some(*sign),
            _ => None,
        }
    }

    fn end(&self) -> usize {
        self.tokens[self.next - 1].1.end
    }

    fn take_sign(&mut self, sign: u8) -> bool {
        let found = self.sign() == Some(sign);
        self.next += usize::from(found);
        found
    }

    fn error(&self, at: Range<usize>, message: impl Into<String>) -> PatternError {
        PatternError::new(self.text, at, message)
    }

    /// A term that matches exactly one child.
    fn node_pattern(&mut self) -> Result<Term, PatternError> {
        let Some((token, at)) = self.peek().cloned() else {
            let end = self.text.trim_end().len();
            let message = if self.tokens.is_empty() {
                "the pattern is empty"
            } else {
                "the pattern stops short"
            };
            return Err(self.error(end..end, message));
        };
        self.next += 1;
        let start = at.start;
        let syntax = match token {
            Token::Literal(literal) => Syntax::Literal(literal),
            Token::Regex(regex) => Syntax::Regex(regex),
            Token::Param(name) => Syntax::Param(name),
            Token::Unify(name) => Syntax::Unify(name),
            Token::Wildcard => Syntax::Wildcard,
            Token::Type(name) => Syntax::Type(name),
            Token::Call(name) => Syntax::Call(name, self.arguments()?),
            Token::Predicate(name) => Syntax::Predicate(name, self.arguments()?),
            Token::Sign(b'(') => Syntax::Sequence(self.list(b')', &at, Self::variadic)?),
            Token::Sign(b'[') => Syntax::Intersection(self.list(b']', &at, Self::node_pattern)?),
            Token::Sign(b'!') => Syntax::Negation(self.boxed()?),
            Token::Sign(b'^') => Syntax::Parent(self.boxed()?),
            Token::Sign(b'`') => Syntax::Descend(self.boxed()?),
            Token::Sign(b'$') => Syntax::Capture(self.boxed()?),
            Token::Sign(b'{') => {
                let union = self.union(&at)?;
                if union.arity() != Arity::ONE {
                    let message = "one child goes here, and this union can match another number";
                    return Err(self.error(union.at, message));
                }
                return Ok(union);
            }
            Token::Args => {
                return Err(self.error(at, "put a space before the `(` that starts a sequence"));
            }
            Token::Rest => {
                return Err(self.error(at, "`...` belongs in a sequence or at the end of `< >`"));
            }
            Token::Sign(sign) => {
                let message = match sign {
                    b'<' => "`< >` belongs in a sequence",
                    b'*' | b'+' | b'?' => "there is nothing before this to repeat",
                    b'|' => "`|` belongs in `{ }`",
                    b',' => "commas only go between arguments, as in `#foo?(1, 2)`",
                    _ => "a term is missing before this",
                };
                return Err(self.error(at, message));
            }
        };
        Ok(Term {
            syntax,
            at: start..self.end(),
        })
    }

    fn boxed(&mut self) -> Result<Box<Term>, PatternError> {
        self.node_pattern().map(Box::new)
    }

    /// A term that may match any number of children.
    fn variadic(&mut self) -> Result<Term, PatternError> {
        let start = self.peek().map_or(0, |(_, at)| at.start);
        if let Some(rest) = self.rest() {
            return Ok(rest);
        }
        let captured = self.sign() == Some(b'$')
            && matches!(self.tokens.get(self.next + 1), Some((Token::Sign(b'<'), _)));
        let first = self.next + usize::from(captured);
        if let Some((Token::Sign(b'<'), open)) = self.tokens.get(first).cloned() {
            self.next = first + 1;
            let term = self.any_order(&open)?;
            return Ok(if captured {
                Term {
                    at: start..term.at.end,
                    syntax: Syntax::Capture(Box::new(term)),
                }
            } else {
                term
            });
        }
        let term = match self.peek().cloned() {
            Some((Token::Sign(b'{'), open)) => {
                self.next += 1;
                self.union(&open)?
            }
            _ => self.node_pattern()?,
        };
        let arity = match self.sign() {
            Some(b'?') => Arity {
                min: 0,
                max: Some(1),
            },
            Some(b'*') => Arity::ANY,
            Some(b'+') => Arity { min: 1, max: None },
            _ => return Ok(term),
        };
        if term.arity() != Arity::ONE {
            return Err(self.error(term.at, "only what matches one child can be repeated"));
        }
        self.next += 1;
        Ok(Term {
            syntax: Syntax::Repeat(Box::new(term), arity),
            at: start..self.end(),
        })
    }

    /// `...` or `$...`
    fn rest(&mut self) -> Option<Term> {
        let token = |i: usize| self.tokens.get(self.next + i);
        let (first, second) = (token(0)?, token(1));
        let (syntax, at, len) = match (first, second) {
            ((Token::Rest, at), _) => (Syntax::Rest, at.clone(), 1),
            ((Token::Sign(b'$'), dollar), Some((Token::Rest, at))) => {
                let rest = Term {
                    syntax: Syntax::Rest,
                    at: at.clone(),
                };
                (Syntax::Capture(Box::new(rest)), dollar.start..at.end, 2)
            }
            _ => return None,
        };
        self.next += len;
        Some(Term { syntax, at })
    }

    fn any_order(&mut self, open: &Range<usize>) -> Result<Term, PatternError> {
        let mut terms = Vec::new();
        let mut rest = None;
        while !self.take_sign(b'>') {
            if let Some(found) = self.rest() {
                if !self.take_sign(b'>') {
                    return Err(self.error(found.at, "`...` goes last in `< >`"));
                }
                rest = Some(Box::new(found));
                break;
            }
            self.check_open(open)?;
            terms.push(self.node_pattern()?);
            if let Some(b'*' | b'+' | b'?') = self.sign() {
                let at = self.tokens[self.next].1.clone();
                return Err(self.error(at, "nothing can be repeated inside `< >`"));
            }
        }
        let at = open.start..self.end();
        if terms.is_empty() {
            return Err(self.error(at, "`< >` needs a term"));
        }
        if terms.len() > 64 {
            return Err(self.error(at, "`< >` holds at most 64 terms"));
        }
        Ok(Term {
            syntax: Syntax::AnyOrder(terms, rest),
            at,
        })
    }

    fn union(&mut self, open: &Range<usize>) -> Result<Term, PatternError> {
        let mut branches = vec![Vec::new()];
        while !self.take_sign(b'}') {
            self.check_open(open)?;
            if self.take_sign(b'|') {
                branches.push(Vec::new());
            } else {
                let term = self.variadic()?;
                branches.last_mut().expect("starts with one").push(term);
            }
        }
        let at = open.start..self.end();
        if branches.len() == 1 {
            let terms = branches.remove(0);
            if terms.is_empty() {
                return Err(self.error(at, "a union can't be empty"));
            }
            branches = terms.into_iter().map(|term| vec![term]).collect();
        }
        Ok(Term {
            syntax: Syntax::Union(branches),
            at,
        })
    }

    fn arguments(&mut self) -> Result<Vec<Term>, PatternError> {
        let Some((Token::Args, open)) = self.peek().cloned() else {
            return Ok(Vec::new());
        };
        self.next += 1;
        let mut arguments = vec![self.node_pattern()?];
        while !self.take_sign(b')') {
            self.check_open(&open)?;
            if !self.take_sign(b',') {
                let at = self.tokens[self.next].1.clone();
                return Err(self.error(at, "arguments are separated by commas"));
            }
            arguments.push(self.node_pattern()?);
        }
        Ok(arguments)
    }

    fn list(
        &mut self,
        close: u8,
        open: &Range<usize>,
        item: fn(&mut Self) -> Result<Term, PatternError>,
    ) -> Result<Vec<Term>, PatternError> {
        let mut items = Vec::new();
        while !self.take_sign(close) {
            self.check_open(open)?;
            items.push(item(self)?);
        }
        if items.is_empty() {
            let at = open.start..self.end();
            return Err(self.error(at, "this needs at least one term"));
        }
        Ok(items)
    }

    /// Fails at the end of the pattern, pointing to what was never closed.
    fn check_open(&self, open: &Range<usize>) -> Result<(), PatternError> {
        if self.peek().is_some() {
            return Ok(());
        }
        let sign = &self.text[open.clone()];
        Err(self.error(open.clone(), format!("this `{sign}` is never closed")))
    }
}
