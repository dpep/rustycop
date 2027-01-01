//! Tokens as RuboCop has them: in the parser gem's format, made from prism's. Follows
//! `PrismLexer` and `ProcessedSource` of rubocop-ast 1.54 (MIT).

use super::methods::{Args, Method};
use super::run::{Flow, Run};
use super::value::{List, Value};
use crate::source::{Source, Span, Token, TokenKind};
use crate::tree::RubyVersion;

type Found<'r> = Flow<'r, Option<Value<'r>>>;

/// One of RuboCop's tokens.
pub(super) struct Piece {
    pub(super) span: Span,
    /// Its type, or all that it may be: some differ only inside prism.
    pub(super) kinds: &'static [&'static str],
    text: Words,
}

enum Words {
    Part(Span),
    Other(&'static str),
    /// It has escapes, or an indentation that Ruby takes away.
    Unknown,
}

/// A file's tokens.
pub(super) struct Pieces {
    /// In the order of `processed_source.tokens`: what is in a heredoc comes right
    /// after its opening, and comments before the end of the line that they are on.
    pub(super) all: Vec<Piece>,
    /// The places of these in `processed_source.sorted_tokens`.
    sorted: Vec<u32>,
}

/// A token, and where prism goes on after it.
struct Lexed {
    token: Token,
    next: u32,
}

/// The deepest heredoc in a heredoc that we follow.
const MAX_DEPTH: usize = 32;

/// Puts tokens into the order in which they were read.
struct Reader<'s> {
    text: &'s str,
    tokens: &'s [Token],
    out: Vec<Lexed>,
}

impl Reader<'_> {
    /// Reads from a token to the end of the heredoc, or of the file. Returns the next
    /// token and the place after that end.
    fn read(&mut self, mut at: usize, depth: usize) -> Option<(usize, u32)> {
        // The heredocs of a line follow it, and it goes on after them.
        let mut bodies: Option<(u32, u32)> = None;
        while let Some(&token) = self.tokens.get(at) {
            if let Some((start, end)) = bodies
                && token.span.start >= start
            {
                at = self.tokens.partition_point(|token| token.span.start < end);
                self.out.last_mut()?.next = end;
                bodies = None;
                continue;
            }
            let next = token.span.end;
            self.out.push(Lexed { token, next });
            at += 1;
            match token.kind {
                TokenKind::HeredocEnd if depth > 0 => return Some((at, self.line_after(next))),
                TokenKind::HeredocBegin if depth < MAX_DEPTH => {
                    let (start, from) = match bodies {
                        Some(bodies) => bodies,
                        None => (self.line_after(next), self.line_after(next)),
                    };
                    let body = self.tokens.partition_point(|token| token.span.start < from);
                    let (_, end) = self.read(body, depth + 1)?;
                    bodies = Some((start, end));
                }
                TokenKind::HeredocBegin => return None,
                _ => {}
            }
        }
        (depth == 0).then_some((at, self.text.len() as u32))
    }

    fn line_after(&self, at: u32) -> u32 {
        let rest = &self.text.as_bytes()[at as usize..];
        let newline = memchr::memchr(b'\n', rest);
        newline.map_or(self.text.len(), |found| at as usize + found + 1) as u32
    }
}

impl Pieces {
    /// `None` for a file with something that we don't follow.
    pub(super) fn of(source: &Source, tokens: &[Token]) -> Option<Self> {
        let mut reader = Reader {
            text: source.text(),
            tokens,
            out: Vec::with_capacity(tokens.len()),
        };
        reader.read(0, 0)?;
        if reader.out.len() != tokens.len() {
            return None;
        }
        let all = Translator {
            source,
            lexed: &reader.out,
            at: 0,
            quotes: Vec::new(),
            squiggly: Vec::new(),
            out: Vec::with_capacity(tokens.len()),
        }
        .run()?;
        let mut sorted: Vec<u32> = (0..all.len() as u32).collect();
        sorted.sort_by_key(|&at| all[at as usize].span.start);
        Some(Self { all, sorted })
    }
}

