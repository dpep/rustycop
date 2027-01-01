//! Prism, behind a safe door. All of the crate's unsafe code is here and in
//! the generated `syntax`, and nothing outside `tree` sees either.

mod syntax;

pub(in crate::tree) use syntax::*;

use crate::source::{Span, Token, TokenKind};
use ruby_prism_sys::*;
use std::ffi::{CStr, c_char, c_void};
use std::marker::PhantomData;

/// Prism's token struct, which the bindings leave out with the callback that
/// takes it. `known_tokens` fails if a new Prism changes either.
#[repr(C)]
struct RawToken {
    kind: u32,
    start: *const u8,
    end: *const u8,
}

type LexCallback = unsafe extern "C" fn(*mut pm_parser_t, *const RawToken, *mut c_void);

unsafe extern "C" {
    fn pm_parser_lex_callback_set(
        parser: *mut pm_parser_t,
        callback: LexCallback,
        data: *mut c_void,
    );
}

/// What the lexer calls back with.
struct Lexed<'t> {
    source: *const u8,
    tokens: &'t mut Vec<Token>,
}

unsafe extern "C" fn on_token(_: *mut pm_parser_t, token: *const RawToken, data: *mut c_void) {
    // SAFETY: Prism passes the pointer given to `pm_parser_lex_callback_set`,
    // which outlives the parse, and a token that is live during the call.
    let (lexed, token) = unsafe { (&mut *data.cast::<Lexed>(), &*token) };
    let Some(kind) = TOKEN_KINDS.get(token.kind as usize).copied().flatten() else {
        return;
    };
    let offset = |at: *const u8| (at as usize - lexed.source as usize) as u32;
    let span = Span::new(offset(token.start), offset(token.end));
    if span.is_empty() {
        // Prism marks the edges of a percent array this way.
        return;
    }
    lexed.tokens.push(Token { span, kind });
}

pub(in crate::tree) struct Options {
    /// Prism's own name for a grammar, such as `3.4`.
    pub(in crate::tree) version: &'static str,
    pub(in crate::tree) lock_encoding: bool,
}

/// A parsed source. Everything borrowed from it lives in its arena.
pub(in crate::tree) struct Parsed<'s> {
    arena: *mut pm_arena_t,
    options: *mut pm_options_t,
    parser: *mut pm_parser_t,
    root: *const pm_program_node,
    _source: PhantomData<&'s [u8]>,
}

impl<'s> Parsed<'s> {
    /// Tokens, when asked for, arrive in the order Prism lexes them: the body
    /// of a heredoc comes before the rest of the line that opens it.
    pub(in crate::tree) fn new(
        source: &'s [u8],
        options: &Options,
        tokens: Option<&mut Vec<Token>>,
    ) -> Self {
        let mut lexed = tokens.map(|tokens| Lexed {
            source: source.as_ptr(),
            tokens,
        });
        // SAFETY: the source, options, arena and callback data all outlive
        // the parser, which `drop` frees first. `pm_parse` returns a program
        // node, never null, and the callback is not called after it returns.
        unsafe {
            let arena = pm_arena_new();
            let raw = pm_options_new();
            pm_options_version_set(raw, options.version.as_ptr().cast(), options.version.len());
            // RuboCop parses files as scripts that may `yield` or `return`.
            pm_options_partial_script_set(raw, true);
            pm_options_encoding_locked_set(raw, options.lock_encoding);
            let parser = pm_parser_new(arena, source.as_ptr(), source.len(), raw);
            if let Some(lexed) = &mut lexed {
                pm_parser_lex_callback_set(parser, on_token, (&raw mut *lexed).cast());
            }
            let root = pm_parse(parser).cast();
            Self {
                arena,
                options: raw,
                parser,
                root,
                _source: PhantomData,
            }
        }
    }

