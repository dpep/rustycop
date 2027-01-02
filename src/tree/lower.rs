//! From Prism's tree to the parser gem's, in one preorder pass.
//!
//! Adapted from rubocop-ast's `prism_compiler.rb` (MIT, Copyright (c) Bozhidar
//! Batsov and contributors), which builds the tree RuboCop's own cops see.
//! `script/tree/compare.sh` checks the two against each other.
//!
//! A node's record comes before its children's, so everything about it that
//! depends on a child is either decided up front or patched when it closes.

use super::prism::{self, Any, List, Parsed, Syn};
use super::strings::split_lines;
use super::{
    Kind, MAX_DEPTH, NAMED, NO_SPAN, NONE, Number, ParseError, Part, PartRec, Rec, RubyVersion,
    Text, Tree,
};
use crate::source::{Source, Span};

/// The flag of a `&.` call, and of a `...` range.
const SAFE_NAVIGATION: u16 = 4;
const EXCLUDE_END: u16 = 4;

/// Names that have no Prism constant where we need them.
const FIXED: [&str; 6] = ["lambda", "[]", "[]=", "it", "Encoding", "UTF_8"];
const LAMBDA: usize = 0;
const INDEX: usize = 1;
const INDEX_ASSIGN: usize = 2;
const IT: usize = 3;
const ENCODING: usize = 4;
const UTF_8: usize = 5;

type Id = u32;

/// Returns what RuboCop's parser for this version reads differently, if anything.
pub(super) fn lower(
    parsed: &Parsed<'_>,
    source: &Source,
    version: RubyVersion,
    tree: &mut Tree,
) -> Result<Option<&'static str>, ParseError> {
    let mut lower = Lower::new(parsed, source, version, tree);
    lower.opt(Some(parsed.root().statements().into()));
    lower.tree.part_starts.push(lower.tree.parts.len() as u32);
    if version.is_before_prism() && has_bare_backslash(lower.source) {
        lower.since(PRISM, BARE_BACKSLASH);
    }
    if version.is_before_prism() && has_comment_in_name(lower.source) {
        lower.since(PRISM, "a `=begin` comment before a method's name");
    }
    if version.is_before_prism() && has_code_at_comment_end(lower.source) {
        lower.since(PRISM, "code right after the `=end` of a comment");
    }
    if lower.too_deep {
        return Err(ParseError::TooDeep);
    }
    Ok(lower.differs)
}

struct Lower<'t> {
    path: &'t str,
    source: &'t [u8],
    version: RubyVersion,
    /// Why RuboCop's tree isn't this one. Below Ruby 3.3 it uses the parser gem, and here
    /// that reads the file differently, or rejects it.
    differs: Option<&'static str>,
    tree: &'t mut Tree,
    parent: Id,
    /// Where the last statement ends, without the text of its heredocs.
    code_end: u32,
    depth: u32,
    too_deep: bool,
    fixed: u32,
    /// The constants that are operators, when the file uses them.
    not: u32,
    matches: u32,
    index: u32,
    index_assign: u32,
    /// The constant `it` if there is one, so that equal names have one index.
    it: u32,
    /// The method has an anonymous `*` or `**` to pass on.
    forwards_rest: bool,
    forwards_keywords: bool,
    /// Inside `def f((a, *b))`.
    in_destructure: bool,
    in_pattern: bool,
}

/// The direct children emitted so far.
#[derive(Clone, Copy, Default)]
struct Run {
    first: Option<Id>,
    last: Option<Id>,
}

impl Run {
    fn push(&mut self, id: Id) {
        self.first.get_or_insert(id);
        self.last = Some(id);
    }

    fn is_one(self) -> bool {
        self.first.is_some() && self.first == self.last
    }
}

#[derive(Clone, Copy)]
enum Target<'p> {
    Variable(Kind, u32, Span),
    Constant(u32, Span),
    Path(prism::ConstantPath<'p>),
    Call {
        kind: Kind,
        receiver: Option<Syn<'p>>,
        dot: Option<Span>,
        selector: Option<Span>,
        name: u32,
    },
    Index {
        receiver: Option<Syn<'p>>,
        brackets: Span,
        arguments: Option<prism::Arguments<'p>>,
        block: Option<prism::BlockArgument<'p>>,
    },
}

#[derive(Clone, Copy)]
enum Assign {
    And,
    Or,
    /// The operator's name.
    With(u32),
}

fn call_kind(flags: u16) -> Kind {
    if flags & SAFE_NAVIGATION == 0 {
        Kind::Send
    } else {
        Kind::Csend
    }
}

fn is_heredoc(opening: &[u8]) -> bool {
    opening.starts_with(b"<<")
}

fn list<'p>(arguments: Option<prism::Arguments<'p>>) -> impl DoubleEndedIterator<Item = Syn<'p>> {
    let nodes = arguments.map_or(&[][..], |a| a.arguments().nodes());
    nodes.iter().copied()
}

fn is_implicit_rest(node: Syn<'_>) -> bool {
    matches!(node.any(), Any::ImplicitRest(_))
}

/// The statements that become children of the parentheses or `begin` around
/// them, instead of a `begin` of their own.
fn several(body: Syn<'_>) -> Option<List<'_>> {
    match body.any() {
        Any::Statements(s) if s.body().len() > 1 => Some(s.body()),
        _ => None,
    }
}

/// The first target version for which RuboCop uses Prism.
const PRISM: RubyVersion = RubyVersion(3, 3);

/// A difference only in where a node starts.
pub(super) const INDENTED_RANGE: &str = "a beginless range at the start of a statement";
/// A difference only in where a token is.
pub(super) const BARE_BACKSLASH: &str = "a line with only a backslash";

/// `\é`, where the parser gem keeps the backslash.
fn has_escape_beyond_ascii(regexp: &[u8]) -> bool {
    let mut bytes = regexp.iter();
    while bytes.any(|&byte| byte == b'\\') {
        if bytes.next().is_some_and(|byte| !byte.is_ascii()) {
            return true;
        }
    }
    false
}

/// The regexp's text with the backslashes of its `\é`. All else beyond ASCII is in both.
fn with_escapes(text: &[u8], code: &[u8]) -> Vec<u8> {
    let starts_character = |byte: u8| byte >= 0xc0;
    let mut is_escaped = false;
    let mut escapes = code.iter().filter_map(|&byte| {
        let was_escaped = is_escaped;
        is_escaped = byte == b'\\' && !was_escaped;
        starts_character(byte).then_some(was_escaped)
    });
    let mut kept = Vec::with_capacity(code.len());
    for &byte in text {
        if starts_character(byte) && escapes.next() == Some(true) {
            kept.push(b'\\');
        }
        kept.push(byte);
    }
    kept
}

/// Whether the newline of the statement above is a token on a line with only a backslash.
/// `last_token_start` knows it between code and a comment.
fn has_bare_backslash(source: &[u8]) -> bool {
    memchr::memmem::find_iter(source, b"\\\n").any(|at| {
        let mut lines = source[..at].rsplit(|&byte| byte == b'\n');
        let line = lines.next().unwrap_or_default();
        let above = lines.next().unwrap_or_default();
        let below = source[at + 2..].split(|&byte| byte == b'\n').next();
        let below = below.unwrap_or_default().trim_ascii_start();
        let is_known = below.starts_with(b"#") && !above.trim_ascii_start().starts_with(b"#");
        line.trim_ascii().is_empty() && !above.ends_with(b"\\") && !is_known
    })
}

/// `=end=begin`, which ends a comment for the parser gem alone.
fn has_code_at_comment_end(source: &[u8]) -> bool {
    let mut ends = memchr::memmem::find_iter(source, b"\n=end");
    ends.any(|at| {
        let next = source.get(at + 5);
        next.is_some_and(|byte| !byte.is_ascii_whitespace())
    })
}

/// Whether there may be a `=begin` comment where the parser gem only expects a name, or
/// after a continued line: it has a syntax error there.
fn has_comment_in_name(source: &[u8]) -> bool {
    memchr::memmem::find_iter(source, b"\n=begin").any(|at| {
        let mut before = source[..at].trim_ascii_end();
        let line = loop {
            let start = memchr::memrchr(b'\n', before).map_or(0, |at| at + 1);
            match memchr::memchr(b'#', &before[start..]) {
                Some(comment) => before = before[..start + comment].trim_ascii_end(),
                None => break &before[start..],
            }
        };
        let word = line.rsplit(|byte| !byte.is_ascii_alphabetic()).next();
        let has = |keyword| memchr::memmem::find(line, keyword).is_some();
        matches!(word, Some(b"def" | b"alias" | b"undef"))
            || line.ends_with(b"\\")
            || line.ends_with(b"::")
            || line.ends_with(b".") && !line.ends_with(b"..")
            || line.ends_with(b",") && has(b"undef")
            || has(b"alias ") && line.trim_ascii().split(|&byte| byte == b' ').count() == 2
    })
}

/// Ends in what may be a call, for the parser gem to look for its arguments on the next
/// line. The `i` of `/a/i` counts too.
fn ends_in_name(code: &[u8]) -> bool {
    let code = code.trim_ascii_end();
    let is_word = |byte: &u8| byte.is_ascii_alphanumeric() || b"_?!".contains(byte) || *byte > 127;
    let start = code.iter().rposition(|byte| !is_word(byte));
    let (before, word) = code.split_at(start.map_or(0, |at| at + 1));
    let is_name = word
        .first()
        .is_some_and(|first| !first.is_ascii_digit() && !b"?!".contains(first));
    let is_method = before.ends_with(b".") || before.ends_with(b"::");
    let is_other = before.ends_with(b"@") || before.ends_with(b"$") || before.ends_with(b":");
    let is_value = matches!(
        word,
        b"nil" | b"self" | b"true" | b"false" | b"__FILE__" | b"__LINE__" | b"__ENCODING__"
    );
    is_name && (is_method || !is_other && !is_value)
}

/// `- 1`, which the parser gem takes for a literal.
fn is_signed_number(call: prism::Call<'_>, source: &[u8]) -> bool {
    // Binary operators are after their receiver.
    let (Some(sign), Some(on)) = (call.message_loc(), call.receiver()) else {
        return false;
    };
    let number = on.span().start;
    sign.end < number
        && matches!(&source[sign.start as usize..sign.end as usize], b"-" | b"+")
        && source[number as usize].is_ascii_digit()
}

/// `- # a` with a number or name on the next line: the parser gem has the comment twice.
fn has_comment_after_sign(call: prism::Call<'_>, source: &[u8]) -> bool {
    let (Some(sign), Some(on)) = (call.message_loc(), call.receiver()) else {
        return false;
    };
    let (sign, number) = (sign.end as usize, on.span().start as usize);
    sign < number
        && matches!(source[sign - 1], b'-' | b'+')
        && source[sign..number].trim_ascii_start().starts_with(b"#")
}

/// Whether what follows `a..` would take it as an operand, which the parser gem doesn't allow.
fn is_operand(after: &[u8]) -> bool {
    let after = after.trim_ascii_start();
    let operators: [&[u8]; 9] = [b"&&", b"||", b"==", b"!=", b"=~", b"!~", b"<=", b">", b"^"];
    operators.iter().any(|operator| after.starts_with(operator))
}

/// `nil!=a`, where the parser gem takes `nil` for a method.
fn follows_keyword(call: prism::Call<'_>, source: &[u8]) -> bool {
    let Some(operator) = call.message_loc() else {
        return false;
    };
    let (before, after) = source.split_at(operator.start as usize);
    if !after.starts_with(b"!=") {
        return false;
    }
    let start = before
        .iter()
        .rposition(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_');
    let (before, word) = before.split_at(start.map_or(0, |at| at + 1));
    let is_keyword = matches!(
        word,
        b"nil"
            | b"self"
            | b"true"
            | b"false"
            | b"__FILE__"
            | b"__LINE__"
            | b"__ENCODING__"
            | b"end"
            | b"yield"
            | b"super"
    );
    let is_name = [&b"."[..], b"@", b"$"]
        .iter()
        .any(|it| before.ends_with(it));
    !is_name && (is_keyword || word.first().is_some_and(u8::is_ascii_uppercase))
}

/// `a (b; c)`: the parser gem takes one statement there, without a `;` or an empty line after it.
fn has_statements_as_argument(parentheses: prism::Parentheses<'_>, source: &[u8]) -> bool {
    let (begin, end) = (parentheses.opening_loc(), parentheses.closing_loc());
    let has_semicolon = |from: u32, to: u32| source[from as usize..to as usize].contains(&b';');
    let has_several = match parentheses.body().map(Syn::any) {
        Some(Any::Statements(inside)) => {
            let at = inside.span();
            inside.body().len() > 1
                || has_semicolon(begin.end, at.start)
                || has_semicolon(at.end, end.start)
                || memchr::memmem::find(&source[at.end as usize..end.start as usize], b"\n\n")
                    .is_some()
        }
        _ => has_semicolon(begin.end, end.start),
    };
    has_several && follows_method_name(&source[..begin.start as usize])
}

/// `$&` or `$1`, which the parser gem doesn't take for the name of a variable.
fn is_part_of_match(name: &[u8]) -> bool {
    matches!(name, [b'$', b'&' | b'`' | b'\'' | b'+' | b'1'..=b'9', ..])
}

/// `a (b` with `)` below, which the parser gem takes for an argument that no `{` can follow.
fn has_newline_before_parenthesis(call: prism::Call<'_>, source: &[u8]) -> bool {
    let only = call.arguments().and_then(|it| it.arguments().first());
    let Some(Any::Parentheses(parentheses)) = only.map(Syn::any) else {
        return false;
    };
    let Some(body) = parentheses.body().filter(|_| call.opening_loc().is_none()) else {
        return false;
    };
    let end = parentheses.closing_loc().start;
    source[body.span().end as usize..end as usize].contains(&b'\n')
}

/// Whether code ends with a name that can have arguments, and a space.
fn follows_method_name(code: &[u8]) -> bool {
    let mut before = code;
    while let Some(rest) = before
        .strip_suffix(b" ")
        .or_else(|| before.strip_suffix(b"\t"))
        .or_else(|| before.strip_suffix(b"\\\n"))
    {
        before = rest;
    }
    if before.len() == code.len() {
        return false;
    }
    let is_operator = |byte: &u8| b"=~<>!+-*/%&|^[]`".contains(byte);
    if let Some(start) = before.iter().rposition(|byte| !is_operator(byte)) {
        let (before, operator) = before.split_at(start + 1);
        let before = before.trim_ascii_end();
        let is_after_dot = before.ends_with(b".") && !before.ends_with(b"..");
        if !operator.is_empty() && (is_after_dot || before.ends_with(b"::")) {
            return true;
        }
    }
    let has_mark = matches!(before, [.., b'!' | b'?']);
    let before = &before[..before.len() - usize::from(has_mark)];
    let is_in_name = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_' || !byte.is_ascii();
    let start = before.iter().rposition(|byte| !is_in_name(byte));
    let (before, name) = before.split_at(start.map_or(0, |at| at + 1));
    let is_keyword = |word: &&[u8]| KEYWORDS_BEFORE_A_VALUE.contains(word);
    name.first().is_some_and(|first| !first.is_ascii_digit())
        && (has_mark || before.trim_ascii_end().ends_with(b".") || !is_keyword(&name))
}

/// The keywords after which `(` starts a value, as it does after an operator.
const KEYWORDS_BEFORE_A_VALUE: [&[u8]; 20] = [
    b"and", b"begin", b"break", b"case", b"do", b"else", b"elsif", b"ensure", b"if", b"in",
    b"next", b"or", b"rescue", b"return", b"then", b"unless", b"until", b"when", b"while",
    b"class",
];

/// The first Ruby where this can follow `def a =`, if it isn't the one that began with those.
fn first_as_endless_body(body: Syn<'_>, source: &[u8]) -> Option<RubyVersion> {
    let is_command = match body.any() {
        Any::Statements(inside) => {
            return first_as_endless_body(inside.body().first()?, source);
        }
        Any::RescueModifier(rescue) => {
            return first_as_endless_body(rescue.expression(), source);
        }
        Any::Call(call) => {
            let (name, after) = source.split_at(call.message_loc()?.end as usize);
            let name = &name[call.message_loc()?.start as usize..];
            if name == b"not" && call.receiver().is_some() && call.call_operator_loc().is_none() {
                return (!after.starts_with(b"(")).then_some(PRISM);
            }
            let first = *name.first()?;
            (first.is_ascii_alphabetic() || first >= 0x80 || first == b'_')
                && call.equal_loc().is_none()
                && call.opening_loc().is_none()
                && call.arguments().is_some()
        }
        Any::Super(call) => call.lparen_loc().is_none() && call.arguments().is_some(),
        Any::Yield(call) => call.lparen_loc().is_none() && call.arguments().is_some(),
        Any::Return(jump) => jump.arguments().is_some(),
        Any::Break(jump) => jump.arguments().is_some(),
        Any::Next(jump) => jump.arguments().is_some(),
        _ => false,
    };
    is_command.then_some(RubyVersion(3, 1))
}

/// What the outer parentheses of `((a, b)) = c` have in them.
fn only_targets<'p>(
    lefts: List<'p>,
    rest: Option<Syn<'p>>,
    rights: List<'p>,
) -> Option<prism::MultiTarget<'p>> {
    match lefts.first().map(Syn::any) {
        Some(Any::MultiTarget(only)) if lefts.len() == 1 && rights.is_empty() && rest.is_none() => {
            Some(only)
        }
        _ => None,
    }
}

