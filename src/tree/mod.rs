//! The parser-gem-shaped tree cops see. Only this module may name Prism.

mod dump;
mod kind;
mod last_token;
mod lower;
mod node;
mod number;
mod prism;
mod strings;
mod views;

pub use dump::dump;
pub use kind::Kind;
pub(crate) use kind::Shape;
pub use node::{Children, Descendants, Literal, Node, Slot, Slots};

use crate::source::{ByKind, Comment, Source, Span, Token, TokenKind, is_blank};
use std::collections::HashMap;
use std::sync::OnceLock;

/// A node's place in its file. Per-file state keeps these, not `Node`s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    pub(crate) fn index(self) -> u32 {
        self.0
    }
}

/// A named piece of a node's source, as in RuboCop's `node.loc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
#[repr(u8)]
pub enum Part {
    Keyword,
    /// An opening delimiter, or the `then`, `do` or `;` that opens a body.
    Begin,
    End,
    Else,
    Selector,
    Dot,
    Operator,
    Name,
    HeredocBody,
    HeredocEnd,
    /// The `?` of a ternary.
    Question,
    /// The `:` of a ternary.
    Colon,
    /// The `::` of a constant.
    DoubleColon,
    /// The `in` of a `for`.
    In,
    /// The `=>` of a `rescue`.
    Assoc,
    /// The `=` of an endless method.
    Assignment,
}

/// A Ruby grammar Prism knows. Older targets are parsed as 3.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct RubyVersion(pub u8, pub u8);

impl RubyVersion {
    /// Whether RuboCop reads it with the parser gem's own lexer.
    pub fn is_before_prism(self) -> bool {
        self < RubyVersion(3, 3)
    }

    fn grammar(self) -> &'static str {
        match self {
            RubyVersion(..=2, _) | RubyVersion(3, ..=3) => "3.3",
            RubyVersion(3, 4) => "3.4",
            RubyVersion(3, _) | RubyVersion(4, 0) => "4.0",
            _ => "4.1",
        }
    }
}

/// What the parser says about a file, besides its tree.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagnostic {
    /// Prism's name for it, such as `string_literal_eof`.
    pub kind: String,
    pub message: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Syntax(Vec<Diagnostic>),
    /// Nested past `MAX_DEPTH`: only RuboCop can lint this file.
    TooDeep,
}

/// Lowering recurses, so this bounds its stack: under half of a 2 MB thread.
/// Unoptimized frames are several times larger. Real code nests a few dozen deep.
pub(crate) const MAX_DEPTH: u32 = if cfg!(debug_assertions) { 120 } else { 1_000 };

const NONE: u32 = u32::MAX;

/// 24 bytes. Children of `i` start at `i + 1`; each one's `next` is the next
/// sibling, up to `i`'s own `next`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
struct Rec {
    start: u32,
    end: u32,
    parent: u32,
    next: u32,
    /// An index into `texts` or `numbers`, or a count, as the kind's shape says.
    data: u32,
    kind: Kind,
    /// Which optional children exist, and in the top bits, `NO_SPAN` and `NAMED`.
    flags: u8,
}

const _: () = assert!(size_of::<Rec>() == 24);

/// Set on a node RuboCop gives no range.
const NO_SPAN: u8 = 1 << 7;
/// Set when a `NameOrNil` or `NameIfAny` has its name.
const NAMED: u8 = 1 << 6;

#[derive(Clone, Copy, Debug)]
struct PartRec {
    part: Part,
    span: Span,
}

/// A name or a string's contents.
#[derive(Clone, Copy, Debug)]
enum Text {
    /// Verbatim in the source.
    Source(Span),
    /// In `Ast::strings`.
    Made(Span),
    /// In `Ast::bytes`: not valid UTF-8.
    Bytes(Span),
}

#[derive(Clone, Copy, Debug)]
enum Number {
    Int(i64),
    /// A literal no machine number holds, or a rational or complex one.
    Written,
    Float(f64),
}