    pub(in crate::tree) fn root(&self) -> Program<'_> {
        // SAFETY: the arena that holds the root lives as long as `self`.
        unsafe { Program(&*self.root) }
    }

    /// How many constants there are; ids run from 1 to this.
    pub(in crate::tree) fn constant_count(&self) -> u32 {
        // SAFETY: the parser is live.
        unsafe { pm_parser_constants_size(self.parser) as u32 }
    }

    pub(in crate::tree) fn constant(&self, id: u32) -> &[u8] {
        assert!(0 < id && id <= self.constant_count());
        // SAFETY: the id is in range, and constants live in the source or arena.
        unsafe {
            let constant = pm_parser_constant(self.parser, id);
            slice(pm_constant_start(constant), pm_constant_length(constant))
        }
    }

    pub(in crate::tree) fn comments(&self) -> impl Iterator<Item = Span> {
        // SAFETY: each call gets a comment of the live parser; the list ends in null.
        let first = unsafe { pm_parser_comments_first(self.parser) };
        // SAFETY: as above.
        let next = |comment| unsafe { pm_comment_next(comment) };
        // SAFETY: as above.
        let at = |comment| span(unsafe { pm_comment_location(comment) });
        linked(first, next).map(at)
    }

    pub(in crate::tree) fn has_errors(&self) -> bool {
        // SAFETY: the parser is live.
        unsafe { pm_parser_errors_size(self.parser) > 0 }
    }

    pub(in crate::tree) fn errors(&self) -> impl Iterator<Item = Problem<'_>> {
        // SAFETY: the parser is live.
        problems(unsafe { pm_parser_errors_first(self.parser) })
    }

    pub(in crate::tree) fn warnings(&self) -> impl Iterator<Item = Problem<'_>> {
        // SAFETY: the parser is live.
        problems(unsafe { pm_parser_warnings_first(self.parser) })
    }
}

impl Drop for Parsed<'_> {
    fn drop(&mut self) {
        // SAFETY: made by the matching `new` calls and freed once, the parser
        // before what it points into.
        unsafe {
            pm_parser_free(self.parser);
            pm_arena_free(self.arena);
            pm_options_free(self.options);
        }
    }
}

pub(in crate::tree) struct Problem<'p> {
    /// Prism's name for it, such as `string_literal_eof`.
    pub(in crate::tree) kind: &'p str,
    pub(in crate::tree) message: &'p str,
    pub(in crate::tree) span: Span,
}

fn problems<'p>(first: *const pm_diagnostic_t) -> impl Iterator<Item = Problem<'p>> {
    // SAFETY: the list holds diagnostics of a live parser and ends in null.
    // Their strings are static or live in the arena.
    linked(first, |d| unsafe { pm_diagnostic_next(d) }).map(|d| unsafe {
        Problem {
            kind: text(pm_diagnostic_type(d)),
            message: text(pm_diagnostic_message(d)),
            span: span(pm_diagnostic_location(d)),
        }
    })
}

fn linked<T>(first: *const T, next: fn(*const T) -> *const T) -> impl Iterator<Item = *const T> {
    std::iter::successors((!first.is_null()).then_some(first), move |&item| {
        let item = next(item);
        (!item.is_null()).then_some(item)
    })
}

/// # Safety
/// The pointer must be a C string that lives for `'p`.
unsafe fn text<'p>(raw: *const c_char) -> &'p str {
    // SAFETY: the caller's promise.
    unsafe { CStr::from_ptr(raw) }.to_str().unwrap_or("")
}

/// # Safety
/// The pointer, when `len` isn't 0, must hold `len` bytes that live for `'p`.
unsafe fn slice<'p>(start: *const u8, len: usize) -> &'p [u8] {
    if len == 0 {
        return &[];
    }
    // SAFETY: the caller's promise.
    unsafe { std::slice::from_raw_parts(start, len) }
}

/// Any Prism node.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub(in crate::tree) struct Syn<'p>(&'p pm_node_t);

impl Syn<'_> {
    pub(in crate::tree) fn span(self) -> Span {
        span(self.0.location)
    }
}

#[derive(Clone, Copy)]
pub(in crate::tree) struct List<'p>(&'p pm_node_list);

impl<'p> List<'p> {
    pub(in crate::tree) fn len(self) -> usize {
        self.0.size as usize
    }

    pub(in crate::tree) fn is_empty(self) -> bool {
        self.len() == 0
    }