struct Translator<'s> {
    source: &'s Source,
    lexed: &'s [Lexed],
    at: usize,
    /// The openings of what is being read. One with a label at its end stays.
    quotes: Vec<&'s str>,
    /// For each open heredoc, whether Ruby takes its indentation away.
    squiggly: Vec<bool>,
    out: Vec<Piece>,
}

impl<'s> Translator<'s> {
    fn text(&self, span: Span) -> &'s str {
        self.source.slice(span)
    }

    fn peek(&self, ahead: usize) -> Option<Token> {
        self.lexed.get(self.at + ahead).map(|lexed| lexed.token)
    }

    fn push(&mut self, kinds: &'static [&'static str], span: Span, text: Words) {
        self.out.push(Piece { span, kinds, text });
    }

    fn run(mut self) -> Option<Vec<Piece>> {
        // The end of a line goes after the comments that follow it.
        let mut newline: Option<Span> = None;
        while let Some(&Lexed { token, next }) = self.lexed.get(self.at) {
            self.at += 1;
            let text = self.text(token.span);
            if token.kind == TokenKind::Comment {
                // Ruby counts a carriage return at the end in its own way.
                if text.ends_with('\r') {
                    return None;
                }
                self.push(&["tCOMMENT"], token.span, Words::Part(token.span));
                continue;
            }
            if let Some(span) = newline.take() {
                self.push(&["tNL"], span, Words::Other(""));
            }
            if token.kind == TokenKind::Newline {
                let is_followed = self.peek(0).is_some_and(|after| {
                    let between = self.text(Span::new(next, after.span.start));
                    let mut lines = between.split_inclusive('\n');
                    after.kind == TokenKind::Comment
                        && !self.text(after.span).starts_with("=begin")
                        // An empty line is a token that RuboCop leaves out too late.
                        && !lines.any(|line| {
                            let line = line.strip_suffix('\n');
                            line.is_some_and(|line| !line.trim_end_matches('\r').ends_with('\\'))
                        })
                });
                match is_followed {
                    true => newline = Some(token.span),
                    false => self.push(&["tNL"], token.span, Words::Other("")),
                }
                continue;
            }
            self.translate(token, text)?;
        }
        if let Some(span) = newline {
            self.push(&["tNL"], span, Words::Other(""));
        }
        Some(self.out)
    }

    fn translate(&mut self, token: Token, text: &'s str) -> Option<()> {
        let span = token.span;
        let part = |from: u32, until: u32| Span::new(span.start + from, span.end - until);
        let mut words = Words::Part(span);
        let kinds: &'static [&'static str] = match token.kind {
            TokenKind::Comment | TokenKind::Newline => unreachable!("`run` has these"),
            TokenKind::StringBegin => return self.string(span, text),
            TokenKind::StringContent => return self.content(span),
            TokenKind::StringEnd => {
                let before = self.at.checked_sub(2).map(|at| self.lexed[at].token.kind);
                let is_after_word = !matches!(
                    before,
                    Some(TokenKind::PercentArrayBegin | TokenKind::WordSeparator)
                );
                // A space follows every word, if need be an empty one.
                if is_list(self.quotes.pop()?) && is_after_word {
                    let span = Span::new(span.start, span.start);
                    self.push(&["tSPACE"], span, Words::Other(""));
                }
                &["tSTRING_END"]
            }
            TokenKind::HeredocBegin => {
                let after = text.trim_start_matches('<');
                let is_squiggly = after.starts_with('~');
                let quote = after.trim_start_matches(['~', '-']).chars().next()?;
                let opening = match quote {
                    '\'' => "<<'",
                    '`' => "<<`",
                    _ => "<<\"",
                };
                self.squiggly.push(is_squiggly);
                self.quotes.push(opening);
                words = Words::Other(opening);
                match quote {
                    '`' => &["tXSTRING_BEG"],
                    _ => &["tSTRING_BEG"],
                }
            }
            TokenKind::HeredocEnd => {
                self.quotes.pop()?;
                self.squiggly.pop()?;
                if text.starts_with([' ', '\t']) {
                    words = Words::Unknown;
                }
                &["tSTRING_END"]
            }
            TokenKind::RegexpEnd => {
                self.quotes.pop()?;
                let first = Span::new(span.start, span.start + 1);
                self.push(&["tSTRING_END"], first, Words::Part(first));
                let flags = part(1, 0);
                self.push(&["tREGEXP_OPT"], flags, Words::Part(flags));
                return Some(());
            }
            TokenKind::RegexpBegin => {
                self.quotes.push(text);
                &["tREGEXP_BEG"]
            }
            TokenKind::CommandBegin => {
                self.quotes.push(text);
                &["tXSTRING_BEG"]
            }
            TokenKind::PercentArrayBegin => {
                let after = self.peek(0);
                if after.is_some_and(|after| after.kind == TokenKind::WordSeparator) {
                    self.at += 1;
                }
                self.quotes.push(text);
                match text.as_bytes().get(1)? {
                    b'w' => &["tQWORDS_BEG"],
                    b'W' => &["tWORDS_BEG"],
                    b'i' => &["tQSYMBOLS_BEG"],
                    b'I' => &["tSYMBOLS_BEG"],
                    _ => return None,
                }
            }
            TokenKind::WordSeparator => {
                // Only what is before a line break counts.
                let size = text.find('\n').unwrap_or(text.len()).max(1) as u32;
                let span = Span::new(span.start, span.start + size);
                self.push(&["tSPACE"], span, Words::Other(""));
                return Some(());
            }
            TokenKind::SymbolBegin => {
                let inside = [
                    TokenKind::StringContent,
                    TokenKind::InterpolationBegin,
                    TokenKind::StringEnd,
                ];
                match self.peek(0) {
                    Some(name) if !inside.contains(&name.kind) => {
                        self.at += 1;
                        let words = match self.text(name.span) {
                            "~@" => Words::Other("~"),
                            "!@" => Words::Other("!"),
                            _ => Words::Part(name.span),
                        };
                        self.push(&["tSYMBOL"], span.join(name.span), words);
                        return Some(());
                    }
                    Some(_) => self.quotes.push(text),
                    None => return None,
                }
                &["tSYMBEG"]
            }
            TokenKind::LabelEnd => {
                words = Words::Part(part(0, 1));
                &["tLABEL_END"]
            }
            TokenKind::Label => {
                words = Words::Part(part(0, 1));
                &["tLABEL"]
            }
            TokenKind::InterpolationBegin if text == "#" => {
                words = Words::Other("");
                &["tSTRING_DVAR"]
            }
            TokenKind::InterpolationBegin => &["tSTRING_DBEG"],
            TokenKind::InterpolationEnd => &["tSTRING_DEND"],
            TokenKind::PrefixOperator if text == "+" && self.is_before_number(span) => {
                &["tUNARY_NUM"]
            }
            TokenKind::Number => return self.number(span, text),
            TokenKind::Character => {
                words = exactly(text, part(1, 0));
                &["tCHARACTER"]
            }
            TokenKind::Identifier => {
                let is_defined = self
                    .out
                    .last()
                    .is_some_and(|before| before.kinds == ["kDEF"]);
                match text.ends_with(['?', '!']) && !is_defined {
                    true => &["tFID"],
                    false => &["tIDENTIFIER"],
                }
            }
            TokenKind::Variable => match text.as_bytes() {
                [b'@', b'@', ..] => &["tCVAR"],
                [b'@', ..] => &["tIVAR"],
                [b'$', b'1'..=b'9', ..] => {
                    words = Words::Part(part(1, 0));
                    &["tNTH_REF"]
                }
                [b'$', b'&' | b'`' | b'\'' | b'+'] => &["tBACK_REF"],
                _ => &["tGVAR"],
            },
            TokenKind::OpAssign => {
                words = Words::Part(part(0, 1));
                &["tOP_ASGN"]
            }
            kind => plain(kind, text)?,
        };
        self.push(kinds, span, words);
        Some(())
    }

    fn is_before_number(&self, sign: Span) -> bool {
        self.peek(0)
            .is_some_and(|next| next.kind == TokenKind::Number && next.span.start == sign.end)
    }

    fn number(&mut self, span: Span, text: &str) -> Option<()> {
        let digits = text.strip_prefix('+').unwrap_or(text);
        let has_base = digits.starts_with('0')
            && digits[1..].starts_with(|c: char| c.is_ascii_alphabetic() && !"eEri".contains(c));
        let kind: &'static [&'static str] = match digits.as_bytes().last()? {
            b'i' => &["tIMAGINARY"],
            b'r' => &["tRATIONAL"],
            _ if !has_base && digits.contains(['.', 'e', 'E']) => &["tFLOAT"],
            _ => &["tINTEGER"],
        };
        // The text is that of the number.
        let is_plain = kind == ["tINTEGER"]
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && (digits == "0" || !digits.starts_with('0'));
        let words = match is_plain {
            true => Words::Part(span),
            false => Words::Unknown,
        };
        self.push(kind, span, words);
        Some(())
    }

    /// A quote, and for the plainest strings all of it.
    fn string(&mut self, span: Span, text: &'s str) -> Option<()> {
        let is_basic = matches!(text, "\"" | "'");
        let (next, after) = (self.peek(0), self.peek(1));
        match (next, after) {
            (Some(end), _) if is_basic && end.kind == TokenKind::StringEnd => {
                self.at += 1;
                self.push(&["tSTRING"], span.join(end.span), Words::Other(""));
                return Some(());
            }
            (Some(content), Some(end))
                if is_basic
                    && content.kind == TokenKind::StringContent
                    && end.kind == TokenKind::StringEnd =>
            {
                let inside = self.text(content.span);
                let is_simple = match text {
                    "'" => !inside.contains('\n'),
                    _ => inside.split_inclusive('\n').all(|line| {
                        line.strip_suffix('\n')
                            .is_none_or(|line| backslashes(line) % 2 == 1)
                    }),
                };
                if is_simple {
                    self.at += 2;
                    let words = exactly(inside, content.span);
                    self.push(&["tSTRING"], span.join(end.span), words);
                    return Some(());
                }
            }
            _ => {}
        }
        self.quotes.push(text);
        self.push(&["tSTRING_BEG"], span, Words::Part(span));
        Some(())
    }

    /// What is in a string, in lines.
    fn content(&mut self, span: Span) -> Option<()> {
        let quote = *self.quotes.last()?;
        let text = self.text(span);
        if text.contains('\r') {
            return None;
        }
        let is_list = is_list(quote);
        let literals = ["%q", "%w", "%i", "%s"];
        let is_literal =
            quote.ends_with('\'') || literals.iter().any(|this| quote.starts_with(this));
        if text.find('\n').is_none_or(|at| at + 1 == text.len()) {
            return self.line(span, !is_literal && !is_list);
        }
        let mut from = span.start;
        // The size that RuboCop comes to.
        let mut size = 0;
        let mut lines = text.split_inclusive('\n').peekable();
        while let Some(line) = lines.next() {
            let chomped = line.strip_suffix('\n').unwrap_or(line);
            let goes_on = backslashes(chomped) % 2 == 1 && (!is_literal || is_list);
            size += line.len() as u32;
            if goes_on && is_list {
                // Each escape is left out, but only one of them is made up for.
                size = size + 1 - escaped_spaces(line);
            }
            if !goes_on || lines.peek().is_none() {
                self.push_content(Span::new(from, from + size))?;
                from += size;
                size = 0;
            }
        }
        Some(())
    }

    /// One line of a string, with those that a backslash adds to it.
    fn line(&mut self, mut span: Span, may_go_on: bool) -> Option<()> {
        let mut text = self.text(span);
        while may_go_on
            && let Some(line) = text.strip_suffix('\n')
            && backslashes(line) % 2 == 1
        {
            // RuboCop loses a token that isn't more of the string. Prism doesn't.
            let next = self.peek(0)?;
            if next.kind != TokenKind::StringContent {
                return None;
            }
            self.at += 1;
            // The sizes are added up, whatever is in between.
            span.end += next.span.len();
            text = self.text(next.span);
        }
        self.push_content(span)
    }

    fn push_content(&mut self, span: Span) -> Option<()> {
        let (from, to) = (span.start as usize, span.end as usize);
        let text = self.source.text().get(from..to)?;
        let words = match self.squiggly.contains(&true) {
            true => Words::Unknown,
            false => exactly(text, span),
        };
        self.push(&["tSTRING_CONTENT"], span, words);
        Some(())
    }
}