#[derive(Default)]
struct Tree {
    nodes: Vec<Rec>,
    /// Where each node's parts start, in step with `nodes`, and then where the last
    /// one's end.
    part_starts: Vec<u32>,
    parts: Vec<PartRec>,
    /// The nodes that are heredocs, in order.
    heredocs: Vec<NodeId>,
    /// The `Kind::Block`s, in order.
    blocks: Vec<NodeId>,
    texts: Vec<Text>,
    /// How many of `texts` are names, which come first. The rest are literals.
    name_count: u32,
    strings: String,
    bytes: Vec<u8>,
    numbers: Vec<Number>,
}

impl Tree {
    fn clear(&mut self) {
        self.nodes.clear();
        self.part_starts.clear();
        self.parts.clear();
        self.heredocs.clear();
        self.blocks.clear();
        self.texts.clear();
        self.strings.clear();
        self.bytes.clear();
        self.numbers.clear();
        self.name_count = 0;
    }

    fn text_bytes<'t>(&'t self, source: &'t [u8], index: u32) -> &'t [u8] {
        let range = |span: Span| span.start as usize..span.end as usize;
        match self.texts[index as usize] {
            Text::Source(span) => &source[range(span)],
            Text::Made(span) => &self.strings.as_bytes()[range(span)],
            Text::Bytes(span) => &self.bytes[range(span)],
        }
    }
}

/// `a == b` for two names of one length. A call to `memcmp` costs several times
/// as much for names as short as most are.
#[inline]
fn is_same(a: &[u8], b: &[u8]) -> bool {
    fn ends<const N: usize>(a: &[u8], b: &[u8]) -> bool {
        a.first_chunk::<N>() == b.first_chunk::<N>() && a.last_chunk::<N>() == b.last_chunk::<N>()
    }
    match a.len() {
        0..4 => a.iter().eq(b),
        4..8 => ends::<4>(a, b),
        8..=16 => ends::<8>(a, b),
        _ => a == b,
    }
}

/// One file, parsed. Reuse it from file to file: its buffers keep their size.
#[derive(Default)]
pub struct Ast {
    source: Source,
    version: RubyVersion,
    differs: Option<&'static str>,
    tree: Tree,
    comment_spans: Vec<Span>,
    comments: OnceLock<Vec<Comment>>,
    /// Collected during the parse, or else by another one on first use.
    tokens: OnceLock<Vec<Token>>,
    tokens_by_kind: OnceLock<ByKind>,
    /// The last file's, for its memory.
    old_tokens: Vec<Token>,
    warnings: Vec<Diagnostic>,
    scopes: OnceLock<crate::scopes::Table>,
    statements: OnceLock<HashMap<u32, (NodeId, u32)>>,
}

impl Ast {
    /// Parses a file, replacing what was here. Say whether its tokens will be
    /// wanted: collecting them now is much cheaper than later.
    ///
    /// # Errors
    /// When the source is invalid, or nested too deeply. The source, comments
    /// and tokens are usable even so; the tree is empty.
    pub fn parse(
        &mut self,
        source: Source,
        version: RubyVersion,
        tokens: bool,
    ) -> Result<(), ParseError> {
        self.clear();
        self.source = source;
        self.version = version;
        let result = self.read(tokens);
        if result.is_err() {
            self.tree.clear();
        }
        result
    }

    /// Parses a piece of code. What RuboCop's parser reads differently is an error, like
    /// what it rejects. The path is what `__FILE__` is in it.
    pub(crate) fn of(path: &str, code: String, version: RubyVersion) -> Result<Self, ParseError> {
        let mut ast = Self::default();
        ast.parse(Source::of(path, code), version, false)?;
        match ast.differs {
            None | Some(lower::INDENTED_RANGE | lower::BARE_BACKSLASH) => Ok(ast),
            Some(_) => Err(ParseError::Syntax(Vec::new())),
        }
    }

    pub(crate) fn version(&self) -> RubyVersion {
        self.version
    }