    pub(in crate::tree) fn first(self) -> Option<Syn<'p>> {
        self.nodes().first().copied()
    }

    pub(in crate::tree) fn last(self) -> Option<Syn<'p>> {
        self.nodes().last().copied()
    }

    pub(in crate::tree) fn nodes(self) -> &'p [Syn<'p>] {
        if self.is_empty() {
            return &[];
        }
        // SAFETY: a list holds `len` pointers, none of them null, and a `Syn` is
        // such a pointer. The nodes live as long as the list.
        unsafe { std::slice::from_raw_parts(self.0.nodes.cast(), self.len()) }
    }

    pub(in crate::tree) fn iter(self) -> impl DoubleEndedIterator<Item = Syn<'p>> {
        self.nodes().iter().copied()
    }
}

#[derive(Clone, Copy)]
pub(in crate::tree) struct Digits<'p>(&'p pm_integer_t);

impl Digits<'_> {
    /// Its value when it fits, or `None`.
    pub(in crate::tree) fn small(self) -> Option<i64> {
        if self.0.length > 2 {
            return None;
        }
        // SAFETY: up to two words are stored inline, unused ones as 0.
        let [low, high] = unsafe { self.0.words.value };
        let value = i64::try_from(u64::from(high) << 32 | u64::from(low)).ok()?;
        Some(if self.0.negative { -value } else { value })
    }
}

/// # Safety
/// The pointer must be a node that lives for `'p`.
unsafe fn syn<'p>(raw: *const pm_node_t) -> Syn<'p> {
    // SAFETY: the caller's promise.
    Syn(unsafe { &*raw })
}

/// # Safety
/// The pointer must be null or a node that lives for `'p`.
unsafe fn opt<'p>(raw: *const pm_node_t) -> Option<Syn<'p>> {
    // SAFETY: the caller's promise.
    unsafe { raw.as_ref() }.map(Syn)
}

/// # Safety
/// The string must view bytes that live for `'p`.
unsafe fn bytes<'p>(raw: &pm_string_t) -> &'p [u8] {
    // SAFETY: the caller's promise.
    unsafe { slice(raw.source, raw.length) }
}

fn span(raw: pm_location_t) -> Span {
    Span::new(raw.start, raw.start + raw.length)
}

fn opt_span(raw: pm_location_t) -> Option<Span> {
    (raw.length > 0).then(|| span(raw))
}

fn opt_id(raw: u32) -> Option<u32> {
    (raw > 0).then_some(raw)
}

/// Makes one token of the text that `\` continues, for tokens in the order they were read.
///
/// rubocop-ast's `PrismLexer` looks for more text after such a token. If something else
/// comes, it loses both: `"a\` and `#{b}"` on two lines have no token for `a` or `#{`.
pub(in crate::tree) fn join_continued_text(source: &[u8], tokens: &mut Vec<Token>) {
    let text = |token: &Token| &source[token.span.start as usize..token.span.end as usize];
    let is_text = |token: &Token| token.kind == TokenKind::StringContent;
    if !tokens.iter().any(|t| is_text(t) && is_continued(text(t))) {
        return;
    }
    let raw = std::mem::take(tokens);
    // What opened each string that is still open. As in the Ruby, nothing closes `"a": 1`.
    let mut openers: Vec<&[u8]> = Vec::new();
    let mut index = 0;
    while let Some(&token) = raw.get(index) {
        index += 1;
        let next = raw.get(index);
        match token.kind {
            TokenKind::StringBegin => {
                let parts = string_parts(text(&token), &raw[index..], source);
                if parts == 0 {
                    openers.push(text(&token));
                } else {
                    tokens.extend_from_slice(&raw[index - 1..index + parts]);
                    index += parts;
                    continue;
                }
            }
            TokenKind::SymbolBegin => {
                let opens = next.is_none_or(|next| {
                    use TokenKind::{InterpolationBegin, StringContent, StringEnd};
                    matches!(next.kind, StringContent | InterpolationBegin | StringEnd)
                });
                if opens {
                    openers.push(text(&token));
                }
            }
            TokenKind::HeredocBegin
            | TokenKind::CommandBegin
            | TokenKind::RegexpBegin
            | TokenKind::PercentArrayBegin => openers.push(text(&token)),
            TokenKind::StringEnd | TokenKind::HeredocEnd | TokenKind::RegexpEnd => {
                openers.pop();
            }
            TokenKind::StringContent
                if is_continued(text(&token)) && openers.last().is_some_and(|o| continues(o)) =>
            {
                let mut joined = token;
                while let Some(more) = raw.get(index) {
                    index += 1;
                    if !is_text(more) {
                        break;
                    }
                    joined.span.end += more.span.len();
                    if !is_continued(text(more)) {
                        tokens.push(joined);
                        break;
                    }
                }
                continue;
            }
            _ => {}
        }
        tokens.push(token);
    }
}