/// The text of a string, which an escape or the file's encoding may change.
fn exactly(text: &str, span: Span) -> Words {
    match text.is_ascii() && !text.contains('\\') {
        true => Words::Part(span),
        false => Words::Unknown,
    }
}

/// Whether it opens an array of words or symbols.
fn is_list(quote: &str) -> bool {
    let openings = ["%w", "%W", "%i", "%I"];
    openings.iter().any(|opening| quote.starts_with(opening))
}

/// How many a line ends with.
fn backslashes(line: &str) -> usize {
    line.len() - line.trim_end_matches('\\').len()
}

/// The backslashes that the words of a `%w` lose.
fn escaped_spaces(line: &str) -> u32 {
    let bytes = line.as_bytes();
    let is_escape = |pair: &&[u8]| pair[0] == b'\\' && matches!(pair[1], b' ' | b'\t'..=b'\r');
    bytes.windows(2).filter(is_escape).count() as u32
}

/// The types of those tokens whose text says it all.
fn plain(kind: TokenKind, text: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        TokenKind::Semicolon => &["tSEMI"],
        TokenKind::Comma => &["tCOMMA"],
        TokenKind::Dot => &["tDOT"],
        TokenKind::SafeNavigation => &["tANDDOT"],
        TokenKind::ColonColon => &["tCOLON2", "tCOLON3"],
        TokenKind::Colon => &["tCOLON"],
        TokenKind::Question => &["tEH"],
        TokenKind::LeftParen => &["tLPAREN2", "tLPAREN"],
        TokenKind::LeftArgParen => &["tLPAREN_ARG"],
        TokenKind::RightParen => &["tRPAREN"],
        TokenKind::LeftArrayBracket => &["tLBRACK"],
        TokenKind::LeftIndexBracket => &["tLBRACK2"],
        TokenKind::RightBracket => &["tRBRACK"],
        TokenKind::LeftHashBrace => &["tLBRACE"],
        TokenKind::LeftBlockBrace => &["tLCURLY", "tLAMBEG"],
        TokenKind::LeftArgBrace => &["tLBRACE_ARG"],
        TokenKind::RightBrace => &["tRCURLY"],
        TokenKind::Pipe => &["tPIPE"],
        TokenKind::HashRocket => &["tASSOC"],
        TokenKind::Equal => &["tEQL"],
        TokenKind::Range if text == ".." => &["tDOT2"],
        TokenKind::Range => &["tDOT3"],
        TokenKind::BeginlessRange if text == ".." => &["tBDOT2"],
        TokenKind::BeginlessRange => &["tBDOT3"],
        TokenKind::Lambda => &["tLAMBDA"],
        TokenKind::Constant => &["tCONSTANT"],
        TokenKind::PrefixOperator => match text {
            "&" => &["tAMPER"],
            "*" => &["tSTAR"],
            "**" => &["tDSTAR"],
            "-@" => &["tUMINUS"],
            "-" => &["tUMINUS", "tUNARY_NUM"],
            "+" | "+@" => &["tUPLUS"],
            _ => return None,
        },
        TokenKind::Operator => match text {
            "&" => &["tAMPER2"],
            "&&" => &["tANDOP"],
            "`" => &["tBACK_REF2"],
            "!" | "!@" => &["tBANG"],
            "!=" => &["tNEQ"],
            "!~" => &["tNMATCH"],
            "[]" => &["tAREF"],
            "[]=" => &["tASET"],
            "^" => &["tCARET"],
            "==" => &["tEQ"],
            "===" => &["tEQQ"],
            "=~" => &["tMATCH"],
            ">" => &["tGT"],
            ">=" => &["tGEQ"],
            ">>" => &["tRSHFT"],
            "<" => &["tLT"],
            "<=" => &["tLEQ"],
            "<=>" => &["tCMP"],
            "<<" => &["tLSHFT"],
            "-" => &["tMINUS"],
            "%" => &["tPERCENT"],
            "+" => &["tPLUS"],
            "||" => &["tOROP"],
            "/" => &["tDIVIDE"],
            "*" => &["tSTAR2"],
            "**" => &["tPOW"],
            "~" | "~@" => &["tTILDE"],
            _ => return None,
        },
        TokenKind::ModifierKeyword => match text {
            "if" => &["kIF_MOD"],
            "unless" => &["kUNLESS_MOD"],
            "while" => &["kWHILE_MOD"],
            "until" => &["kUNTIL_MOD"],
            "rescue" => &["kRESCUE_MOD"],
            _ => return None,
        },
        TokenKind::Keyword => match text {
            "alias" => &["kALIAS"],
            "and" => &["kAND"],
            "begin" => &["kBEGIN"],
            "BEGIN" => &["klBEGIN"],
            "break" => &["kBREAK"],
            "case" => &["kCASE"],
            "class" => &["kCLASS"],
            "def" => &["kDEF"],
            "defined?" => &["kDEFINED"],
            "do" => &["kDO", "kDO_BLOCK", "kDO_LAMBDA", "kDO_COND"],
            "end" => &["kEND"],
            "END" => &["klEND"],
            "ensure" => &["kENSURE"],
            "else" => &["kELSE"],
            "elsif" => &["kELSIF"],
            "false" => &["kFALSE"],
            "for" => &["kFOR"],
            "if" => &["kIF"],
            "in" => &["kIN"],
            "module" => &["kMODULE"],
            "next" => &["kNEXT"],
            "nil" => &["kNIL"],
            "not" => &["kNOT"],
            "or" => &["kOR"],
            "redo" => &["kREDO"],
            "rescue" => &["kRESCUE"],
            "retry" => &["kRETRY"],
            "return" => &["kRETURN"],
            "self" => &["kSELF"],
            "super" => &["kSUPER"],
            "then" => &["kTHEN"],
            "true" => &["kTRUE"],
            "undef" => &["kUNDEF"],
            "unless" => &["kUNLESS"],
            "until" => &["kUNTIL"],
            "when" => &["kWHEN"],
            "while" => &["kWHILE"],
            "yield" => &["kYIELD"],
            "__ENCODING__" => &["k__ENCODING__"],
            "__FILE__" => &["k__FILE__"],
            "__LINE__" => &["k__LINE__"],
            _ => return None,
        },
        _ => return None,
    })
}