    /// Code of which RuboCop has another tree, or none. Below Ruby 3.3 it uses an older
    /// parser.
    pub(crate) fn differs(&self) -> Option<&'static str> {
        self.differs
    }

    /// The names in this file, for tables that `Node::name_index` indexes.
    pub(crate) fn name_count(&self) -> usize {
        self.tree.name_count as usize
    }

    fn clear(&mut self) {
        self.tree.clear();
        self.differs = None;
        self.comment_spans.clear();
        self.comments = OnceLock::new();
        self.tokens_by_kind = OnceLock::new();
        if let Some(mut tokens) = self.tokens.take() {
            tokens.clear();
            self.old_tokens = tokens;
        }
        self.warnings.clear();
        self.scopes = OnceLock::new();
        self.statements = OnceLock::new();
    }

    /// The file's variables, worked out on first use.
    pub(crate) fn scope_table(&self) -> &crate::scopes::Table {
        self.scopes.get_or_init(|| crate::scopes::Table::of(self))
    }

    /// Of the nodes that start on a line, the one that ends on the last line, without
    /// heredocs. The outermost, if there are several.
    pub(crate) fn statement_on(&self, line: u32) -> Option<Node<'_>> {
        let statements = self.statements.get_or_init(|| {
            let mut statements: HashMap<u32, (NodeId, u32)> = HashMap::new();
            let nodes = self.root().into_iter().flat_map(Node::each_node);
            for node in nodes.filter(|node| node.has_span() && node.kind() != Kind::Begin) {
                let last = node.last_line();
                let longest = statements.entry(node.first_line());
                let longest = longest.or_insert((node.id(), last));
                if last > longest.1 {
                    *longest = (node.id(), last);
                }
            }
            statements
        });
        let (id, _) = statements.get(&line)?;
        Some(Node::new(self, *id))
    }

    fn options(&self) -> prism::Options {
        prism::Options {
            version: self.version.grammar(),
            lock_encoding: !self.source.is_binary(),
        }
    }

    fn read(&mut self, tokens: bool) -> Result<(), ParseError> {
        let options = self.options();
        let bytes = self.source.text().as_bytes();
        let mut collected = tokens.then(|| std::mem::take(&mut self.old_tokens));
        let parsed = prism::Parsed::new(bytes, &options, collected.as_mut());
        if let Some(mut collected) = collected {
            self.tidy_tokens(&mut collected);
            self.tokens = OnceLock::from(collected);
        }
        self.comment_spans.extend(parsed.comments());
        // Prism reads a heredoc before the rest of the line that it starts on.
        self.comment_spans.sort_unstable_by_key(|span| span.start);
        for index in 0..self.comment_spans.len() {
            self.comment_spans[index] = self.whole_comment(self.comment_spans[index]);
        }
        let keep = |problem: prism::Problem| Diagnostic {
            kind: problem.kind.to_owned(),
            message: problem.message.to_owned(),
            // Prism may point to some of a character's bytes.
            span: self.source.whole_characters(problem.span),
        };
        self.warnings.extend(parsed.warnings().map(keep));
        let result = if self.version.is_before_prism() && self.source.has_indented_end_marker() {
            // The parser gem ends the code there, perhaps before what would be an error.
            self.differs = Some("an `__END__` after a space or a continued line");
            Ok(())
        } else if parsed.has_errors() {
            Err(ParseError::Syntax(parsed.errors().map(keep).collect()))
        } else {
            lower::lower(&parsed, &self.source, self.version, &mut self.tree)
                .map(|differs| self.differs = differs)
        };
        drop(parsed);
        if self.source.has_end_marker() {
            let last = self.last_token_start();
            self.source.set_data(last);
        }
        result
    }

    /// Parses without lowering, to measure the parse alone.
    pub(crate) fn parse_only(source: &Source, version: RubyVersion) -> u32 {
        let options = prism::Options {
            version: version.grammar(),
            lock_encoding: true,
        };
        prism::Parsed::new(source.text().as_bytes(), &options, None).constant_count()
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    /// The outermost node. An empty file has none.
    pub fn root(&self) -> Option<Node<'_>> {
        (!self.tree.nodes.is_empty()).then(|| self.node(NodeId(0)))
    }

    /// # Panics
    /// If the id came from another file.
    pub fn node(&self, id: NodeId) -> Node<'_> {
        assert!(
            (id.0 as usize) < self.tree.nodes.len(),
            "a node of another file"
        );
        Node::new(self, id)
    }

    pub fn len(&self) -> usize {
        self.tree.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tree.nodes.is_empty()
    }

    fn tidy_tokens(&self, tokens: &mut Vec<Token>) {
        let bytes = self.source.text().as_bytes();
        if !self.version.is_before_prism() {
            prism::join_continued_text(bytes, tokens);
        }
        let only_integers = !self.version.is_before_prism();
        prism::split_signs(bytes, only_integers, tokens);
        prism::tidy_tokens(bytes, tokens);
        if self.version.is_before_prism() {
            for token in tokens.iter_mut().filter(|it| it.kind == TokenKind::Comment) {
                token.span = self.whole_comment(token.span);
            }
        }
    }

    /// The parser gem has the `\r` of `# a\r\r\n` that is left of the line's end in the comment.
    fn whole_comment(&self, at: Span) -> Span {
        let text = self.source.text();
        let is_cut = self.version.is_before_prism()
            && text[at.end as usize..].starts_with("\r\n")
            && text[at.start as usize..].starts_with('#');
        Span::new(at.start, at.end + u32::from(is_cut))
    }

    /// Whether RuboCop has a token that starts on this line and isn't a comment.
    fn has_token_on(&self, line: u32) -> bool {
        let tokens = self.tokens();
        let at = self.source.line_span(line);
        let first = tokens.partition_point(|token| token.span.start < at.start);
        let on_line = tokens[first..].iter();
        let on_line = on_line.take_while(|token| token.span.start <= at.end);
        // The quote that ends a string, all of which is one token for RuboCop.
        let is_end_of_token = match tokens[..first] {
            [.., begin, content] if content.kind == TokenKind::StringContent => {
                let mut lines = self.source.slice(content).split_inclusive('\n');
                self.source.slice(begin) == "\""
                    && lines
                        .all(|line| !line.ends_with('\n') || prism::is_continued(line.as_bytes()))
            }
            _ => false,
        };
        on_line.enumerate().any(|(index, token)| {
            let is_rest = index == 0 && is_end_of_token && token.kind == TokenKind::StringEnd;
            token.kind != TokenKind::Comment && !is_rest
        })
    }

    /// In source order.
    pub fn comments(&self) -> &[Comment] {
        self.comments.get_or_init(|| {
            // Such a string ends with a newline, which then doesn't end the statement.
            let has_newline_delimiter = self.source.text().contains("%\n");
            let comment = |&span: &Span| {
                let line = self.source.line(span.start);
                let before = Span::new(self.source.line_span(line).start, span.start);
                let before = self.source.slice(before);
                let above = self.source.line_text(line - 1);
                let may_share_newline =
                    has_newline_delimiter || above.ends_with('\\') || above.starts_with("=end");
                Comment {
                    span,
                    line,
                    own_line: is_blank(before),
                    alone: match may_share_newline {
                        // The newline that ends `a \` can be the one after the comment, also with a `=begin`
                        // comment between them.
                        true => !self.has_token_on(line),
                        false if line == 1 => {
                            let code = before.strip_prefix('\u{feff}').unwrap_or(before);
                            is_blank(code)
                        }
                        false => is_blank(before),
                    },
                }
            };
            self.comment_spans.iter().map(comment).collect()
        })
    }

    /// In source order, comments included.
    pub fn tokens(&self) -> &[Token] {
        self.tokens.get_or_init(|| {
            let options = self.options();
            let bytes = self.source.text().as_bytes();
            let mut tokens = Vec::new();
            drop(prism::Parsed::new(bytes, &options, Some(&mut tokens)));
            self.tidy_tokens(&mut tokens);
            tokens
        })
    }

    /// The places in `tokens` of those of one kind, worked out on first use.
    pub(crate) fn token_places(&self, kind: TokenKind) -> impl Iterator<Item = usize> {
        let by_kind = self
            .tokens_by_kind
            .get_or_init(|| ByKind::of(self.tokens()));
        by_kind.places(kind)
    }

    pub fn warnings(&self) -> &[Diagnostic] {
        &self.warnings
    }

    fn rec(&self, id: NodeId) -> &Rec {
        &self.tree.nodes[id.0 as usize]
    }

    /// Whether a text is this one. Cheap when their lengths differ.
    #[inline]
    fn text_is(&self, index: u32, text: &str) -> bool {
        let (held, span) = match self.tree.texts[index as usize] {
            Text::Source(span) => (self.source.text().as_bytes(), span),
            Text::Made(span) => (self.tree.strings.as_bytes(), span),
            Text::Bytes(_) => return false,
        };
        let length = (span.end - span.start) as usize;
        length == text.len()
            && is_same(
                &held[span.start as usize..span.end as usize],
                text.as_bytes(),
            )
    }

    #[inline]
    fn first_byte(&self, index: u32) -> Option<u8> {
        let (bytes, span) = match self.tree.texts[index as usize] {
            Text::Source(span) => (self.source.text().as_bytes(), span),
            Text::Made(span) => (self.tree.strings.as_bytes(), span),
            Text::Bytes(span) => (&self.tree.bytes[..], span),
        };
        (!span.is_empty()).then(|| bytes[span.start as usize])
    }

    /// The text, or its bytes when they are not UTF-8.
    fn text(&self, index: u32) -> Result<&str, &[u8]> {
        let range = |span: Span| span.start as usize..span.end as usize;
        match self.tree.texts[index as usize] {
            Text::Source(span) => Ok(&self.source.text()[range(span)]),
            Text::Made(span) => Ok(&self.tree.strings[range(span)]),
            Text::Bytes(span) => Err(&self.tree.bytes[range(span)]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(code: &str) -> Result<Ast, ParseError> {
        let source = Source::new("t.rb", code.as_bytes().to_vec()).unwrap();
        let mut ast = Ast::default();
        ast.parse(source, RubyVersion(4, 0), true)?;
        Ok(ast)
    }

    #[test]
    fn names_are_compared_to_the_last_byte() {
        let text = b"abcdefghijklmnopqrst";
        for length in 0..text.len() {
            let name = &text[..length];
            assert!(is_same(name, name));
            for i in 0..length {
                let mut other = name.to_vec();
                other[i] = b'_';
                assert!(!is_same(name, &other), "{length} {i}");
            }
        }
    }

    /// Test threads have the smallest stack we run on.
    #[test]
    fn nesting_has_a_limit_that_fits_the_stack() {
        let depth = MAX_DEPTH as usize - 2;
        let nested = [
            ("[", "1", "]"),
            ("-> { ", "1", " }"),
            ("if a then ", "1", " end"),
            ("!(", "a", ")"),
            ("f(", "1", ") { 1 }"),
            ("\"#{", "1", "}\""),
            ("", "a", ".b"),
            ("", "a", " + 1"),
            ("def a = ", "1", ""),
            ("a && (", "b", ")"),
            ("begin; ", "a", "; rescue; end"),
            ("begin; a; ensure; ", "a", "; end"),
        ];
        for (open, middle, close) in nested {
            let code = |n: usize| [&open.repeat(n), middle, &close.repeat(n)].concat();
            let result = parse(&code(depth / 2 - 1));
            assert!(result.is_ok(), "{open}{close}");
            // Much deeper, the parser itself needs more than a test's stack.
            let result = parse(&code(depth * 7 / 5));
            assert_eq!(result.err(), Some(ParseError::TooDeep), "{open}{close}");
        }
    }
}