/// How many more tokens belong to a string that is a single one in RuboCop.
fn string_parts(quote: &[u8], rest: &[Token], source: &[u8]) -> usize {
    let text = |token: &Token| &source[token.span.start as usize..token.span.end as usize];
    match rest {
        [end, ..] if end.kind == TokenKind::StringEnd && matches!(quote, b"'" | b"\"") => 1,
        [content, end, ..]
            if content.kind == TokenKind::StringContent && end.kind == TokenKind::StringEnd =>
        {
            let mut lines = text(content).split_inclusive(|&byte| byte == b'\n');
            let is_single = match quote {
                b"'" => !text(content).contains(&b'\n'),
                b"\"" => lines.all(|line| !line.ends_with(b"\n") || is_continued(line)),
                _ => false,
            };
            if is_single { 2 } else { 0 }
        }
        _ => 0,
    }
}

/// Whether this is one line whose newline a `\` takes away.
pub(in crate::tree) fn is_continued(line: &[u8]) -> bool {
    let Some((b'\n', code)) = line.split_last() else {
        return false;
    };
    let backslashes = code.iter().rev().take_while(|&&byte| byte == b'\\');
    backslashes.count() % 2 == 1 && !code.contains(&b'\n')
}

/// Whether a `\` at the end of a line means that in text opened like this.
fn continues(opener: &[u8]) -> bool {
    let literal: [&[u8]; 6] = [b"%q", b"%w", b"%i", b"%s", b"%W", b"%I"];
    !opener.ends_with(b"'") && !literal.iter().any(|literal| opener.starts_with(literal))
}

/// Takes the `+` off numbers, as `-` is. With Prism, RuboCop does so for integers only.
pub(in crate::tree) fn split_signs(source: &[u8], only_integers: bool, tokens: &mut Vec<Token>) {
    let has_sign = |token: &Token| {
        let text = &source[token.span.start as usize..token.span.end as usize];
        token.kind == TokenKind::Number
            && text.starts_with(b"+")
            && (!only_integers || is_integer(&text[1..]))
    };
    let mut from = 0;
    while let Some(at) = tokens[from..].iter().position(has_sign) {
        let at = from + at;
        let Span { start, end } = tokens[at].span;
        tokens[at].span = Span::new(start + 1, end);
        let sign = Token {
            span: Span::new(start, start + 1),
            kind: TokenKind::PrefixOperator,
        };
        tokens.insert(at, sign);
        from = at + 2;
    }
}

fn is_integer(number: &[u8]) -> bool {
    let has_base = number.len() > 1 && number[0] == b'0' && number[1].is_ascii_alphabetic();
    !number.ends_with(b"r")
        && !number.ends_with(b"i")
        && (has_base || !number.iter().any(|byte| b".eE".contains(byte)))
}