/// Perhaps a literal's text starts after it.
fn ends_in_delimiter(code: &[u8]) -> bool {
    let last = code.last();
    last.is_some_and(|last| last.is_ascii_punctuation() || *last == b'\n')
}

fn starts_with_capital(name: &[u8]) -> bool {
    let first = std::str::from_utf8(name)
        .ok()
        .and_then(|n| n.chars().next());
    first.is_some_and(|first| !first.is_ascii() && first.is_uppercase())
}

impl<'t> Lower<'t> {
    fn new(
        parsed: &Parsed<'_>,
        source: &'t Source,
        version: RubyVersion,
        tree: &'t mut Tree,
    ) -> Self {
        let count = parsed.constant_count();
        let mut lower = Self {
            path: source.path(),
            source: source.text().as_bytes(),
            version,
            differs: None,
            tree,
            code_end: parsed.root().statements().span().end,
            parent: NONE,
            depth: 0,
            too_deep: false,
            fixed: count,
            not: NONE,
            matches: NONE,
            index: NONE,
            index_assign: NONE,
            it: count + IT as u32,
            forwards_rest: false,
            forwards_keywords: false,
            in_destructure: false,
            in_pattern: false,
        };
        for id in 1..=count {
            let name = parsed.constant(id);
            let text = lower.text(name);
            if !name.is_ascii() && starts_with_capital(name) {
                lower.since(PRISM, "a constant that starts with a letter outside ASCII");
            }
            match name {
                b"!" => lower.not = text,
                b"=~" => lower.matches = text,
                b"[]" => lower.index = text,
                b"[]=" => lower.index_assign = text,
                b"it" => lower.it = text,
                _ => {}
            }
        }
        for name in FIXED {
            lower.text(name.as_bytes());
        }
        lower.tree.name_count = lower.tree.texts.len() as u32;
        lower
    }

    /// The parser gem counts the indentation as part of an operator that starts a
    /// statement, if the code before it ends with a newline that it has a token for.
    fn starts_indented_statement(&self, operator: Span) -> bool {
        let before = self.slice(Span::new(0, operator.start));
        let code = before.trim_ascii_end();
        let mut lines = before[code.len()..].split(|&byte| byte == b'\n').skip(1);
        let Some(indentation) = lines.next() else {
            return false;
        };
        let (begins_line, is_indented) = (lines.next().is_none(), !indentation.is_empty());
        let word = code.rsplit(|byte| !byte.is_ascii_alphabetic()).next();
        let opens_body = code.last().is_none_or(|last| b",;{([|=&".contains(last))
            || word.is_some_and(|word| {
                let words: [&[u8]; 6] = [b"do", b"else", b"begin", b"then", b"rescue", b"ensure"];
                words.contains(&word)
            });
        begins_line && is_indented && !opens_body
    }

    /// Leaves the file to RuboCop when its target is an older Ruby than this.
    fn since(&mut self, version: RubyVersion, what: &'static str) {
        if self.version < version {
            self.differs.get_or_insert(what);
        }
    }

    fn statements_as_argument(&mut self, parentheses: prism::Parentheses<'_>) {
        if self.version.is_before_prism() && has_statements_as_argument(parentheses, self.source) {
            let what = "several statements in the parentheses of an argument";
            self.since(PRISM, what);
        }
    }

    /// `a && return && b`, where the parser gem reads `&b` as an argument of `return`.
    fn operand_after_jump(&mut self, mut left: Syn<'_>, operator: Span) {
        if !matches!(self.slice(operator), b"&&" | b"||") {
            return;
        }
        loop {
            left = match left.any() {
                Any::And(n) => n.right(),
                Any::Or(n) => n.right(),
                Any::Return(_) | Any::Break(_) | Any::Next(_) => break,
                _ => return,
            };
        }
        self.since(PRISM, "an operator after `return`, `break` or `next`");
    }

    /// `a in b, c`
    fn pattern_without_brackets(&mut self, pattern: Syn<'_>) {
        let has_brackets = match pattern.any() {
            Any::ArrayPattern(n) => n.opening_loc().is_some(),
            Any::FindPattern(n) => n.opening_loc().is_some(),
            Any::HashPattern(n) => n.opening_loc().is_some(),
            _ => true,
        };
        if !has_brackets {
            self.since(RubyVersion(3, 1), "several patterns without brackets");
        }
    }

    // --- records ---

    fn open(&mut self, kind: Kind, data: u32) -> Id {
        let id = self.tree.nodes.len() as Id;
        self.tree.nodes.push(Rec {
            start: 0,
            end: 0,
            parent: self.parent,
            next: 0,
            data,
            kind,
            flags: 0,
        });
        self.tree.part_starts.push(self.tree.parts.len() as u32);
        self.parent = id;
        id
    }

    /// Only for the node opened last: its parts sit next to each other.
    fn part(&mut self, part: Part, span: impl Into<Option<Span>>) {
        if let Some(span) = span.into() {
            self.tree.parts.push(PartRec { part, span });
        }
    }

    fn close(&mut self, id: Id, span: Span) -> Id {
        let next = self.tree.nodes.len() as u32;
        let rec = &mut self.tree.nodes[id as usize];
        debug_assert_eq!(self.parent, id);
        rec.start = span.start;
        rec.end = span.end;
        rec.next = next;
        self.parent = rec.parent;
        id
    }

    fn leaf(&mut self, kind: Kind, data: u32, span: Span) -> Id {
        let id = self.open(kind, data);
        self.close(id, span)
    }

    /// A leaf whose name is all of it.
    fn variable(&mut self, kind: Kind, name: u32, span: Span) -> Id {
        let id = self.open(kind, name);
        self.part(Part::Name, span);
        self.close(id, span)
    }

    fn flag(&mut self, id: Id, flag: u8) {
        self.tree.nodes[id as usize].flags |= flag;
    }

    fn span(&self, id: Id) -> Span {
        let rec = &self.tree.nodes[id as usize];
        Span::new(rec.start, rec.end)
    }

    fn end_of(&self, id: Option<Id>) -> Option<Span> {
        id.map(|id| self.span(id))
    }

    fn join(&self, left: Id, right: Id) -> Span {
        self.span(left).join(self.span(right))
    }

    /// From delimiter to delimiter, or else over the children.
    fn around(&self, begin: Option<Span>, run: Run, end: Option<Span>) -> Option<Span> {
        match (begin, end, run.first, run.last) {
            (Some(begin), Some(end), ..) => Some(begin.join(end)),
            (_, _, Some(first), Some(last)) => Some(self.join(first, last)),
            _ => begin.or(end),
        }
    }

    // --- text ---

    fn text(&mut self, bytes: &[u8]) -> u32 {
        let index = self.tree.texts.len() as u32;
        let offset = (bytes.as_ptr() as usize).wrapping_sub(self.source.as_ptr() as usize);
        let text = if offset < self.source.len() && bytes.len() <= self.source.len() - offset {
            Text::Source(Span::new(offset as u32, (offset + bytes.len()) as u32))
        } else if let Ok(text) = std::str::from_utf8(bytes) {
            let start = self.tree.strings.len() as u32;
            self.tree.strings.push_str(text);
            Text::Made(Span::new(start, self.tree.strings.len() as u32))
        } else {
            let start = self.tree.bytes.len() as u32;
            self.tree.bytes.extend_from_slice(bytes);
            Text::Bytes(Span::new(start, self.tree.bytes.len() as u32))
        };
        self.tree.texts.push(text);
        index
    }

    /// A name spelled out in the source.
    fn text_at(&mut self, span: Span) -> u32 {
        self.tree.texts.push(Text::Source(span));
        self.tree.texts.len() as u32 - 1
    }

    fn name(&self, constant: u32) -> u32 {
        constant - 1
    }

    /// The name that a target or parameter gives a local variable.
    fn variable_name(&mut self, node: Syn<'_>) -> u32 {
        match node.any() {
            Any::LocalVariableTarget(n) => self.name(n.name()),
            Any::RequiredParameter(n) => self.name(n.name()),
            _ => self.text_at(node.span()),
        }
    }

    fn fixed(&self, name: usize) -> u32 {
        self.fixed + name as u32
    }