/// The types that a question is about.
fn asked(method: Method) -> Option<&'static [&'static str]> {
    Some(match method {
        Method::IsComment => &["tCOMMENT"],
        Method::IsSemicolon => &["tSEMI"],
        Method::IsLeftArrayBracket => &["tLBRACK"],
        Method::IsLeftRefBracket => &["tLBRACK2"],
        Method::IsLeftBracket => &["tLBRACK", "tLBRACK2"],
        Method::IsRightBracket => &["tRBRACK"],
        Method::IsLeftBrace => &["tLBRACE"],
        Method::IsLeftCurlyBrace => &["tLCURLY", "tLAMBEG"],
        Method::IsRightCurlyBrace => &["tRCURLY"],
        Method::IsLeftParens => &["tLPAREN", "tLPAREN2"],
        Method::IsRightParens => &["tRPAREN"],
        Method::IsComma => &["tCOMMA"],
        Method::IsDot => &["tDOT"],
        Method::IsRegexpDots => &["tDOT2", "tDOT3"],
        Method::IsRescueModifier => &["kRESCUE_MOD"],
        Method::IsEnd => &["kEND"],
        Method::IsEqualSign => &["tEQL", "tOP_ASGN"],
        Method::IsNewLine => &["tNL"],
        _ => return None,
    })
}