/// Joins `=begin` blocks into one comment, trims the newline some tokens end
/// with, and puts the tokens in source order.
pub(in crate::tree) fn tidy_tokens(source: &[u8], tokens: &mut Vec<Token>) {
    let mut kept: usize = 0;
    let mut block = false;
    let mut sorted = true;
    for i in 0..tokens.len() {
        let mut next = tokens[i];
        if block || matches!(next.kind, TokenKind::Comment | TokenKind::HeredocEnd) {
            let text = &source[next.span.start as usize..next.span.end as usize];
            if block {
                block = !text.starts_with(b"=end");
                tokens[kept - 1].span.end = next.span.end;
                continue;
            }
            block = next.kind == TokenKind::Comment && text.starts_with(b"=begin");
            if !block {
                let mut line = text.strip_suffix(b"\n").unwrap_or(text);
                if next.kind == TokenKind::Comment {
                    // The comment itself keeps it.
                    line = line.strip_suffix(b"\r").unwrap_or(line);
                }
                next.span.end = next.span.start + line.len() as u32;
            }
        }
        sorted &= kept == 0 || tokens[kept - 1].span.start <= next.span.start;
        tokens[kept] = next;
        kept += 1;
    }
    tokens.truncate(kept);
    if !sorted {
        tokens.sort_by_key(|token| token.span.start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(source: &str) -> Vec<(TokenKind, &str)> {
        let options = Options {
            version: "3.4",
            lock_encoding: true,
        };
        let mut tokens = Vec::new();
        drop(Parsed::new(source.as_bytes(), &options, Some(&mut tokens)));
        tidy_tokens(source.as_bytes(), &mut tokens);
        let text = |t: &Token| &source[t.span.start as usize..t.span.end as usize];
        tokens.iter().map(|t| (t.kind, text(t))).collect()
    }

    #[test]
    fn what_follows_continued_text_has_no_token() {
        let joined = |source: &str| {
            let options = Options {
                version: "3.4",
                lock_encoding: true,
            };
            let mut tokens = Vec::new();
            drop(Parsed::new(source.as_bytes(), &options, Some(&mut tokens)));
            join_continued_text(source.as_bytes(), &mut tokens);
            let text = |t: &Token| &source[t.span.start as usize..t.span.end as usize];
            tokens.iter().map(text).collect::<Vec<_>>().join("|")
        };
        assert_eq!(joined("\"a\\\n#{b}\""), "\"|b|}|\"");
        assert_eq!(joined("\"a\\\n\" + b"), "\"|a\\\n|\"|+|b");
        assert_eq!(joined("/a\\\n/ if b"), "/|if|b");
        assert_eq!(
            joined("'a\\\n' \"#{1}\\\\\n\""),
            "'|a\\\n|'|\"|#{|1|}|\\\\\n|\""
        );
        assert_eq!(joined("<<~A\n  a\\\n  b\nA\n"), "<<~A|  a\\\n  b\n|A\n|\n");
    }

    /// Guards the hand-written callback declaration and the token numbers.
    #[test]
    fn known_tokens() {
        use TokenKind::*;
        assert_eq!(
            lex("foo(a, 1) if x # c\n"),
            [
                (Identifier, "foo"),
                (LeftParen, "("),
                (Identifier, "a"),
                (Comma, ","),
                (Number, "1"),
                (RightParen, ")"),
                (ModifierKeyword, "if"),
                (Identifier, "x"),
                (Comment, "# c"),
                (Newline, "\n"),
            ]
        );
        assert_eq!(
            lex("{ 'a' => b[0] };%w[c  d]"),
            [
                (LeftHashBrace, "{"),
                (StringBegin, "'"),
                (StringContent, "a"),
                (StringEnd, "'"),
                (HashRocket, "=>"),
                (Identifier, "b"),
                (LeftIndexBracket, "["),
                (Number, "0"),
                (RightBracket, "]"),
                (RightBrace, "}"),
                (Semicolon, ";"),
                (PercentArrayBegin, "%w["),
                (StringContent, "c"),
                (WordSeparator, "  "),
                (StringContent, "d"),
                (StringEnd, "]"),
            ]
        );
    }

    #[test]
    fn heredoc_tokens_come_in_source_order() {
        use TokenKind::*;
        assert_eq!(
            lex("f(<<~A, 1)\n  hi\nA\n=begin\nx\n=end\n"),
            [
                (Identifier, "f"),
                (LeftParen, "("),
                (HeredocBegin, "<<~A"),
                (Comma, ","),
                (Number, "1"),
                (RightParen, ")"),
                (Newline, "\n"),
                (StringContent, "  hi\n"),
                (HeredocEnd, "A"),
                (Comment, "=begin\nx\n=end\n"),
            ]
        );
    }
}
