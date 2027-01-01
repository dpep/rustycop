use super::{Source, Span};

/// What a token is, as far as cops care. Its text says the rest: an
/// operator's or keyword's spelling is `cx.text(token)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[repr(u8)]
pub enum TokenKind {
    /// A `#` comment, or a whole `=begin` to `=end` block.
    Comment,
    /// A newline that ends a statement. Others are not tokens.
    Newline,
    Semicolon,
    Comma,
    Dot,
    /// `&.`
    SafeNavigation,
    ColonColon,
    /// The `:` of a ternary.
    Colon,
    /// The `?` of a ternary.
    Question,
    LeftParen,
    /// A parenthesis that opens the first argument: `puts (1)`.
    LeftArgParen,
    RightParen,
    /// Opens an array literal.
    LeftArrayBracket,
    /// Opens an index: `a[0]`.
    LeftIndexBracket,
    RightBracket,
    /// Opens a hash literal.
    LeftHashBrace,
    /// Opens a block or a lambda body.
    LeftBlockBrace,
    /// Opens a block after an argument without parentheses.
    LeftArgBrace,
    /// Closes a hash, block or lambda. An interpolation has its own kind.
    RightBrace,
    Pipe,
    HashRocket,
    Equal,
    /// `+=`, `||=` and friends.
    OpAssign,
    /// `..` or `...` after a value.
    Range,
    BeginlessRange,
    /// `->`
    Lambda,
    /// A unary `-` or `+`, or the `*`, `**` or `&` of an argument.
    PrefixOperator,
    Operator,
    Keyword,
    /// `if`, `unless`, `while`, `until` or `rescue` after a statement.
    ModifierKeyword,
    /// A local variable or method name.
    Identifier,
    Constant,
    /// An instance, class, global or regexp match variable.
    Variable,
    /// `foo:`, with its colon.
    Label,
    Number,
    /// `?a`
    Character,
    StringBegin,
    StringContent,
    StringEnd,
    /// The `":` of `"foo": 1`.
    LabelEnd,
    /// `<<~EOS`
    HeredocBegin,
    HeredocEnd,
    RegexpBegin,
    /// Includes the flags.
    RegexpEnd,
    /// The opening backtick or `%x(`.
    CommandBegin,
    SymbolBegin,
    /// `%w[`, `%i[` and their interpolating forms.
    PercentArrayBegin,
    /// Whitespace between the words of a percent array.
    WordSeparator,
    InterpolationBegin,
    InterpolationEnd,
}

impl TokenKind {
    pub(crate) const COUNT: usize = TokenKind::InterpolationEnd as usize + 1;
}

/// Tokens come in source order, comments included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub span: Span,
    pub kind: TokenKind,
}

impl Token {
    /// Where RuboCop's last token starts, of all tokens of a file. A newline comes after
    /// the heredocs that start on its line, and after the comments on the lines below it.
    pub fn last_start(tokens: &[Token], source: &Source) -> Option<u32> {
        let last = tokens.last()?;
        let is_comment = |token: &Token| token.kind == TokenKind::Comment;
        let comments = tokens.iter().rev().take_while(|token| is_comment(token));
        let (code, comments) = tokens.split_at(tokens.len() - comments.count());
        let newline = code.last().and_then(|last| match last.kind {
            TokenKind::Newline => Some(*last),
            TokenKind::HeredocEnd => newline_before_heredocs(code),
            _ => None,
        });
        match (newline, comments.first()) {
            (Some(newline), None) => Some(newline.span.start),
            (Some(newline), Some(comment)) if !source.slice(*comment).starts_with('=') => {
                Some(newline.span.start)
            }
            _ => Some(last.span.start),
        }
    }
}

/// The end of the line that the heredocs start on that end the tokens.
fn newline_before_heredocs(tokens: &[Token]) -> Option<Token> {
    let mut depth = 0;
    let begin = tokens.iter().rposition(|token| {
        match token.kind {
            TokenKind::HeredocEnd => depth += 1,
            TokenKind::HeredocBegin => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    let mut after = tokens[begin..].iter();
    after
        .find(|token| token.kind == TokenKind::Newline)
        .copied()
}

impl From<Token> for Span {
    fn from(token: Token) -> Span {
        token.span
    }
}

/// The places of a file's tokens, by kind: each leads to the next of its kind.
#[derive(Debug)]
pub(crate) struct ByKind {
    first: [u32; TokenKind::COUNT],
    next: Vec<u32>,
}

impl ByKind {
    const END: u32 = u32::MAX;

    pub(crate) fn of(tokens: &[Token]) -> Self {
        let mut first = [Self::END; TokenKind::COUNT];
        let mut next = vec![Self::END; tokens.len()];
        for (place, (token, next)) in tokens.iter().zip(&mut next).enumerate().rev() {
            *next = std::mem::replace(&mut first[token.kind as usize], place as u32);
        }
        Self { first, next }
    }

    #[inline]
    pub(crate) fn places(&self, kind: TokenKind) -> impl Iterator<Item = usize> {
        let place = |place: u32| (place != Self::END).then_some(place as usize);
        let first = place(self.first[kind as usize]);
        std::iter::successors(first, move |&at| place(self.next[at]))
    }
}