    fn slice(&self, span: Span) -> &'t [u8] {
        &self.source[span.start as usize..span.end as usize]
    }

    fn opening(&self, span: Option<Span>) -> &'t [u8] {
        span.map_or(b"", |span| self.slice(span))
    }

    fn has_newline(&self, span: Span) -> bool {
        memchr::memchr(b'\n', self.slice(span)).is_some()
    }

    /// The `;` that stands in for `then` or `do`, when it comes next. For the parser gem
    /// a newline before it does so already, and has no place.
    fn semicolon(&self, from: u32, to: Option<u32>) -> Option<Span> {
        let to = to.unwrap_or(self.source.len() as u32).max(from);
        let gap = self.slice(Span::new(from, to));
        let newline_ends = self.version.is_before_prism();
        let space = |b: &u8| match b {
            b'\n' => !newline_ends,
            _ => b.is_ascii_whitespace() || *b == 0x0b,
        };
        let mut at = gap.iter().position(|b| !space(b))?;
        while newline_ends && gap[at..].starts_with(b"\\\n") {
            at += 2;
            at += gap[at..].iter().position(|b| !space(b))?;
        }
        (gap[at] == b';').then(|| Span::new(from + at as u32, from + at as u32 + 1))
    }

    // --- dispatch ---

    fn opt(&mut self, node: Option<Syn<'_>>) -> Option<Id> {
        let node = node?;
        if let Any::Statements(s) = node.any() {
            return self.statements(s);
        }
        if let Any::Begin(begin) = node.any()
            && begin.begin_keyword_loc().is_none()
        {
            return self.begin_body(begin);
        }
        Some(self.node(node))
    }

    fn all<'p>(&mut self, nodes: impl Iterator<Item = Syn<'p>>) -> Run {
        let mut run = Run::default();
        for node in nodes {
            run.push(self.node(node));
        }
        run
    }

    fn statements(&mut self, node: prism::Statements<'_>) -> Option<Id> {
        let body = node.body();
        if body.len() == 1 {
            return Some(self.node(body.first()?));
        }
        if body.is_empty() {
            return None;
        }
        let id = self.open(Kind::Begin, 0);
        let run = self.all(body.iter());
        Some(self.close_around(id, None, run, None))
    }

    fn close_around(&mut self, id: Id, begin: Option<Span>, run: Run, end: Option<Span>) -> Id {
        match self.around(begin, run, end) {
            Some(span) => self.close(id, span),
            None => self.close_nowhere(id, Span::new(0, 0)),
        }
    }

    /// RuboCop gives this node no range. Ours is empty, at the closest place.
    fn close_nowhere(&mut self, id: Id, near: Span) -> Id {
        self.flag(id, NO_SPAN);
        self.close(id, near.at_end())
    }

    fn node(&mut self, node: Syn<'_>) -> Id {
        if self.depth == MAX_DEPTH {
            self.too_deep = true;
        }
        if self.too_deep {
            return self.leaf(Kind::Nil, 0, node.span());
        }
        self.depth += 1;
        let id = self.any(node);
        self.depth -= 1;
        id
    }

    fn any(&mut self, node: Syn<'_>) -> Id {
        macro_rules! write {
            ($kind:ident, $n:ident) => {
                self.variable_write(
                    Kind::$kind,
                    $n.name(),
                    $n.name_loc(),
                    $n.operator_loc(),
                    $n.value(),
                )
            };
        }
        macro_rules! op_write {
            ($kind:ident, $n:ident) => {{
                let target = Target::Variable(Kind::$kind, $n.name(), $n.name_loc());
                let with = Assign::With($n.binary_operator());
                self.op_assign(target, with, $n.binary_operator_loc(), $n.value())
            }};
            ($kind:ident, $assign:ident, $n:ident) => {{
                let target = Target::Variable(Kind::$kind, $n.name(), $n.name_loc());
                self.op_assign(target, Assign::$assign, $n.operator_loc(), $n.value())
            }};
        }
        macro_rules! call {
            ($n:ident) => {
                Target::Call {
                    kind: call_kind($n.flags()),
                    receiver: $n.receiver(),
                    dot: $n.call_operator_loc(),
                    selector: $n.message_loc(),
                    name: $n.read_name(),
                }
            };
        }
        macro_rules! index {
            ($n:ident) => {
                Target::Index {
                    receiver: $n.receiver(),
                    brackets: $n.opening_loc().join($n.closing_loc()),
                    arguments: $n.arguments(),
                    block: $n.block(),
                }
            };
        }
        let at = node.span();
        match node.any() {
            Any::AliasGlobalVariable(n) => {
                if is_part_of_match(self.slice(n.new_name().span())) {
                    self.since(PRISM, "an alias named like a part of the last match");
                }
                self.alias(n.keyword_loc(), n.new_name(), n.old_name())
            }
            Any::AliasMethod(n) => self.alias(n.keyword_loc(), n.new_name(), n.old_name()),
            Any::AlternationPattern(n) => {
                self.binary(Kind::MatchAlt, n.left(), n.operator_loc(), n.right())
            }
            Any::And(n) => self.binary(Kind::And, n.left(), n.operator_loc(), n.right()),
            Any::Or(n) => self.binary(Kind::Or, n.left(), n.operator_loc(), n.right()),
            Any::CapturePattern(n) => self.binary(
                Kind::MatchAs,
                n.value(),
                n.operator_loc(),
                n.target().into(),
            ),
            Any::Array(n) => self.array(n),
            Any::ArrayPattern(n) => self.array_pattern(n),
            Any::Assoc(n) => self.assoc(n),
            Any::AssocSplat(n) => self.assoc_splat(n),
            Any::BackReferenceRead(_) => {
                let name = self.text_at(at);
                self.leaf(Kind::BackRef, name, at)
            }
            Any::Begin(n) => self.kwbegin(n),
            Any::BlockArgument(n) => {
                if n.expression().is_none() {
                    self.since(RubyVersion(3, 1), "an anonymous block argument");
                }
                self.prefixed(Kind::BlockPass, n.operator_loc(), n.expression())
            }
            Any::BlockLocalVariable(n) => self.variable(Kind::Shadowarg, self.name(n.name()), at),
            Any::BlockParameter(n) => {
                if n.name_loc().is_none() {
                    self.since(RubyVersion(3, 1), "an anonymous block parameter");
                }
                self.prefixed_name(
                    Kind::Blockarg,
                    n.operator_loc(),
                    n.name().map(|name| self.name(name)),
                    n.name_loc(),
                )
            }
            Any::Break(n) => self.jump(Kind::Break, n.keyword_loc(), n.arguments()),
            Any::Next(n) => self.jump(Kind::Next, n.keyword_loc(), n.arguments()),
            Any::Return(n) => self.jump(Kind::Return, n.keyword_loc(), n.arguments()),
            Any::Redo(_) => self.jump(Kind::Redo, at, None),
            Any::Retry(_) => self.jump(Kind::Retry, at, None),
            Any::Call(n) => self.call(n),
            Any::CallOperatorWrite(n) => self.op_assign(
                call!(n),
                Assign::With(n.binary_operator()),
                n.binary_operator_loc(),
                n.value(),
            ),
            Any::CallAndWrite(n) => {
                self.op_assign(call!(n), Assign::And, n.operator_loc(), n.value())
            }
            Any::CallOrWrite(n) => {
                self.op_assign(call!(n), Assign::Or, n.operator_loc(), n.value())
            }
            Any::CallTarget(n) => self.target(Target::Call {
                kind: call_kind(n.flags()),
                receiver: Some(n.receiver()),
                dot: Some(n.call_operator_loc()),
                selector: Some(n.message_loc()),
                name: n.name(),
            }),
            Any::IndexOperatorWrite(n) => self.op_assign(
                index!(n),
                Assign::With(n.binary_operator()),
                n.binary_operator_loc(),
                n.value(),
            ),
            Any::IndexAndWrite(n) => {
                self.op_assign(index!(n), Assign::And, n.operator_loc(), n.value())
            }
            Any::IndexOrWrite(n) => {
                self.op_assign(index!(n), Assign::Or, n.operator_loc(), n.value())
            }
            Any::IndexTarget(n) => {
                let brackets = n.opening_loc().join(n.closing_loc());
                let name = self.fixed(INDEX_ASSIGN);
                let id = self.open(Kind::Send, name);
                self.part(Part::Selector, brackets);
                let receiver = self.child(id, 0, Some(n.receiver()));
                self.all(list(n.arguments()));
                let span = self.end_of(receiver).unwrap_or(brackets).join(brackets);
                self.close(id, span)
            }
            Any::Case(n) => self.case(
                Kind::Case,
                n.case_keyword_loc(),
                n.predicate(),
                n.conditions(),
                n.else_clause(),
                n.end_keyword_loc(),
            ),
            Any::CaseMatch(n) => {
                self.since(RubyVersion(2, 7), "pattern matching");
                self.case(
                    Kind::CaseMatch,
                    n.case_keyword_loc(),
                    n.predicate(),
                    n.conditions(),
                    n.else_clause(),
                    n.end_keyword_loc(),
                )
            }
            Any::Class(n) => {
                let mut after =
                    self.source[n.class_keyword_loc().end as usize..].trim_ascii_start();
                while let Some(rest) = after.strip_prefix(b"\\\n") {
                    after = rest.trim_ascii_start();
                }
                if after.starts_with(b"#") {
                    self.since(PRISM, "a comment right after `class`, whose token is first");
                }
                let id = self.open(Kind::Class, 0);
                self.part(Part::Keyword, n.class_keyword_loc());
                self.part(Part::Operator, n.inheritance_operator_loc());
                self.part(Part::Name, n.constant_path().span());
                self.part(Part::End, n.end_keyword_loc());
                self.node(n.constant_path());
                self.child(id, 0, n.superclass());
                self.scope_body(id, 1, n.body());
                self.close(id, n.class_keyword_loc().join(n.end_keyword_loc()))
            }
            Any::Module(n) => {
                let id = self.open(Kind::Module, 0);
                self.part(Part::Keyword, n.module_keyword_loc());
                self.part(Part::Name, n.constant_path().span());
                self.part(Part::End, n.end_keyword_loc());
                self.node(n.constant_path());
                self.scope_body(id, 0, n.body());
                self.close(id, n.module_keyword_loc().join(n.end_keyword_loc()))
            }
            Any::SingletonClass(n) => {
                let id = self.open(Kind::Sclass, 0);
                self.part(Part::Keyword, n.class_keyword_loc());
                self.part(Part::Operator, n.operator_loc());
                self.part(Part::End, n.end_keyword_loc());
                self.node(n.expression());
                self.scope_body(id, 0, n.body());
                self.close(id, n.class_keyword_loc().join(n.end_keyword_loc()))
            }
            Any::ClassVariableRead(n) => self.variable(Kind::Cvar, self.name(n.name()), at),
            Any::InstanceVariableRead(n) => self.variable(Kind::Ivar, self.name(n.name()), at),
            Any::GlobalVariableRead(n) => self.variable(Kind::Gvar, self.name(n.name()), at),
            Any::LocalVariableRead(n) => self.variable(Kind::Lvar, self.name(n.name()), at),
            Any::ItLocalVariableRead(_) => self.variable(Kind::Lvar, self.it, at),
            Any::ClassVariableWrite(n) => write!(Cvasgn, n),
            Any::InstanceVariableWrite(n) => write!(Ivasgn, n),
            Any::GlobalVariableWrite(n) => write!(Gvasgn, n),
            Any::LocalVariableWrite(n) => write!(Lvasgn, n),
            Any::ConstantWrite(n) => write!(Casgn, n),
            Any::ClassVariableOperatorWrite(n) => op_write!(Cvasgn, n),
            Any::InstanceVariableOperatorWrite(n) => op_write!(Ivasgn, n),
            Any::GlobalVariableOperatorWrite(n) => op_write!(Gvasgn, n),
            Any::LocalVariableOperatorWrite(n) => op_write!(Lvasgn, n),
            Any::ClassVariableAndWrite(n) => op_write!(Cvasgn, And, n),
            Any::InstanceVariableAndWrite(n) => op_write!(Ivasgn, And, n),
            Any::GlobalVariableAndWrite(n) => op_write!(Gvasgn, And, n),
            Any::LocalVariableAndWrite(n) => op_write!(Lvasgn, And, n),
            Any::ClassVariableOrWrite(n) => op_write!(Cvasgn, Or, n),
            Any::InstanceVariableOrWrite(n) => op_write!(Ivasgn, Or, n),
            Any::GlobalVariableOrWrite(n) => op_write!(Gvasgn, Or, n),
            Any::LocalVariableOrWrite(n) => op_write!(Lvasgn, Or, n),
            Any::ClassVariableTarget(n) => self.variable(Kind::Cvasgn, self.name(n.name()), at),
            Any::InstanceVariableTarget(n) => self.variable(Kind::Ivasgn, self.name(n.name()), at),
            Any::GlobalVariableTarget(n) => self.variable(Kind::Gvasgn, self.name(n.name()), at),
            Any::LocalVariableTarget(n) => {
                let kind = if self.in_pattern {
                    Kind::MatchVar
                } else {
                    Kind::Lvasgn
                };
                self.variable(kind, self.name(n.name()), at)
            }
            Any::ConstantRead(n) => self.variable(Kind::Const, self.name(n.name()), at),
            Any::ConstantTarget(n) => self.target(Target::Constant(n.name(), at)),
            Any::ConstantOperatorWrite(n) => self.op_assign(
                Target::Constant(n.name(), n.name_loc()),
                Assign::With(n.binary_operator()),
                n.binary_operator_loc(),
                n.value(),
            ),
            Any::ConstantAndWrite(n) => self.op_assign(
                Target::Constant(n.name(), n.name_loc()),
                Assign::And,
                n.operator_loc(),
                n.value(),
            ),
            Any::ConstantOrWrite(n) => self.op_assign(
                Target::Constant(n.name(), n.name_loc()),
                Assign::Or,
                n.operator_loc(),
                n.value(),
            ),
            Any::ConstantPath(n) => self.constant_path(
                Kind::Const,
                n.parent(),
                n.delimiter_loc(),
                n.name(),
                n.name_loc(),
            ),
            Any::ConstantPathTarget(n) => self.constant_path(
                Kind::Casgn,
                n.parent(),
                n.delimiter_loc(),
                n.name(),
                n.name_loc(),
            ),
            Any::ConstantPathWrite(n) => self.constant_path_write(n),
            Any::ConstantPathOperatorWrite(n) => self.op_assign(
                Target::Path(n.target()),
                Assign::With(n.binary_operator()),
                n.binary_operator_loc(),
                n.value(),
            ),
            Any::ConstantPathAndWrite(n) => self.op_assign(
                Target::Path(n.target()),
                Assign::And,
                n.operator_loc(),
                n.value(),
            ),
            Any::ConstantPathOrWrite(n) => self.op_assign(
                Target::Path(n.target()),
                Assign::Or,
                n.operator_loc(),
                n.value(),
            ),
            Any::Def(n) => self.def(n),
            Any::Defined(n) => self.defined(n),
            Any::EmbeddedStatements(n) => {
                let before = self.slice(Span::new(0, n.opening_loc().start));
                if before.ends_with(b"\\\n") && self.version.is_before_prism() {
                    let text = before.trim_ascii_end().strip_suffix(b"\\");
                    // Text after this gets a token that starts before it.
                    if text.is_some_and(ends_in_delimiter) {
                        self.since(PRISM, "an interpolation after an empty continued line");
                    }
                }
                self.begin(
                    n.opening_loc(),
                    n.statements().map(Into::into),
                    n.closing_loc(),
                )
            }
            Any::EmbeddedVariable(n) => {
                if self.slice(n.variable().span()) == b"$+" {
                    self.since(PRISM, "`#$+` in a string");
                }
                self.node(n.variable())
            }
            Any::Parentheses(n) => {
                self.statements_as_argument(n);
                self.begin(n.opening_loc(), n.body(), n.closing_loc())
            }
            Any::False(_) => self.leaf(Kind::False, 0, at),
            Any::True(_) => self.leaf(Kind::True, 0, at),
            Any::Nil(_) => self.leaf(Kind::Nil, 0, at),
            Any::SelfRef(_) => self.leaf(Kind::SelfRef, 0, at),
            Any::FindPattern(n) => {
                self.since(RubyVersion(3, 0), "a find pattern");
                let items = std::iter::once(n.left().into())
                    .chain(n.requireds().iter())
                    .chain([n.right().into()]);
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                self.pattern(Kind::FindPattern, n.constant(), begin, items, end)
            }
            Any::HashPattern(n) => {
                let items = n.elements().iter().chain(n.rest());
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                self.pattern(Kind::HashPattern, n.constant(), begin, items, end)
            }
            Any::Integer(n) => {
                let number = match n.value().small() {
                    Some(value) => Number::Int(value),
                    None => Number::Written,
                };
                self.number(Kind::Int, number, at)
            }
            Any::Float(n) => self.number(Kind::Float, Number::Float(n.value()), at),
            Any::Rational(_) => {
                self.since(RubyVersion(2, 1), "a rational number");
                self.number(Kind::Rational, Number::Written, at)
            }
            Any::Imaginary(_) => {
                self.since(RubyVersion(2, 1), "an imaginary number");
                self.number(Kind::Complex, Number::Written, at)
            }
            Any::SourceLine(_) => {
                let before = Span::new(0, at.start);
                let line = memchr::memchr_iter(b'\n', self.slice(before)).count() + 1;
                let data = self.tree.numbers.len() as u32;
                self.tree.numbers.push(Number::Int(line as i64));
                self.leaf(Kind::Int, data, at)
            }
            Any::SourceFile(_) => {
                let path = self.text(self.path.as_bytes());
                self.leaf(Kind::Str, path, at)
            }
            Any::SourceEncoding(_) => {
                let id = self.open(Kind::Const, self.fixed(UTF_8));
                let scope = self.open(Kind::Const, self.fixed(ENCODING));
                self.close_nowhere(scope, at.at_start());
                self.flag(id, 1);
                self.close(id, at)
            }
            Any::For(n) => self.for_loop(n),
            Any::ForwardingArguments(_) => self.leaf(Kind::ForwardedArgs, 0, at),
            Any::ForwardingParameter(_) => {
                self.since(RubyVersion(2, 7), "`...` as a parameter");
                self.leaf(Kind::ForwardArg, 0, at)
            }
            Any::ForwardingSuper(n) => {
                let keyword = Span::new(at.start, at.start + 5);
                self.with_block(n.block(), |lower| lower.jump(Kind::Zsuper, keyword, None))
            }
            Any::Super(n) => self.super_call(n),
            Any::Yield(n) => {
                let parens = (n.lparen_loc(), n.rparen_loc());
                self.keyword_call(Kind::Yield, n.keyword_loc(), parens, list(n.arguments()))
            }
            Any::Hash(n) => {
                let (begin, end) = (Some(n.opening_loc()), Some(n.closing_loc()));
                self.collection(Kind::Hash, begin, n.elements().iter(), end)
            }
            Any::KeywordHash(n) => self.collection(Kind::Hash, None, n.elements().iter(), None),
            Any::If(n) => self.if_node(n),
            Any::Unless(n) => self.unless(n),
            Any::In(n) => self.in_node(n),
            Any::When(n) => self.when(n),
            Any::InterpolatedRegularExpression(n) => {
                self.interpolated_regexp(n.opening_loc(), n.parts(), n.closing_loc())
            }
            Any::InterpolatedMatchLastLine(n) => {
                self.interpolated_regexp(n.opening_loc(), n.parts(), n.closing_loc())
            }
            Any::RegularExpression(n) => self.regexp(
                n.opening_loc(),
                n.unescaped(),
                n.content_loc(),
                n.closing_loc(),
            ),
            Any::MatchLastLine(n) => self.regexp(
                n.opening_loc(),
                n.unescaped(),
                n.content_loc(),
                n.closing_loc(),
            ),
            Any::InterpolatedString(n) => {
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                if let (Some(begin), Some(end)) = (begin, end)
                    && is_heredoc(self.slice(begin))
                {
                    return self.heredoc(Kind::Dstr, begin, n.parts(), end);
                }
                let opening = self.opening(begin);
                self.interpolated(Kind::Dstr, begin, n.parts(), opening, end)
            }
            Any::InterpolatedSymbol(n) => {
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                let opening = self.opening(begin);
                self.symbol_after_name(begin);
                self.interpolated(Kind::Dsym, begin, n.parts(), opening, end)
            }
            Any::InterpolatedXString(n) => {
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                let opening = self.slice(begin);
                if is_heredoc(opening) {
                    return self.heredoc(Kind::Xstr, begin, n.parts(), end);
                }
                self.interpolated(Kind::Xstr, Some(begin), n.parts(), opening, Some(end))
            }
            Any::String(n) => self.string(n),
            Any::XString(n) => {
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                if is_heredoc(self.slice(begin)) {
                    return self.plain_heredoc(
                        Kind::Xstr,
                        begin,
                        n.unescaped(),
                        n.content_loc(),
                        end,
                    );
                }
                let content = (n.unescaped(), n.content_loc());
                self.delimited(Kind::Xstr, begin, content, end, end)
            }
            Any::Symbol(n) => self.symbol(n, at),
            Any::Lambda(n) => {
                let id = self.open_block(n.parameters(), n.opening_loc(), n.closing_loc());
                let call = self.open(Kind::Send, self.fixed(LAMBDA));
                self.part(Part::Selector, n.operator_loc());
                self.close(call, n.operator_loc());
                if matches!(n.body().map(Syn::any), Some(Any::Begin(_))) {
                    self.since(RubyVersion(2, 6), "`rescue` or `ensure` in a lambda");
                }
                self.block_rest(id, call, n.parameters(), n.body(), n.closing_loc())
            }
            Any::MatchPredicate(n) => {
                self.since(RubyVersion(2, 7), "pattern matching");
                let kind = if self.version < RubyVersion(3, 0) {
                    Kind::MatchPattern
                } else {
                    Kind::MatchPatternP
                };
                self.match_pattern(kind, n.value(), n.keyword_loc(), n.pattern())
            }
            Any::MatchRequired(n) => {
                self.since(RubyVersion(3, 0), "`a => pattern`");
                self.match_pattern(Kind::MatchPattern, n.value(), n.operator_loc(), n.pattern())
            }
            Any::MatchWrite(n) => self.match_write(n.call()),
            Any::MultiTarget(n) => {
                let (begin, end) = (n.lparen_loc(), n.rparen_loc());
                if only_targets(n.lefts(), n.rest(), n.rights()).is_some() {
                    self.since(PRISM, "parentheses around those of a target");
                }
                self.targets(n.lefts(), n.rest(), n.rights(), begin, end)
            }
            Any::MultiWrite(n) => self.multi_write(n),
            Any::NoBlockParameter(n) => {
                let id = self.open(Kind::Blocknilarg, 0);
                self.part(Part::Name, n.keyword_loc());
                self.close(id, n.operator_loc().join(n.keyword_loc()))
            }
            Any::NoKeywordsParameter(n) => {
                self.since(RubyVersion(2, 7), "`**nil`");
                let kind = if self.in_pattern {
                    Kind::MatchNilPattern
                } else {
                    Kind::Kwnilarg
                };
                let id = self.open(kind, 0);
                self.part(Part::Name, n.keyword_loc());
                self.close(id, n.operator_loc().join(n.keyword_loc()))
            }
            Any::NumberedReferenceRead(n) => self.leaf(Kind::NthRef, n.number(), at),
            Any::OptionalKeywordParameter(n) => {
                let id = self.open(Kind::Kwoptarg, self.name(n.name()));
                self.part(Part::Name, before_colon(n.name_loc()));
                let value = self.node(n.value());
                self.close(id, n.name_loc().join(self.span(value)))
            }
            Any::RequiredKeywordParameter(n) => {
                self.since(RubyVersion(2, 1), "a required keyword");
                let id = self.open(Kind::Kwarg, self.name(n.name()));
                self.part(Part::Name, before_colon(n.name_loc()));
                self.close(id, n.name_loc())
            }
            Any::OptionalParameter(n) => write!(Optarg, n),
            Any::RequiredParameter(n) => self.variable(Kind::Arg, self.name(n.name()), at),
            Any::RestParameter(n) => self.prefixed_name(
                Kind::Restarg,
                n.operator_loc(),
                n.name().map(|name| self.name(name)),
                n.name_loc(),
            ),
            Any::KeywordRestParameter(n) => self.prefixed_name(
                Kind::Kwrestarg,
                n.operator_loc(),
                n.name().map(|name| self.name(name)),
                n.name_loc(),
            ),
            Any::PinnedExpression(n) => {
                self.since(RubyVersion(3, 1), "a pinned expression");
                let end = self.slice(Span::new(n.expression().span().end, n.rparen_loc().start));
                if end.contains(&b'\n') {
                    self.since(RubyVersion(3, 2), "a newline after a pinned expression");
                }
                let id = self.open(Kind::Pin, 0);
                self.part(Part::Selector, n.operator_loc());
                let outer = std::mem::replace(&mut self.in_pattern, false);
                self.begin(n.lparen_loc(), Some(n.expression()), n.rparen_loc());
                self.in_pattern = outer;
                self.close(id, n.operator_loc().join(n.rparen_loc()))
            }
            Any::PinnedVariable(n) => {
                if !matches!(n.variable().any(), Any::LocalVariableRead(_)) {
                    self.since(RubyVersion(3, 1), "a pinned variable that isn't local");
                }
                let id = self.open(Kind::Pin, 0);
                self.part(Part::Selector, n.operator_loc());
                let variable = self.node(n.variable());
                self.close(id, n.operator_loc().join(self.span(variable)))
            }
            Any::PostExecution(n) => self.execution(
                Kind::Postexe,
                n.keyword_loc(),
                n.opening_loc(),
                n.statements(),
                n.closing_loc(),
            ),
            Any::PreExecution(n) => self.execution(
                Kind::Preexe,
                n.keyword_loc(),
                n.opening_loc(),
                n.statements(),
                n.closing_loc(),
            ),
            Any::Range(n) => self.range(
                [Kind::Irange, Kind::Erange],
                n.flags(),
                n.left(),
                n.operator_loc(),
                n.right(),
                false,
            ),
            Any::FlipFlop(n) => self.range(
                [Kind::Irange, Kind::Erange],
                n.flags(),
                n.left(),
                n.operator_loc(),
                n.right(),
                false,
            ),
            Any::RescueModifier(n) => self.rescue_modifier(n),
            Any::ShareableConstant(n) => self.node(n.write()),
            Any::Splat(n) => self.splat(n),
            Any::Undef(n) => {
                let id = self.open(Kind::Undef, 0);
                self.part(Part::Keyword, n.keyword_loc());
                let run = self.all(n.names().iter());
                let end = self.end_of(run.last).unwrap_or(n.keyword_loc());
                self.close(id, n.keyword_loc().join(end))
            }
            Any::Until(n) => self.loop_node(
                [Kind::Until, Kind::UntilPost],
                at,
                n.until_keyword_loc(),
                n.predicate(),
                n.do_keyword_loc(),
                n.statements(),
                n.end_keyword_loc(),
            ),
            Any::While(n) => self.loop_node(
                [Kind::While, Kind::WhilePost],
                at,
                n.while_keyword_loc(),
                n.predicate(),
                n.do_keyword_loc(),
                n.statements(),
                n.end_keyword_loc(),
            ),
            // Handled by the nodes that hold them, or only in invalid code.
            Any::Arguments(_)
            | Any::Block(_)
            | Any::BlockParameters(_)
            | Any::Else(_)
            | Any::Ensure(_)
            | Any::ErrorRecovery(_)
            | Any::Implicit(_)
            | Any::ImplicitRest(_)
            | Any::ItParameters(_)
            | Any::NumberedParameters(_)
            | Any::Parameters(_)
            | Any::Program(_)
            | Any::Rescue(_)
            | Any::Statements(_) => unreachable!("a Prism node out of place"),
        }
    }

    // --- shapes many nodes share ---

    fn binary(&mut self, kind: Kind, left: Syn<'_>, operator: Span, right: Syn<'_>) -> Id {
        self.operand_after_jump(left, operator);
        let id = self.open(kind, 0);
        self.part(Part::Operator, operator);
        let left = self.node(left);
        let right = self.node(right);
        self.close(id, self.join(left, right))
    }

    fn collection<'p>(
        &mut self,
        kind: Kind,
        begin: Option<Span>,
        items: impl Iterator<Item = Syn<'p>>,
        end: Option<Span>,
    ) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let run = self.all(items);
        self.close_around(id, begin, run, end)
    }

    /// Parentheses or an interpolation.
    fn begin(&mut self, begin: Span, body: Option<Syn<'_>>, end: Span) -> Id {
        let id = self.open(Kind::Begin, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        match body.and_then(several) {
            Some(statements) => {
                self.all(statements.iter());
            }
            None => {
                self.opt(body);
            }
        }
        self.close(id, begin.join(end))
    }

    fn prefixed(&mut self, kind: Kind, operator: Span, value: Option<Syn<'_>>) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Operator, operator);
        let value = self.opt(value);
        if value.is_some() && kind != Kind::Splat {
            self.flag(id, 1);
        }
        let span = operator.join(self.end_of(value).unwrap_or(operator));
        self.close(id, span)
    }

    fn prefixed_name(
        &mut self,
        kind: Kind,
        operator: Span,
        name: Option<u32>,
        at: Option<Span>,
    ) -> Id {
        let id = self.open(kind, name.unwrap_or(0));
        if name.is_some() {
            self.flag(id, NAMED);
        }
        self.part(Part::Name, at);
        self.close(id, operator.join(at.unwrap_or(operator)))
    }

    fn keyword_call<'p>(
        &mut self,
        kind: Kind,
        keyword: Span,
        (begin, end): (Option<Span>, Option<Span>),
        arguments: impl Iterator<Item = Syn<'p>>,
    ) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let run = self.all(arguments);
        let finish = end.or(self.end_of(run.last)).unwrap_or(keyword);
        self.close(id, keyword.join(finish))
    }

    fn jump(&mut self, kind: Kind, keyword: Span, arguments: Option<prism::Arguments<'_>>) -> Id {
        self.keyword_call(kind, keyword, (None, None), list(arguments))
    }

    fn alias(&mut self, keyword: Span, new: Syn<'_>, old: Syn<'_>) -> Id {
        let id = self.open(Kind::Alias, 0);
        self.part(Part::Keyword, keyword);
        self.node(new);
        let old = self.node(old);
        self.close(id, keyword.join(self.span(old)))
    }

    fn execution(
        &mut self,
        kind: Kind,
        keyword: Span,
        begin: Span,
        statements: Option<prism::Statements<'_>>,
        end: Span,
    ) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        self.child(id, 0, statements.map(Into::into));
        self.close(id, keyword.join(end))
    }

    /// The `slot`th optional child of `id`.
    fn child(&mut self, id: Id, slot: u8, node: Option<Syn<'_>>) -> Option<Id> {
        let child = self.opt(node);
        if child.is_some() {
            self.flag(id, 1 << slot);
        }
        child
    }

    /// The body of a class or module: a `def` outside it forwards nothing in.
    fn scope_body(&mut self, id: Id, slot: u8, body: Option<Syn<'_>>) {
        let outer = (self.forwards_rest, self.forwards_keywords);
        (self.forwards_rest, self.forwards_keywords) = (false, false);
        self.child(id, slot, body);
        (self.forwards_rest, self.forwards_keywords) = outer;
    }

    // --- assignments ---

    fn variable_write(
        &mut self,
        kind: Kind,
        name: u32,
        at: Span,
        operator: Span,
        value: Syn<'_>,
    ) -> Id {
        let id = self.open(kind, self.name(name));
        self.part(Part::Name, at);
        self.part(Part::Operator, operator);
        let value = self.node(value);
        self.close(id, at.join(self.span(value)))
    }

    fn target_parts(&mut self, target: Target<'_>) {
        match target {
            Target::Variable(_, _, at) | Target::Constant(_, at) => self.part(Part::Name, at),
            Target::Path(path) => {
                self.part(Part::DoubleColon, path.delimiter_loc());
                self.part(Part::Name, path.name_loc());
            }
            Target::Call { dot, selector, .. } => {
                self.dot(dot);
                self.part(Part::Selector, selector);
            }
            Target::Index { brackets, .. } => self.part(Part::Selector, brackets),
        }
    }

    fn target(&mut self, target: Target<'_>) -> Id {
        match target {
            Target::Variable(kind, name, at) => self.variable(kind, self.name(name), at),
            Target::Constant(name, at) => self.variable(Kind::Casgn, self.name(name), at),
            Target::Path(path) => self.constant_path(
                Kind::Casgn,
                path.parent(),
                path.delimiter_loc(),
                path.name(),
                path.name_loc(),
            ),
            Target::Call {
                kind,
                receiver,
                selector,
                name,
                ..
            } => {
                let id = self.open(kind, self.name(name));
                self.target_parts(target);
                let receiver = self.child(id, 0, receiver);
                let selector = selector.unwrap_or(Span::new(0, 0));
                let start = self.end_of(receiver).unwrap_or(selector);
                self.close(id, start.join(selector))
            }
            Target::Index {
                receiver,
                brackets,
                arguments,
                block,
            } => {
                let id = self.open(Kind::Send, self.fixed(INDEX));
                self.target_parts(target);
                let receiver = self.child(id, 0, receiver);
                self.all(list(arguments).chain(block.map(Into::into)));
                let start = self.end_of(receiver).unwrap_or(brackets);
                self.close(id, start.join(brackets))
            }
        }
    }

    fn op_assign(&mut self, target: Target<'_>, with: Assign, at: Span, value: Syn<'_>) -> Id {
        let (kind, name) = match with {
            Assign::And => (Kind::AndAsgn, 0),
            Assign::Or => (Kind::OrAsgn, 0),
            Assign::With(operator) => (Kind::OpAsgn, self.name(operator)),
        };
        let id = self.open(kind, name);
        self.target_parts(target);
        self.part(Part::Operator, at);
        let is_top_level = matches!(target, Target::Path(path) if path.parent().is_none());
        let target = self.target(target);
        let value = self.node(value);
        if is_top_level && self.version.is_before_prism() && self.is_command(value) {
            self.since(PRISM, "a call without parentheses after `::A ||=`");
        }
        self.close(id, self.join(target, value))
    }

    /// `command_rhs`: a call without parentheses, perhaps with a block, a `rescue` or other
    /// assignments before it.
    fn is_command(&self, id: Id) -> bool {
        let node = &self.tree.nodes[id as usize];
        let children = || {
            let next = |&id: &Id| Some(self.tree.nodes.get(id as usize)?.next);
            std::iter::successors(Some(id + 1), next).take_while(|&child| child < node.next)
        };
        let Some(last) = children().last() else {
            return false;
        };
        let part = |part: Part| {
            let from = self.tree.part_starts[id as usize] as usize;
            let to = self.tree.part_starts.get(id as usize + 1);
            let to = to.map_or(self.tree.parts.len(), |&to| to as usize);
            let mut parts = self.tree.parts[from..to].iter();
            parts.find(|it| it.part == part).map(|it| it.span)
        };
        match node.kind {
            Kind::Super | Kind::Yield => part(Part::Begin).is_none(),
            Kind::Send | Kind::Csend if part(Part::Operator).is_none() => {
                let Some(selector) = part(Part::Selector) else {
                    return self.is_command(id + 1);
                };
                let first = self.source[selector.start as usize];
                let is_operator = part(Part::Dot).is_none()
                    && (node.data == self.not || first.is_ascii_punctuation() && first != b'_');
                let is_without_parentheses = part(Part::Begin).is_none()
                    && self.tree.nodes[last as usize].start >= selector.end;
                !is_operator && (is_without_parentheses || self.is_command(id + 1))
            }
            kind if kind.is_any_block() || kind == Kind::Rescue => self.is_command(id + 1),
            _ => part(Part::Operator).is_some() && self.is_command(last),
        }
    }

    fn constant_path(
        &mut self,
        kind: Kind,
        parent: Option<Syn<'_>>,
        delimiter: Span,
        name: Option<u32>,
        at: Span,
    ) -> Id {
        let name = name.map_or(0, |name| self.name(name));
        let id = self.open(kind, name);
        self.part(Part::DoubleColon, delimiter);
        self.part(Part::Name, at);
        let scope = self.constant_scope(id, parent, delimiter);
        self.close(id, self.span(scope).join(at))
    }

    fn constant_scope(&mut self, id: Id, parent: Option<Syn<'_>>, delimiter: Span) -> Id {
        self.flag(id, 1);
        match parent {
            Some(parent) => self.node(parent),
            None => self.leaf(Kind::Cbase, 0, delimiter),
        }
    }

    fn constant_path_write(&mut self, node: prism::ConstantPathWrite<'_>) -> Id {
        let path = node.target();
        let name = path.name().map_or(0, |name| self.name(name));
        let id = self.open(Kind::Casgn, name);
        self.target_parts(Target::Path(path));
        self.part(Part::Operator, node.operator_loc());
        let scope = self.constant_scope(id, path.parent(), path.delimiter_loc());
        let value = self.node(node.value());
        self.close(id, self.join(scope, value))
    }

    fn targets(
        &mut self,
        lefts: List<'_>,
        rest: Option<Syn<'_>>,
        rights: List<'_>,
        begin: Option<Span>,
        end: Option<Span>,
    ) -> Id {
        let rest = rest.filter(|rest| !is_implicit_rest(*rest));
        let items = lefts.iter().chain(rest).chain(rights.iter());
        self.collection(Kind::Mlhs, begin, items, end)
    }

    fn multi_write(&mut self, node: prism::MultiWrite<'_>) -> Id {
        let id = self.open(Kind::Masgn, 0);
        self.part(Part::Operator, node.operator_loc());
        let (begin, end) = (node.lparen_loc(), node.rparen_loc());
        let left = match only_targets(node.lefts(), node.rest(), node.rights()) {
            Some(only) => self.targets(only.lefts(), only.rest(), only.rights(), begin, end),
            None => self.targets(node.lefts(), node.rest(), node.rights(), begin, end),
        };
        if matches!(node.value().any(), Any::RescueModifier(_)) {
            let what = "a `rescue` after several assignments, which was for all of it";
            self.since(RubyVersion(2, 7), what);
        }
        let value = self.node(node.value());
        self.close(id, self.join(left, value))
    }

    // --- calls ---

    fn call(&mut self, node: prism::Call<'_>) -> Id {
        let (block, block_pass) = match node.block().map(|b| (b, b.any())) {
            Some((_, Any::Block(block))) => (Some(block), None),
            Some((pass, _)) => (None, Some(pass)),
            None => (None, None),
        };
        let has_brace = block.is_some_and(|block| self.slice(block.opening_loc()) == b"{");
        if has_brace && has_newline_before_parenthesis(node, self.source) {
            self.since(PRISM, "`{` after a parenthesis on a line of its own");
        }
        if has_brace && self.reads_like_a_constant(node) {
            self.since(PRISM, "a block in braces after `A::B`");
        }
        self.with_block(block, |lower| {
            lower.bare_call(node, block_pass, block.is_some())
        })
    }

    /// `A::B`, without arguments
    fn reads_like_a_constant(&self, node: prism::Call<'_>) -> bool {
        let is_scoped = node.call_operator_loc().map(|dot| self.slice(dot)) == Some(b"::");
        let name = node.message_loc().map_or(&b""[..], |name| self.slice(name));
        is_scoped
            && node.opening_loc().is_none()
            && node.arguments().is_none()
            && name.first().is_some_and(u8::is_ascii_uppercase)
            && !name.ends_with(b"?")
            && !name.ends_with(b"!")
    }

    fn is_in_block(&self) -> bool {
        let parent = |id: Id| (id != NONE).then_some(id);
        let mut around = std::iter::successors(parent(self.parent), |&id| {
            parent(self.tree.nodes[id as usize].parent)
        });
        around.any(|id| self.tree.nodes[id as usize].kind.is_any_block())
    }

    /// `_1 *2`, which passes `*2` to a method for the parser gem.
    fn could_have_argument(&self, name: Span) -> bool {
        let after = &self.source[name.end as usize..];
        let argument = after.trim_ascii_start();
        argument.len() < after.len()
            && argument
                .first()
                .is_some_and(|byte| b"*&+-[(:/%<?".contains(byte))
    }

    fn bare_call(&mut self, node: prism::Call<'_>, pass: Option<Syn<'_>>, has_block: bool) -> Id {
        let name = self.name(node.name());
        let selector = node.message_loc();
        if matches!(self.slice(node.span()), [b'_', b'1'..=b'9'])
            && (self.is_in_block() || self.could_have_argument(node.span()))
        {
            self.since(PRISM, "`_1` outside the block that has it");
        }
        if node.call_operator_loc().is_none() {
            if name == self.not {
                return self.not(node);
            }
            if name == self.matches
                && let Some(receiver) = node.receiver()
                && matches!(receiver.any(), Any::RegularExpression(_))
            {
                return self.match_write(node);
            }
            if name == self.index {
                return self.index_call(node, name, None, pass);
            }
            if name == self.index_assign
                && !has_block
                && node.arguments().is_some()
                && self.opening(selector) != b"[]="
            {
                return self.index_call(node, name, node.equal_loc(), pass);
            }
        }
        if self.version.is_before_prism() && is_signed_number(node, self.source) {
            self.since(PRISM, "a number with a space after its sign");
        }
        if self.version.is_before_prism() && has_comment_after_sign(node, self.source) {
            self.since(PRISM, "a comment after a sign");
        }
        if self.version.is_before_prism() && follows_keyword(node, self.source) {
            self.since(PRISM, "`!=` right after a keyword or constant");
        }
        if self.version < RubyVersion(2, 5) && self.is_call_like_a_variable(node, name) {
            self.since(RubyVersion(2, 5), "`a (b)` where `a` is a variable too");
        }
        let id = self.open(call_kind(node.flags()), name);
        self.dot(node.call_operator_loc());
        self.part(Part::Selector, selector);
        let assigns = !has_block
            && pass.is_none()
            && node.arguments().is_some()
            && node.equal_loc().is_some()
            && !self.opening(selector).ends_with(b"=");
        let (begin, end) = if assigns {
            (None, None)
        } else {
            (node.opening_loc(), node.closing_loc())
        };
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        if assigns {
            self.part(Part::Operator, node.equal_loc());
        }
        let receiver = self.child(id, 0, node.receiver());
        let run = self.all(list(node.arguments()).chain(pass));
        let finish = end.or(self.end_of(run.last)).or(selector);
        let start = self.end_of(receiver).or(selector).or(finish);
        let start = start.unwrap_or(node.span());
        self.close(id, start.join(finish.unwrap_or(start)))
    }

    /// `a (b)` after something that may make `a` a variable: these parentheses were the
    /// call's own, as in `a(b)`.
    fn is_call_like_a_variable(&self, node: prism::Call<'_>, name: u32) -> bool {
        let first = list(node.arguments()).next();
        node.receiver().is_none()
            && node.opening_loc().is_none()
            && first.is_some_and(|first| self.source[first.span().start as usize] == b'(')
            && self.tree.nodes.iter().any(|known| {
                use Kind::*;
                let names = [
                    Lvasgn, Arg, Optarg, Restarg, Kwarg, Kwoptarg, Kwrestarg, Blockarg, Shadowarg,
                ];
                // That one's variables are in a regexp.
                known.kind == MatchWithLvasgn || known.data == name && names.contains(&known.kind)
            })
    }

    /// `a[1]`, or with `equal`, `a[1] = 2`.
    fn index_call(
        &mut self,
        node: prism::Call<'_>,
        name: u32,
        equal: Option<Span>,
        pass: Option<Syn<'_>>,
    ) -> Id {
        let (Some(begin), Some(end)) = (node.opening_loc(), node.closing_loc()) else {
            unreachable!("an index without brackets");
        };
        let brackets = begin.join(end);
        let id = self.open(Kind::Send, name);
        self.part(Part::Selector, brackets);
        self.part(Part::Operator, equal);
        let receiver = self.child(id, 0, node.receiver());
        let start = self.end_of(receiver).unwrap_or(brackets);
        let assigns = name == self.index_assign;
        let count = node.arguments().map_or(0, |a| a.arguments().len());
        let indexes = count - usize::from(assigns);
        self.all(list(node.arguments()).take(indexes).chain(pass));
        let value = self.all(list(node.arguments()).skip(indexes));
        let finish = self.end_of(value.last).unwrap_or(brackets);
        self.close(id, start.join(finish))
    }

    fn not(&mut self, node: prism::Call<'_>) -> Id {
        let operator = node.message_loc().unwrap_or(node.span());
        let (begin, end) = (node.opening_loc(), node.closing_loc());
        let id = self.open(Kind::Send, self.not);
        self.flag(id, 1);
        self.part(Part::Selector, operator);
        let Some(receiver) = node.receiver() else {
            // `not()`
            let empty = self.open(Kind::Begin, 0);
            self.part(Part::Begin, begin);
            self.part(Part::End, end);
            let empty = self.close_around(empty, begin, Run::default(), end);
            return self.close(id, operator.join(self.span(empty)));
        };
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let receiver = self.condition(receiver);
        let finish = end.unwrap_or(self.span(receiver));
        self.close(id, operator.join(finish))
    }

    /// A literal regexp on the left of `=~`. An invalid one is a syntax error.
    fn match_write(&mut self, node: prism::Call<'_>) -> Id {
        let id = self.open(Kind::MatchWithLvasgn, 0);
        self.part(Part::Selector, node.message_loc());
        let left = self.opt(node.receiver());
        let right = self.all(list(node.arguments()));
        let span = match (left, right.last) {
            (Some(left), Some(right)) => self.join(left, right),
            _ => node.span(),
        };
        self.close(id, span)
    }

    fn super_call(&mut self, node: prism::Super<'_>) -> Id {
        let (block, pass) = match node.block().map(|b| (b, b.any())) {
            Some((_, Any::Block(block))) => (Some(block), None),
            Some((pass, _)) => (None, Some(pass)),
            None => (None, None),
        };
        let parens = (node.lparen_loc(), node.rparen_loc());
        self.with_block(block, |lower| {
            let arguments = list(node.arguments()).chain(pass);
            lower.keyword_call(Kind::Super, node.keyword_loc(), parens, arguments)
        })
    }

    fn with_block(
        &mut self,
        block: Option<prism::Block<'_>>,
        call: impl FnOnce(&mut Self) -> Id,
    ) -> Id {
        let Some(block) = block else {
            return call(self);
        };
        let end = block.closing_loc();
        let id = self.open_block(block.parameters(), block.opening_loc(), end);
        let call = call(self);
        if self.version.is_before_prism() && self.is_block_of_operand(call, block.opening_loc()) {
            self.since(PRISM, "a block after an operand on a line of its own");
        }
        if matches!(block.body().map(Syn::any), Some(Any::Begin(_))) {
            self.since(RubyVersion(2, 5), "`rescue` or `ensure` in a block");
        }
        self.block_rest(id, call, block.parameters(), block.body(), end)
    }

    fn dot(&mut self, at: Option<Span>) {
        self.part(Part::Dot, at);
        let Some(at) = at.filter(|_| self.version < RubyVersion(2, 7)) else {
            return;
        };
        if self.slice(at) == b"&." {
            self.since(RubyVersion(2, 3), "`&.`");
        }
        let mut lines = self.source[..at.start as usize].rsplit(|&byte| byte == b'\n');
        let starts_line = lines
            .next()
            .is_some_and(|line| line.trim_ascii().is_empty());
        let above = lines.next();
        if starts_line && above.is_some_and(|line| line.trim_ascii().starts_with(b"#")) {
            self.since(RubyVersion(2, 7), "a comment above a `.`");
        }
    }

    /// In `foo a &&` with `b do` below, the parser gem takes the block for one of `b`.
    fn is_block_of_operand(&self, call: Id, begin: Span) -> bool {
        let before = &self.source[..begin.start as usize];
        let start = memchr::memrchr(b'\n', before).map_or(0, |newline| newline + 1);
        let (above, line) = before.split_at(start);
        let (above, name) = (above.trim_ascii_end(), line.trim_ascii());
        self.slice(begin) == b"do"
            && start > self.span(call).start as usize
            && name
                .first()
                .is_some_and(|c| matches!(c, b'a'..=b'z' | b'_'))
            && name.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
            && name != b"end"
            && !matches!(above.last(), None | Some(b',' | b'.' | b'\\'))
            && !above.ends_with(b"::")
    }

    fn open_block(&mut self, parameters: Option<Syn<'_>>, begin: Span, end: Span) -> Id {
        let (kind, data) = match parameters.map(Syn::any) {
            Some(Any::NumberedParameters(n)) => {
                self.since(RubyVersion(2, 7), "`_1` and the like");
                (Kind::Numblock, u32::from(n.maximum()))
            }
            Some(Any::ItParameters(_)) => (Kind::Itblock, self.it),
            _ => (Kind::Block, 0),
        };
        let id = self.open(kind, data);
        if kind == Kind::Block {
            self.tree.blocks.push(super::NodeId(id));
        }
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        id
    }

    fn block_rest(
        &mut self,
        id: Id,
        call: Id,
        parameters: Option<Syn<'_>>,
        body: Option<Syn<'_>>,
        end: Span,
    ) -> Id {
        match parameters.map(Syn::any) {
            None => {
                let args = self.open(Kind::Args, 0);
                self.close_nowhere(args, self.span(call));
            }
            Some(Any::BlockParameters(n)) => {
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                let args = self.open(Kind::Args, 0);
                self.part(Part::Begin, begin);
                self.part(Part::End, end);
                let mut run = Run::default();
                if let Some(parameters) = n.parameters() {
                    self.parameters(parameters, &mut run);
                }
                for local in n.locals().iter() {
                    run.push(self.node(local));
                }
                self.close_around(args, begin, run, end);
            }
            Some(_) => {}
        }
        self.child(id, 0, body);
        self.close(id, self.span(call).join(end))
    }

    // --- definitions ---

    fn def(&mut self, node: prism::Def<'_>) -> Id {
        let name = match self.slice(node.name_loc()) {
            // The constant is `!`; the parser gem keeps what's written.
            b"!@" | b"~@" => self.text_at(node.name_loc()),
            _ => self.name(node.name()),
        };
        let keyword = node.def_keyword_loc();
        let kind = if node.receiver().is_some() {
            Kind::Defs
        } else {
            Kind::Def
        };
        let id = self.open(kind, name);
        self.part(Part::Keyword, keyword);
        self.part(Part::Operator, node.operator_loc());
        self.part(Part::Name, node.name_loc());
        self.part(Part::End, node.end_keyword_loc());
        self.part(Part::Assignment, node.equal_loc());
        if node.equal_loc().is_some() {
            self.since(RubyVersion(3, 0), "a method without `end`");
            let body = node.body();
            if let Some(first) = body.and_then(|body| first_as_endless_body(body, self.source)) {
                self.since(
                    first,
                    "a method without `end` that is a call without parentheses",
                );
            }
        }
        if let Some(receiver) = node.receiver() {
            if is_part_of_match(self.slice(receiver.span())) {
                self.since(PRISM, "a method of a part of the last match");
            }
            match receiver.any() {
                Any::Parentheses(parens) => self.opt(parens.body()),
                _ => Some(self.node(receiver)),
            };
        }
        let (begin, end) = (node.lparen_loc(), node.rparen_loc());
        let args = self.open(Kind::Args, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let mut run = Run::default();
        if let Some(parameters) = node.parameters() {
            self.parameters(parameters, &mut run);
            let last = parameters.keyword_rest().map(Syn::any);
            if begin.is_none() && matches!(last, Some(Any::ForwardingParameter(_))) {
                self.since(RubyVersion(3, 1), "`...` without parentheses");
            }
        }
        match self.around(begin, run, end) {
            Some(span) => self.close(args, span),
            None => self.close_nowhere(args, node.name_loc()),
        };

        let outer = (self.forwards_rest, self.forwards_keywords);
        let anonymous = |node: Option<Syn<'_>>| match node.map(Syn::any) {
            Some(Any::RestParameter(n)) => n.name().is_none(),
            Some(Any::KeywordRestParameter(n)) => n.name().is_none(),
            _ => false,
        };
        self.forwards_rest = anonymous(node.parameters().and_then(|p| p.rest()));
        self.forwards_keywords = anonymous(node.parameters().and_then(|p| p.keyword_rest()));
        let body = self.child(id, 0, node.body());
        (self.forwards_rest, self.forwards_keywords) = outer;

        let finish = node.end_keyword_loc().or(self.end_of(body));
        self.close(id, keyword.join(finish.unwrap_or(keyword)))
    }

    fn parameters(&mut self, node: prism::Parameters<'_>, run: &mut Run) {
        for parameter in node.requireds().iter() {
            run.push(self.positional(parameter));
        }
        for parameter in node.optionals().iter() {
            run.push(self.node(parameter));
        }
        if let Some(rest) = node.rest().filter(|rest| !is_implicit_rest(*rest)) {
            run.push(self.node(rest));
        }
        for parameter in node.posts().iter() {
            run.push(self.positional(parameter));
        }
        let keywords = node.keywords().iter();
        for parameter in keywords.chain(node.keyword_rest()).chain(node.block()) {
            run.push(self.node(parameter));
        }
    }

    fn positional(&mut self, parameter: Syn<'_>) -> Id {
        if matches!(parameter.any(), Any::RequiredParameter(_)) {
            return self.node(parameter);
        }
        let outer = std::mem::replace(&mut self.in_destructure, true);
        let id = self.node(parameter);
        self.in_destructure = outer;
        id
    }

    fn defined(&mut self, node: prism::Defined<'_>) -> Id {
        let keyword = node.keyword_loc();
        let value = std::iter::once(node.value());
        if let (Some(begin), Some(end)) = (node.lparen_loc(), node.rparen_loc()) {
            if !self.has_newline(keyword.join(begin)) {
                let parens = (Some(begin), Some(end));
                return self.keyword_call(Kind::Defined, keyword, parens, value);
            }
            let id = self.open(Kind::Defined, 0);
            self.part(Part::Keyword, keyword);
            self.begin(begin, Some(node.value()), end);
            return self.close(id, keyword.join(end));
        }
        self.keyword_call(Kind::Defined, keyword, (None, None), value)
    }

    // --- splats ---

    fn splat(&mut self, node: prism::Splat<'_>) -> Id {
        let operator = node.operator_loc();
        let value = node.expression();
        if value.is_none() && self.forwards_rest {
            self.since(RubyVersion(3, 2), "an anonymous `*` argument");
            return self.leaf(Kind::ForwardedRestarg, 0, operator);
        }
        if self.in_destructure {
            let at = value.map(Syn::span);
            let name = value.map(|value| self.variable_name(value));
            return self.prefixed_name(Kind::Restarg, operator, name, at);
        }
        if self.in_pattern {
            return self.match_rest(operator, value);
        }
        self.prefixed(Kind::Splat, operator, value)
    }

    fn assoc_splat(&mut self, node: prism::AssocSplat<'_>) -> Id {
        let operator = node.operator_loc();
        if self.in_pattern {
            return self.match_rest(operator, node.value());
        }
        if node.value().is_none() && self.forwards_keywords {
            self.since(RubyVersion(3, 2), "an anonymous `**` argument");
            return self.leaf(Kind::ForwardedKwrestarg, 0, operator);
        }
        self.prefixed(Kind::Kwsplat, operator, node.value())
    }

    fn match_rest(&mut self, operator: Span, name: Option<Syn<'_>>) -> Id {
        let id = self.open(Kind::MatchRest, 0);
        self.part(Part::Operator, operator);
        let Some(target) = name else {
            return self.close(id, operator);
        };
        let at = target.span();
        let name = self.variable_name(target);
        self.variable(Kind::MatchVar, name, at);
        self.close(id, operator.join(at))
    }

    // --- begin, rescue, ensure ---

    fn kwbegin(&mut self, node: prism::Begin<'_>) -> Id {
        let (begin, end) = (node.begin_keyword_loc(), node.end_keyword_loc());
        let id = self.open(Kind::Kwbegin, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let plain = node.rescue_clause().is_none() && node.ensure_clause().is_none();
        let statements = node.statements().map(Syn::from);
        match statements.and_then(several) {
            Some(statements) if plain => {
                self.all(statements.iter());
            }
            _ => {
                self.begin_body(node);
            }
        }
        self.close_around(id, begin, Run::default(), end)
    }

    /// What is between `begin` and `end`, or in a method or block that
    /// rescues. An `else` needs a `rescue` in any Ruby we parse.
    fn begin_body(&mut self, node: prism::Begin<'_>) -> Option<Id> {
        let Some(ensure) = node.ensure_clause() else {
            return self.rescued(node);
        };
        let keyword = ensure.ensure_keyword_loc();
        let id = self.open(Kind::Ensure, 0);
        self.part(Part::Keyword, keyword);
        let body = self.rescued(node);
        if body.is_some() {
            self.flag(id, 1);
        }
        let handler = self.child(id, 1, ensure.statements().map(Into::into));
        let start = self.end_of(body).unwrap_or(keyword);
        let finish = self.end_of(handler).unwrap_or(keyword);
        Some(self.close(id, start.join(finish)))
    }

    fn rescued(&mut self, node: prism::Begin<'_>) -> Option<Id> {
        let statements = node.statements().map(Syn::from);
        let Some(first) = node.rescue_clause() else {
            return self.opt(statements);
        };
        let id = self.open(Kind::Rescue, 0);
        let else_clause = node.else_clause();
        let else_keyword = else_clause.map(|e| e.else_keyword_loc());
        self.part(Part::Else, else_keyword);
        let body = self.child(id, 0, statements);
        let mut run = Run::default();
        let mut clause = Some(first);
        while let Some(rescue) = clause {
            run.push(self.resbody(node, rescue));
            clause = rescue.subsequent();
        }
        let else_body = else_clause.and_then(|e| e.statements());
        let else_body = self.child(id, 1, else_body.map(Into::into));
        let start = self.end_of(body).or(self.end_of(run.first));
        let finish = self.end_of(else_body).or(else_keyword);
        let finish = finish.or(self.end_of(run.last));
        let span = start.unwrap_or(first.keyword_loc());
        Some(self.close(id, span.join(finish.unwrap_or(span))))
    }

    fn resbody(&mut self, parent: prism::Begin<'_>, node: prism::Rescue<'_>) -> Id {
        let keyword = node.keyword_loc();
        let exceptions = node.exceptions();
        let head = node.reference().or(exceptions.last()).map(Syn::span);
        let from = head.unwrap_or(keyword).end;
        let to = (node.statements().map(|n| n.span()))
            .or(node.subsequent().map(|n| n.span()))
            .or(parent.else_clause().map(|n| n.span()))
            .or(parent.ensure_clause().map(|n| n.span()))
            .or(parent.end_keyword_loc())
            .map_or(from + 1, |span| span.start);
        let then = self.semicolon(from, Some(to));

        let id = self.open(Kind::Resbody, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Assoc, node.operator_loc());
        self.part(Part::Begin, then);
        let list = (!exceptions.is_empty())
            .then(|| self.collection(Kind::Array, None, exceptions.iter(), None));
        if list.is_some() {
            self.flag(id, 1);
        }
        let variable = self.child(id, 1, node.reference());
        let body = self.child(id, 2, node.statements().map(Into::into));
        let finish = (self.end_of(body).or(then))
            .or(self.end_of(variable))
            .or(self.end_of(list));
        self.close(id, keyword.join(finish.unwrap_or(keyword)))
    }

    fn rescue_modifier(&mut self, node: prism::RescueModifier<'_>) -> Id {
        let keyword = node.keyword_loc();
        let id = self.open(Kind::Rescue, 0);
        self.flag(id, 1);
        let body = self.node(node.expression());
        let handler = self.open(Kind::Resbody, 0);
        self.part(Part::Keyword, keyword);
        self.flag(handler, 1 << 2);
        let value = self.node(node.rescue_expression());
        self.close(handler, keyword.join(self.span(value)));
        self.close(id, self.join(body, handler))
    }

    // --- conditions ---

    /// A condition gives a regexp or range literal another meaning.
    fn condition(&mut self, node: Syn<'_>) -> Id {
        match node.any() {
            Any::Parentheses(n) => {
                let inner = match n.body().map(Syn::any) {
                    Some(Any::Statements(s)) if s.body().len() == 1 => s.body().first(),
                    _ => None,
                };
                let Some(inner) = inner else {
                    return self.node(node);
                };
                self.statements_as_argument(n);
                let (begin, end) = (n.opening_loc(), n.closing_loc());
                let id = self.open(Kind::Begin, 0);
                self.part(Part::Begin, begin);
                self.part(Part::End, end);
                self.nested_condition(inner);
                self.close(id, begin.join(end))
            }
            Any::And(n) => self.binary_condition(Kind::And, n.left(), n.operator_loc(), n.right()),
            Any::Or(n) => self.binary_condition(Kind::Or, n.left(), n.operator_loc(), n.right()),
            Any::Range(n) => self.range(
                [Kind::Iflipflop, Kind::Eflipflop],
                n.flags(),
                n.left(),
                n.operator_loc(),
                n.right(),
                true,
            ),
            Any::FlipFlop(n) => self.range(
                [Kind::Iflipflop, Kind::Eflipflop],
                n.flags(),
                n.left(),
                n.operator_loc(),
                n.right(),
                true,
            ),
            Any::RegularExpression(_)
            | Any::InterpolatedRegularExpression(_)
            | Any::MatchLastLine(_)
            | Any::InterpolatedMatchLastLine(_) => {
                let id = self.open(Kind::MatchCurrentLine, 0);
                let regexp = self.node(node);
                self.close(id, self.span(regexp))
            }
            Any::MultiWrite(_) => {
                self.since(RubyVersion(2, 4), "a condition with several assignments");
                self.node(node)
            }
            _ => self.node(node),
        }
    }

    fn nested_condition(&mut self, node: Syn<'_>) -> Id {
        if self.depth == MAX_DEPTH {
            return self.node(node);
        }
        self.depth += 1;
        let id = self.condition(node);
        self.depth -= 1;
        id
    }

    fn binary_condition(
        &mut self,
        kind: Kind,
        left: Syn<'_>,
        operator: Span,
        right: Syn<'_>,
    ) -> Id {
        self.operand_after_jump(left, operator);
        let id = self.open(kind, 0);
        self.part(Part::Operator, operator);
        let left = self.nested_condition(left);
        let right = self.nested_condition(right);
        self.close(id, self.join(left, right))
    }

    fn range(
        &mut self,
        [inclusive, exclusive]: [Kind; 2],
        flags: u16,
        left: Option<Syn<'_>>,
        operator: Span,
        right: Option<Syn<'_>>,
        condition: bool,
    ) -> Id {
        let kind = if flags & EXCLUDE_END == 0 {
            inclusive
        } else {
            exclusive
        };
        if right.is_none() {
            self.since(RubyVersion(2, 6), "an endless range");
            if self.version.is_before_prism() && is_operand(&self.source[operator.end as usize..]) {
                self.since(PRISM, "an operator after an endless range");
            }
        }
        if left.is_none() {
            self.since(RubyVersion(2, 7), "a beginless range");
            if self.is_below_directive(operator) {
                self.differs
                    .get_or_insert("a directive above a beginless range");
            }
            if self.version.is_before_prism() && self.starts_indented_statement(operator) {
                self.since(PRISM, INDENTED_RANGE);
            }
        }
        let id = self.open(kind, 0);
        self.part(Part::Operator, operator);
        let mut span = operator;
        for (slot, side) in [left, right].into_iter().enumerate() {
            let Some(side) = side else { continue };
            self.flag(id, 1 << slot);
            let side = if condition {
                self.nested_condition(side)
            } else {
                self.node(side)
            };
            span = span.join(self.span(side));
        }
        self.close(id, span)
    }

    fn if_node(&mut self, node: prism::If<'_>) -> Id {
        let statements = node.statements();
        let subsequent = node.subsequent();
        let id = self.open(Kind::If, 0);
        let Some(keyword) = node.if_keyword_loc() else {
            let question = node.then_keyword_loc();
            self.part(Part::Question, question);
            let next = question.and_then(|it| self.source.get(it.end as usize));
            if next.is_some_and(|it| !it.is_ascii()) {
                self.since(
                    PRISM,
                    "a letter outside ASCII right after the `?` of a ternary",
                );
            }
            if let Some(Any::Else(e)) = subsequent.map(Syn::any) {
                self.part(Part::Colon, e.else_keyword_loc());
            }
            let condition = self.condition(node.predicate());
            self.child(id, 0, statements.map(Into::into));
            let if_false = self.if_false(id, 1, subsequent);
            let finish = if_false.unwrap_or(condition);
            return self.close(id, self.join(condition, finish));
        };
        self.part(Part::Keyword, keyword);
        if keyword.start != node.span().start {
            let condition = self.condition(node.predicate());
            let body = self.child(id, 0, statements.map(Into::into));
            let start = body.unwrap_or(condition);
            return self.close(id, self.join(start, condition));
        }
        // Prism gives an `elsif` with no `then` that of the branch above, unlike the parser gem.
        let is_own = |then: &Span| !self.version.is_before_prism() || then.start > keyword.start;
        let then = node.then_keyword_loc().filter(is_own).or_else(|| {
            let next = (statements.map(|n| n.span()))
                .or(subsequent.map(Syn::span))
                .or(node.end_keyword_loc())?;
            self.semicolon(node.predicate().span().end, Some(next.start))
        });
        let else_keyword = match subsequent.map(Syn::any) {
            Some(Any::If(n)) => n.if_keyword_loc(),
            Some(Any::Else(n)) => Some(n.else_keyword_loc()),
            _ => None,
        };
        let end = match self.slice(keyword) {
            b"elsif" => None,
            _ => node.end_keyword_loc(),
        };
        self.part(Part::Begin, then);
        self.part(Part::Else, else_keyword);
        self.part(Part::End, end);
        let condition = self.condition(node.predicate());
        let body = self.child(id, 0, statements.map(Into::into));
        let if_false = self.if_false(id, 1, subsequent);
        let finish = (end.or(self.end_of(if_false)).or(else_keyword))
            .or(self.end_of(body))
            .or(then)
            .unwrap_or(self.span(condition));
        self.close(id, keyword.join(finish))
    }

    fn if_false(&mut self, id: Id, slot: u8, node: Option<Syn<'_>>) -> Option<Id> {
        match node.map(Syn::any) {
            Some(Any::Else(n)) => self.child(id, slot, n.statements().map(Into::into)),
            _ => self.child(id, slot, node),
        }
    }

    fn unless(&mut self, node: prism::Unless<'_>) -> Id {
        let keyword = node.unless_keyword_loc();
        let statements = node.statements();
        let else_clause = node.else_clause();
        let id = self.open(Kind::If, 0);
        self.part(Part::Keyword, keyword);
        if keyword.start != node.span().start {
            let condition = self.condition(node.predicate());
            let body = self.child(id, 1, statements.map(Into::into));
            let start = body.unwrap_or(condition);
            return self.close(id, self.join(start, condition));
        }
        let end = node.end_keyword_loc();
        let then = node.then_keyword_loc().or_else(|| {
            let next = (statements.map(|n| n.span()))
                .or(else_clause.map(|n| n.span()))
                .or(end)?;
            self.semicolon(node.predicate().span().end, Some(next.start))
        });
        self.part(Part::Begin, then);
        self.part(Part::Else, else_clause.map(|n| n.else_keyword_loc()));
        self.part(Part::End, end);
        self.condition(node.predicate());
        self.child(
            id,
            0,
            else_clause.and_then(|n| n.statements()).map(Into::into),
        );
        self.child(id, 1, statements.map(Into::into));
        self.close(id, keyword.join(end.unwrap_or(node.span())))
    }

    #[allow(clippy::too_many_arguments)]
    fn loop_node(
        &mut self,
        [plain, post]: [Kind; 2],
        at: Span,
        keyword: Span,
        predicate: Syn<'_>,
        do_keyword: Option<Span>,
        statements: Option<prism::Statements<'_>>,
        end: Option<Span>,
    ) -> Id {
        if at.start != keyword.start {
            let only = statements.and_then(|s| s.body().first());
            let several = statements.is_some_and(|s| s.body().len() > 1);
            let kind = match only.map(Syn::any) {
                Some(Any::Begin(b)) if !several && b.begin_keyword_loc().is_some() => post,
                _ => plain,
            };
            let id = self.open(kind, 0);
            self.part(Part::Keyword, keyword);
            let condition = self.condition(predicate);
            let body = self.child(id, 0, statements.map(Into::into));
            return self.close(id, self.join(body.unwrap_or(condition), condition));
        }
        let begin = do_keyword.or_else(|| {
            let next = statements.map(|n| n.span()).or(end)?;
            self.semicolon(predicate.span().end, Some(next.start))
        });
        let id = self.open(plain, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        self.condition(predicate);
        self.child(id, 0, statements.map(Into::into));
        self.close(id, keyword.join(end.unwrap_or(at)))
    }

    fn for_loop(&mut self, node: prism::For<'_>) -> Id {
        let (keyword, end) = (node.for_keyword_loc(), node.end_keyword_loc());
        let begin = node.do_keyword_loc().or_else(|| {
            let next = node.statements().map_or(end, |n| n.span());
            self.semicolon(node.collection().span().end, Some(next.start))
        });
        let id = self.open(Kind::For, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::In, node.in_keyword_loc());
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        self.node(node.index());
        self.node(node.collection());
        self.child(id, 0, node.statements().map(Into::into));
        self.close(id, keyword.join(end))
    }

    fn case(
        &mut self,
        kind: Kind,
        keyword: Span,
        predicate: Option<Syn<'_>>,
        conditions: List<'_>,
        else_clause: Option<prism::Else<'_>>,
        end: Span,
    ) -> Id {
        let else_keyword = else_clause.map(|n| n.else_keyword_loc());
        let id = self.open(kind, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Else, else_keyword);
        self.part(Part::End, end);
        self.child(id, 0, predicate);
        self.all(conditions.iter());
        let else_body = else_clause.and_then(|n| n.statements()).map(Into::into);
        let else_body = self.child(id, 1, else_body);
        if kind == Kind::CaseMatch
            && else_body.is_none()
            && let Some(at) = else_keyword
        {
            self.leaf(Kind::EmptyElse, 0, at);
            self.flag(id, 1 << 1);
        }
        self.close(id, keyword.join(end))
    }

    fn when(&mut self, node: prism::When<'_>) -> Id {
        let keyword = node.when_keyword_loc();
        let statements = node.statements();
        let conditions = node.conditions();
        let then = node.then_keyword_loc().or_else(|| {
            let from = conditions.last()?.span().end;
            self.semicolon(from, statements.map(|n| n.span().start))
        });
        let id = self.open(Kind::When, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Begin, then);
        let run = self.all(conditions.iter());
        let body = self.child(id, 0, statements.map(Into::into));
        let finish = self.end_of(body.or(run.last)).unwrap_or(keyword);
        self.close(id, keyword.join(finish))
    }

    // --- patterns ---

    fn in_node(&mut self, node: prism::In<'_>) -> Id {
        let keyword = node.in_keyword_loc();
        let statements = node.statements();
        let pattern = node.pattern();
        let then = node.then_keyword_loc().or_else(|| {
            let from = pattern.span().end;
            self.semicolon(from, statements.map(|n| n.span().start))
        });
        let id = self.open(Kind::InPattern, 0);
        self.part(Part::Keyword, keyword);
        self.part(Part::Begin, then);
        let (guarded, guard) = match pattern.any() {
            Any::If(n) => {
                let at = n.if_keyword_loc().unwrap_or(n.span());
                let guard = (Kind::IfGuard, at, n.predicate());
                (n.statements().and_then(|s| s.body().first()), Some(guard))
            }
            Any::Unless(n) => {
                let guard = (Kind::UnlessGuard, n.unless_keyword_loc(), n.predicate());
                (n.statements().and_then(|s| s.body().first()), Some(guard))
            }
            _ => (None, None),
        };
        let outer = std::mem::replace(&mut self.in_pattern, true);
        let mut last = self.node(guarded.unwrap_or(pattern));
        self.in_pattern = outer;
        if let Some((kind, at, condition)) = guard {
            self.flag(id, 1);
            last = self.open(kind, 0);
            self.part(Part::Keyword, at);
            let condition = self.node(condition);
            self.close(last, at.join(self.span(condition)));
        }
        let body = self.child(id, 1, statements.map(Into::into));
        let finish = self.span(body.unwrap_or(last));
        self.close(id, keyword.join(finish))
    }

    fn match_pattern(&mut self, kind: Kind, value: Syn<'_>, at: Span, pattern: Syn<'_>) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Operator, at);
        let value = self.node(value);
        self.pattern_without_brackets(pattern);
        let outer = std::mem::replace(&mut self.in_pattern, true);
        let pattern = self.node(pattern);
        self.in_pattern = outer;
        self.close(id, self.join(value, pattern))
    }

    fn array_pattern(&mut self, node: prism::ArrayPattern<'_>) -> Id {
        let (begin, end) = (node.opening_loc(), node.closing_loc());
        let tail = node.rest().filter(|rest| is_implicit_rest(*rest));
        let rest = node.rest().filter(|_| tail.is_none());
        let items = (node.requireds().iter())
            .chain(rest)
            .chain(node.posts().iter());
        let kind = if tail.is_some() {
            Kind::ArrayPatternWithTail
        } else {
            Kind::ArrayPattern
        };
        let id = self.pattern(kind, node.constant(), begin, items, end);
        if let Some(tail) = tail.map(Syn::span) {
            // The trailing comma counts, unless there are brackets around it.
            let inner = match node.constant() {
                Some(_) => self.last_child(id),
                None if begin.is_some() && end.is_some() => return id,
                None => id,
            };
            let rec = &mut self.tree.nodes[inner as usize];
            rec.end = rec.end.max(tail.end);
        }
        id
    }

    /// The second child of a `const_pattern`.
    fn last_child(&self, id: Id) -> Id {
        self.tree.nodes[id as usize + 1].next
    }

    /// An array, hash or find pattern, inside a `const_pattern` when it has a
    /// constant: `Point(x:, y:)`.
    fn pattern<'p>(
        &mut self,
        kind: Kind,
        constant: Option<Syn<'_>>,
        begin: Option<Span>,
        items: impl Iterator<Item = Syn<'p>>,
        end: Option<Span>,
    ) -> Id {
        let Some(constant) = constant else {
            return self.collection(kind, begin, items, end);
        };
        let id = self.open(Kind::ConstPattern, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let constant = self.node(constant);
        let mut items = items.peekable();
        // An empty array pattern takes the delimiters; the others never do.
        let array = matches!(kind, Kind::ArrayPattern | Kind::ArrayPatternWithTail);
        if array && items.peek().is_none() {
            self.collection(kind, begin, items, end);
        } else {
            let inner = self.open(kind, 0);
            let run = self.all(items);
            match self.around(None, run, None) {
                Some(span) => self.close(inner, span),
                None => self.close_nowhere(inner, begin.unwrap_or(self.span(constant))),
            };
        }
        let start = self.span(constant);
        self.close(id, start.join(end.unwrap_or(start)))
    }

    // --- hashes ---

    fn assoc(&mut self, node: prism::Assoc<'_>) -> Id {
        let (key, value) = (node.key(), node.value());
        if let Any::Implicit(value) = value.any() {
            if !self.in_pattern {
                self.since(RubyVersion(3, 1), "a hash value left out");
            }
            return self.implicit_assoc(key, value.value());
        }
        if let Some(operator) = node.operator_loc() {
            return self.binary(Kind::Pair, key, operator, value);
        }
        match key.any() {
            Any::Symbol(symbol) => {
                let (Some(begin), Some(end)) = (symbol.opening_loc(), symbol.closing_loc()) else {
                    return self.labelled(symbol, |lower| lower.node(value));
                };
                let id = self.open(Kind::Pair, 0);
                self.since(RubyVersion(2, 2), "a label in quotes");
                let (quote, colon) = quote_and_colon(end);
                self.part(Part::Operator, colon);
                let content = (symbol.unescaped(), symbol.content_loc());
                self.delimited(Kind::Dsym, begin, content, quote, quote);
                let value = self.node(value);
                self.close(id, begin.join(self.span(value)))
            }
            Any::InterpolatedSymbol(symbol) => {
                let (Some(begin), Some(end)) = (symbol.opening_loc(), symbol.closing_loc()) else {
                    unreachable!("a label without quotes");
                };
                let id = self.open(Kind::Pair, 0);
                self.since(RubyVersion(2, 2), "a label in quotes");
                let (quote, colon) = quote_and_colon(end);
                self.part(Part::Operator, colon);
                let dsym = self.open(Kind::Dsym, 0);
                self.part(Part::Begin, begin);
                self.part(Part::End, quote);
                let run = self.all(symbol.parts().iter());
                self.close(dsym, begin.join(quote));
                self.collapse(dsym, run, Kind::Sym);
                let value = self.node(value);
                self.close(id, begin.join(self.span(value)))
            }
            _ => unreachable!("a pair without an operator has a label"),
        }
    }

    /// `foo: value`
    fn labelled(&mut self, key: prism::Symbol<'_>, value: impl FnOnce(&mut Self) -> Id) -> Id {
        let label = key.span();
        let id = self.open(Kind::Pair, 0);
        self.part(Part::Operator, Span::new(label.end - 1, label.end));
        let name = self.text(key.unescaped());
        self.leaf(Kind::Sym, name, before_colon(label));
        let value = value(self);
        self.close(id, label.join(self.span(value)))
    }

    /// `{ foo: }`, as a value or as a pattern.
    fn implicit_assoc(&mut self, key: Syn<'_>, value: Syn<'_>) -> Id {
        if self.in_pattern {
            return self.match_hash_var(key, value);
        }
        let Any::Symbol(key) = key.any() else {
            unreachable!("only a plain label can omit its value");
        };
        let at = key.content_loc();
        self.labelled(key, |lower| match value.any() {
            Any::Call(call) => {
                let at = call.message_loc().unwrap_or(at);
                let id = lower.open(Kind::Send, lower.name(call.name()));
                lower.part(Part::Selector, at);
                lower.close(id, at)
            }
            Any::ConstantRead(constant) => {
                lower.variable(Kind::Const, lower.name(constant.name()), at)
            }
            Any::LocalVariableRead(local) => {
                lower.variable(Kind::Lvar, lower.name(local.name()), at)
            }
            _ => lower.variable(Kind::Lvar, lower.it, at),
        })
    }

    fn match_hash_var(&mut self, key: Syn<'_>, target: Syn<'_>) -> Id {
        let at = key.span();
        let name_at = match key.any() {
            Any::Symbol(key) => match key.opening_loc() {
                Some(_) => key.content_loc(),
                None => before_colon(at),
            },
            Any::InterpolatedSymbol(key) => match key.parts().first().map(Syn::any) {
                Some(Any::String(part)) => part.content_loc(),
                _ => at,
            },
            _ => unreachable!("a pattern key is a symbol"),
        };
        if name_at.start > at.start && !self.slice(name_at).is_ascii() {
            self.since(PRISM, "a variable in quotes with a letter outside ASCII");
        }
        let name = self.variable_name(target);
        let id = self.open(Kind::MatchVar, name);
        self.part(Part::Name, name_at);
        self.close(id, at)
    }

    // --- literals ---

    fn number(&mut self, kind: Kind, number: Number, at: Span) -> Id {
        let data = self.tree.numbers.len() as u32;
        self.tree.numbers.push(number);
        let id = self.open(kind, data);
        if matches!(self.source[at.start as usize], b'+' | b'-') {
            self.part(Part::Operator, Span::new(at.start, at.start + 1));
        }
        self.close(id, at)
    }

    fn array(&mut self, node: prism::Array<'_>) -> Id {
        let (begin, end) = (node.opening_loc(), node.closing_loc());
        let opening = self.opening(begin);
        let percent = matches!(opening, [b'%', b'w' | b'W' | b'i' | b'I', ..]);
        if !percent {
            return self.collection(Kind::Array, begin, node.elements().iter(), end);
        }
        let id = self.open(Kind::Array, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let mut run = Run::default();
        for element in node.elements().iter() {
            match element.any() {
                Any::String(n) => {
                    self.content(n.unescaped(), n.content_loc(), opening, &mut run);
                }
                Any::InterpolatedString(n) => {
                    let (begin, end) = (n.opening_loc(), n.closing_loc());
                    run.push(self.interpolated(Kind::Dstr, begin, n.parts(), opening, end));
                }
                _ => run.push(self.node(element)),
            }
        }
        self.close_around(id, begin, run, end)
    }

    fn str(&mut self, value: &[u8], at: Span) -> Id {
        let value = self.text(value);
        self.leaf(Kind::Str, value, at)
    }

    /// A string's contents: one node, or one for each line.
    fn content(&mut self, value: &[u8], at: Span, opening: &[u8], run: &mut Run) {
        if !self.has_newline(at) {
            run.push(self.str(value, at));
            return;
        }
        for (value, at) in split_lines(value, self.slice(at), at.start, opening) {
            run.push(self.str(&value, at));
        }
    }

    /// Turns a string or symbol with one plain part into a single leaf.
    fn collapse(&mut self, id: Id, run: Run, kind: Kind) {
        let Some(only) = run.first.filter(|_| run.is_one()) else {
            return;
        };
        let child = self.tree.nodes[only as usize];
        if child.kind != Kind::Str {
            return;
        }
        self.tree
            .parts
            .truncate(self.tree.part_starts[only as usize] as usize);
        self.tree.part_starts.truncate(only as usize);
        self.tree.nodes.truncate(only as usize);
        let rec = &mut self.tree.nodes[id as usize];
        rec.kind = kind;
        rec.data = child.data;
        rec.next = only;
    }

    /// The kind a string of this kind has when it is a single leaf.
    fn collapsed(kind: Kind) -> Option<Kind> {
        match kind {
            Kind::Dstr => Some(Kind::Str),
            Kind::Dsym => Some(Kind::Sym),
            _ => None,
        }
    }

    /// A string, symbol or command without interpolation.
    fn delimited(
        &mut self,
        kind: Kind,
        begin: Span,
        (value, at): (&[u8], Span),
        end: Span,
        last: Span,
    ) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        // `""` has an empty part, where `:""` and two backticks have none.
        let mut run = Run::default();
        if kind == Kind::Dstr || !at.is_empty() {
            self.content(value, at, self.slice(begin), &mut run);
        }
        self.close(id, begin.join(last));
        if let Some(single) = Self::collapsed(kind) {
            self.collapse(id, run, single);
        }
        id
    }

    fn interpolated(
        &mut self,
        kind: Kind,
        begin: Option<Span>,
        parts: List<'_>,
        opening: &[u8],
        end: Option<Span>,
    ) -> Id {
        let id = self.open(kind, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        let run = match begin {
            // The parser gem has one part for a word, whatever lines it is on.
            None if self.version.is_before_prism() => self.word_parts(parts),
            _ => self.parts(parts, opening),
        };
        self.close_around(id, begin, run, end);
        if let Some(single) = Self::collapsed(kind) {
            self.collapse(id, run, single);
        }
        id
    }

    fn word_parts(&mut self, parts: List<'_>) -> Run {
        let mut run = Run::default();
        for part in parts.iter() {
            run.push(match part.any() {
                Any::String(n) if n.opening_loc().is_none() => {
                    self.str(n.unescaped(), n.content_loc())
                }
                _ => self.node(part),
            });
        }
        run
    }

    fn parts(&mut self, parts: List<'_>, opening: &[u8]) -> Run {
        let mut run = Run::default();
        for part in parts.iter() {
            match part.any() {
                Any::String(n) if n.opening_loc().is_none() => {
                    self.content(n.unescaped(), n.content_loc(), opening, &mut run);
                }
                _ => run.push(self.node(part)),
            }
        }
        run
    }

    fn string(&mut self, node: prism::String<'_>) -> Id {
        let content = (node.unescaped(), node.content_loc());
        let Some(begin) = node.opening_loc() else {
            if !self.has_newline(content.1) {
                return self.str(content.0, content.1);
            }
            let id = self.open(Kind::Dstr, 0);
            let mut run = Run::default();
            self.content(content.0, content.1, b"", &mut run);
            self.close_around(id, None, run, None);
            self.collapse(id, run, Kind::Str);
            return id;
        };
        let opening = self.slice(begin);
        let Some(end) = node.closing_loc() else {
            // `?a`
            let value = self.text(content.0);
            let id = self.open(Kind::Str, value);
            self.part(Part::Begin, begin);
            return self.close(id, node.span());
        };
        if is_heredoc(opening) {
            return self.plain_heredoc(Kind::Dstr, begin, content.0, content.1, end);
        }
        if opening == b"%\n" && self.source[end.end as usize..].starts_with(b"__END__") {
            self.since(PRISM, "an `__END__` after a string between newlines");
        }
        if opening.starts_with(b"%") && content.0.is_empty() {
            let id = self.open(Kind::Dstr, 0);
            self.part(Part::Begin, begin);
            self.part(Part::End, end);
            return self.close(id, begin.join(end));
        }
        if !self.has_newline(content.1) {
            // The common case, without the detour through `dstr`.
            let value = self.text(content.0);
            let id = self.open(Kind::Str, value);
            self.part(Part::Begin, begin);
            self.part(Part::End, end);
            return self.close(id, begin.join(end));
        }
        self.delimited(Kind::Dstr, begin, content, end, end)
    }

    /// `a = b:c`, where the parser gem reads a label. After some names it doesn't, as in
    /// `puts:a`, but that isn't worth a rule.
    fn symbol_after_name(&mut self, begin: Option<Span>) {
        let Some(begin) = begin.filter(|_| self.version.is_before_prism()) else {
            return;
        };
        let before = self.slice(Span::new(0, begin.start));
        let before = before
            .strip_suffix(b"?")
            .or(before.strip_suffix(b"!"))
            .unwrap_or(before);
        let is_other = |byte: &u8| !(byte.is_ascii_alphanumeric() || *byte == b'_' || *byte > 127);
        let start = before.iter().rposition(is_other).map_or(0, |at| at + 1);
        // The first word of the file can't be in a place for a label.
        let is_first = before[..start].trim_ascii().is_empty();
        if start < before.len() && !is_first {
            self.since(PRISM, "a symbol right after a name");
        }
    }

    fn symbol(&mut self, node: prism::Symbol<'_>, at: Span) -> Id {
        self.symbol_after_name(node.opening_loc());
        if let (Some(begin), Some(end)) = (node.opening_loc(), node.closing_loc()) {
            let content = (node.unescaped(), node.content_loc());
            return self.delimited(Kind::Dsym, begin, content, end, end);
        }
        let name = self.text(node.unescaped());
        let id = self.open(Kind::Sym, name);
        if node.opening_loc().is_some() {
            if self.slice(at).starts_with(b":\\") {
                self.since(PRISM, "a continued line after the `:` of a symbol");
            }
            self.part(Part::Begin, Span::new(at.start, at.start + 1));
        }
        self.close(id, at)
    }

    /// RuboCop has the newline of the statement above on the directive's line, which it
    /// then takes for one with code.
    fn is_below_directive(&self, operator: Span) -> bool {
        let mut lines = self.source[..operator.start as usize].rsplit(|&byte| byte == b'\n');
        let starts_line = lines
            .next()
            .is_some_and(|line| line.trim_ascii().is_empty());
        let above = lines.next().unwrap_or_default().trim_ascii_start();
        starts_line && above.starts_with(b"#") && memchr::memmem::find(above, b"rubocop:").is_some()
    }

    fn regexp(&mut self, begin: Span, value: &[u8], at: Span, closing: Span) -> Id {
        let (id, end) = self.open_regexp(begin, closing);
        if !at.is_empty() {
            let code = self.slice(at);
            let value = match self.version.is_before_prism() && has_escape_beyond_ascii(code) {
                true => &*with_escapes(value, code),
                false => value,
            };
            self.content(value, at, self.slice(begin), &mut Run::default());
        }
        self.close_regexp(id, begin, end, closing)
    }

    fn interpolated_regexp(&mut self, begin: Span, parts: List<'_>, closing: Span) -> Id {
        if self.is_invalid_regexp(parts, closing) {
            self.differs.get_or_insert("an invalid regexp");
        }
        let (id, end) = self.open_regexp(begin, closing);
        let inside = self.slice(Span::new(begin.end, end.start));
        if self.version.is_before_prism() && has_escape_beyond_ascii(inside) {
            self.since(PRISM, "an escape beyond ASCII next to an interpolation");
        }
        self.parts(parts, self.slice(begin));
        self.close_regexp(id, begin, end, closing)
    }

    /// RuboCop compiles a regexp of which it knows all the text, and takes a mistake in it
    /// for one of syntax. Ruby finds that only when it runs.
    fn is_invalid_regexp(&self, parts: List<'_>, closing: Span) -> bool {
        let mut text = Vec::new();
        if !parts
            .iter()
            .all(|part| self.add_static_text(part, &mut text))
        {
            return false;
        }
        let mut code = vec![b'/'];
        let mut is_escaped = false;
        for (at, &byte) in text.iter().enumerate() {
            let is_special = match byte {
                b'/' => true,
                b'#' => matches!(text.get(at + 1), Some(b'{' | b'@' | b'$')),
                _ => false,
            };
            if is_special && !is_escaped {
                code.push(b'\\');
            }
            is_escaped = byte == b'\\' && !is_escaped;
            code.push(byte);
        }
        code.push(b'/');
        code.extend(&self.source[closing.start as usize + 1..closing.end as usize]);
        let options = prism::Options {
            version: self.version.grammar(),
            lock_encoding: true,
        };
        prism::Parsed::new(&code, &options, None)
            .errors()
            .next()
            .is_some()
    }

    /// `static_string` of the parser gem's builder. `false` if only Ruby knows the text.
    fn add_static_text(&self, part: Syn<'_>, text: &mut Vec<u8>) -> bool {
        let inside = match part.any() {
            Any::String(n) => {
                text.extend(n.unescaped());
                return true;
            }
            Any::SourceFile(_) => {
                text.extend(self.path.as_bytes());
                return true;
            }
            Any::EmbeddedStatements(n) => n.statements(),
            Any::Parentheses(n) => match n.body().map(Syn::any) {
                Some(Any::Statements(body)) => Some(body),
                Some(_) => return false,
                None => None,
            },
            _ => return false,
        };
        let mut inside = inside.into_iter().flat_map(|body| body.body().iter());
        inside.all(|part| self.add_static_text(part, text))
    }

    fn open_regexp(&mut self, begin: Span, closing: Span) -> (Id, Span) {
        let end = Span::new(closing.start, closing.start + 1);
        let id = self.open(Kind::Regexp, 0);
        self.part(Part::Begin, begin);
        self.part(Part::End, end);
        (id, end)
    }

    fn close_regexp(&mut self, id: Id, begin: Span, end: Span, closing: Span) -> Id {
        let options = Span::new(end.end, closing.end);
        let mut letters = self.slice(options).to_vec();
        letters.sort_unstable();
        letters.dedup();
        let letters = self.text(&letters);
        self.leaf(Kind::Regopt, letters, options);
        self.close(id, begin.join(closing))
    }

    // --- heredocs ---

    fn plain_heredoc(
        &mut self,
        kind: Kind,
        begin: Span,
        value: &[u8],
        at: Span,
        closing: Span,
    ) -> Id {
        let (id, body, end) = self.open_heredoc(kind, begin, closing);
        let mut run = Run::default();
        self.heredoc_content(value, at, self.slice(begin), &mut run);
        self.close_heredoc(id, begin, body, run, None, end)
    }

    fn heredoc(&mut self, kind: Kind, begin: Span, parts: List<'_>, closing: Span) -> Id {
        let (id, body, end) = self.open_heredoc(kind, begin, closing);
        let opening = self.slice(begin);
        // A dedented body starts at its first line's indentation, which only a
        // plain first part includes by itself.
        let from = match parts.first().map(|part| (part.span(), part.any())) {
            Some((_, Any::String(_))) | None => None,
            Some((at, _)) if opening.starts_with(b"<<~") => {
                let before = self.slice(Span::new(0, at.start));
                Some(memchr::memrchr(b'\n', before).map_or(0, |i| i as u32 + 1))
            }
            Some(_) => None,
        };
        let mut run = Run::default();
        for part in parts.iter() {
            match part.any() {
                Any::String(n) => {
                    self.heredoc_content(n.unescaped(), n.content_loc(), opening, &mut run);
                }
                _ => run.push(self.node(part)),
            }
        }
        self.close_heredoc(id, begin, body, run, from, end)
    }

    fn open_heredoc(&mut self, kind: Kind, begin: Span, closing: Span) -> (Id, usize, Span) {
        if self.slice(begin).starts_with(b"<<~") {
            self.since(RubyVersion(2, 3), "`<<~`");
        }
        let text = self.slice(closing).trim_ascii_end();
        let rest = &self.source[begin.end as usize..];
        let line = rest.split(|&byte| byte == b'\n').next();
        let continued = line.and_then(|line| line.strip_suffix(b"\\"));
        if continued.is_some_and(ends_in_name) {
            // The parser gem takes the heredoc's text for code as well.
            self.since(
                PRISM,
                "a name that ends a continued line above a heredoc's text",
            );
        }
        if self.version.is_before_prism() && !matches!(self.slice(begin).get(2), Some(b'-' | b'~'))
        {
            // The parser gem ends the heredoc there.
            let body = self.slice(Span::new(begin.end, closing.start));
            let mut lines = body.split(|&byte| byte == b'\n').skip(1);
            if lines.any(|line| line.trim_ascii() == text) {
                self.since(PRISM, "an indented line like the end of its heredoc");
            }
        }
        if self.source[closing.end as usize..].starts_with(b"=begin") {
            self.since(PRISM, "a `=begin` comment right after a heredoc");
        }
        let end = Span::new(closing.start, closing.start + text.len() as u32);
        let id = self.open(kind, 0);
        self.tree.heredocs.push(super::NodeId(id));
        let body = self.tree.parts.len();
        self.part(Part::HeredocBody, begin);
        self.part(Part::HeredocEnd, end);
        (id, body, end)
    }

    /// Whether the line before has nothing but a backslash.
    fn follows_escaped_newline(&self, at: u32) -> bool {
        let line = self.source[..at as usize].strip_suffix(b"\\\n");
        line.is_some_and(|line| {
            let blanks = line.iter().rev();
            let mut before = blanks.skip_while(|byte| matches!(byte, b' ' | b'\t'));
            before.next() == Some(&b'\n')
        })
    }

    fn close_heredoc(
        &mut self,
        id: Id,
        begin: Span,
        body: usize,
        run: Run,
        from: Option<u32>,
        end: Span,
    ) -> Id {
        let mut span = self.around(None, run, None).unwrap_or(end.at_start());
        if let Some(from) = from {
            span.start = from;
        }
        if self.version.is_before_prism() {
            // The last line may have another heredoc, whose lines are below it.
            span.end = span.end.max(end.start);
            let has_end = memchr::memmem::find(self.slice(span), b"\n__END__\n").is_some()
                || self.slice(span).starts_with(b"__END__\n");
            if has_end && self.code_end <= span.start {
                // The parser gem has the last token where the heredoc ends.
                self.since(PRISM, "an `__END__` in the heredoc that ends the code");
            }
        }
        self.tree.parts[body].span = span;
        if self.version.is_before_prism() && self.follows_escaped_newline(span.start) {
            self.since(PRISM, "a heredoc that starts with an escaped newline");
        }
        self.close(id, begin);
        if from.is_none()
            && let Some(single) = Self::collapsed(self.tree.nodes[id as usize].kind)
        {
            self.collapse(id, run, single);
        }
        id
    }

    fn heredoc_content(&mut self, value: &[u8], at: Span, opening: &[u8], run: &mut Run) {
        if !self.has_newline(at) {
            self.heredoc_line(value, at, run);
            return;
        }
        for (value, at) in split_lines(value, self.slice(at), at.start, opening) {
            self.heredoc_line(&value, at, run);
        }
    }

    /// Adds to the last line until it has its newline.
    fn heredoc_line(&mut self, value: &[u8], at: Span, run: &mut Run) {
        if value.is_empty() {
            return;
        }
        if let Some(last) = run.last
            && self.tree.nodes[last as usize].kind == Kind::Str
        {
            let data = self.tree.nodes[last as usize].data;
            let before = self.tree.text_bytes(self.source, data);
            if !before.ends_with(b"\n") {
                let joined = [before, value].concat();
                let text = self.text(&joined);
                let rec = &mut self.tree.nodes[last as usize];
                rec.data = text;
                rec.start = rec.start.min(at.start);
                rec.end = rec.end.max(at.end);
                return;
            }
        }
        run.push(self.str(value, at));
    }
}

fn before_colon(label: Span) -> Span {
    Span::new(label.start, label.end - 1)
}

/// The two characters of `":`.
fn quote_and_colon(end: Span) -> (Span, Span) {
    (
        Span::new(end.end - 2, end.end - 1),
        Span::new(end.end - 1, end.end),
    )
}