impl<'r> Run<'r, '_, '_> {
    fn pieces(&self, x: &Args<'_, 'r>) -> Flow<'r, &Pieces> {
        let pieces = self.pieces.get_or_init(|| {
            let ast = self.ast.expect("a file is being read");
            // RuboCop has the parser gem read older Ruby, whose tokens differ here and there.
            let is_old = matches!(ast.version(), RubyVersion(..=2, _) | RubyVersion(3, ..=2));
            (!is_old)
                .then(|| Pieces::of(ast.source(), ast.tokens()))
                .flatten()
        });
        match pieces {
            Some(pieces) => Ok(pieces),
            None => self.escape(x.call.at, "the tokens of this file"),
        }
    }

    /// What `processed_source` knows of tokens.
    pub(super) fn tokens_of(&self, method: Method, x: &Args<'_, 'r>) -> Found<'r> {
        if !x.keywords.is_empty() || x.call.given.is_some() {
            return Ok(None);
        }
        let pieces = self.pieces(x)?;
        let sorted = |from: usize, to: usize| {
            let places = pieces.sorted.get(from..to.max(from));
            let places = places.unwrap_or_default().iter();
            places.map(|at| Value::Token(*at)).collect::<Vec<_>>()
        };
        let all = pieces.all.len();
        let kept = match method {
            Method::Tokens => &self.tokens[0],
            _ => &self.tokens[1],
        };
        Ok(Some(match (method, x.args) {
            (Method::Tokens | Method::SortedTokens, []) => {
                let list = kept.get_or_init(|| {
                    List::frozen(match method {
                        Method::Tokens => (0..all as u32).map(Value::Token).collect(),
                        _ => sorted(0, all),
                    })
                });
                Value::Array(list.clone())
            }
            (Method::TokensWithin | Method::FirstTokenOf | Method::LastTokenOf, [within]) => {
                let span = match within {
                    Value::Node(node) if node.has_span() => node.span(),
                    Value::Range(span) => *span,
                    _ => return Ok(None),
                };
                let at = |place: &u32| pieces.all[*place as usize].span;
                let first = search(&pieces.sorted, |place| at(place).start >= span.start);
                let last = search(&pieces.sorted, |place| at(place).end >= span.end);
                match method {
                    Method::TokensWithin => {
                        self.charge(all / 64, x.call.at)?;
                        let (from, to) = (first.unwrap_or(0), last.map_or(all, |last| last + 1));
                        Value::list(sorted(from, to))
                    }
                    Method::FirstTokenOf => match first {
                        Some(first) => Value::Token(pieces.sorted[first]),
                        None => return Ok(None),
                    },
                    _ => match last {
                        Some(last) => Value::Token(pieces.sorted[last]),
                        None => return Ok(None),
                    },
                }
            }
            _ => return Ok(None),
        }))
    }

    pub(super) fn token(&self, method: Method, place: u32, x: &Args<'_, 'r>) -> Found<'r> {
        if !x.is_bare() {
            return Ok(None);
        }
        let piece = &self.pieces(x)?.all[place as usize];
        let text = self.source().text();
        // `\s`, which `match` finds or not.
        let is_space = |at: usize| {
            let byte = text.as_bytes().get(at);
            Value::Truth(byte.is_some_and(|byte| matches!(byte, b' ' | b'\t'..=b'\r')))
        };
        if let Some(wanted) = asked(method) {
            let count = piece.kinds.iter().filter(|kind| wanted.contains(kind));
            return match count.count() {
                0 => Ok(Some(Value::Bool(false))),
                all if all == piece.kinds.len() => Ok(Some(Value::Bool(true))),
                _ => self.escape(x.call.at, "the type of a token"),
            };
        }
        Ok(Some(match method {
            Method::Pos => Value::Range(piece.span),
            Method::Type => match piece.kinds {
                [kind] => Value::sym(kind),
                kinds => Value::OneOf(kinds),
            },
            Method::Text => match &piece.text {
                Words::Part(span) => Value::str(self.source().slice(*span)),
                Words::Other(text) => Value::str(text),
                Words::Unknown => return self.escape(x.call.at, "the text of this token"),
            },
            Method::IsSpaceAfter => is_space(piece.span.end as usize),
            Method::IsSpaceBefore => match piece.span.start as usize {
                0 => is_space(0),
                start => is_space(start - 1),
            },
            Method::Line | Method::Column | Method::BeginPos | Method::EndPos => {
                return self.range(method, piece.span, x);
            }
            _ => return Ok(None),
        }))
    }
}

/// Ruby's `bsearch_index`, whose answer depends on where it looks if the list isn't in
/// the order of the question.
fn search<T>(list: &[T], is_it: impl Fn(&T) -> bool) -> Option<usize> {
    let (mut low, mut high, mut found) = (0, list.len(), false);
    while low < high {
        let middle = low + (high - low) / 2;
        if is_it(&list[middle]) {
            (high, found) = (middle, true);
        } else {
            low = middle + 1;
        }
    }
    found.then_some(low)
}
