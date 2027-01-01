use super::Span;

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

/// Tokens come in source order, comments included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub span: Span,
    pub kind: TokenKind,
}

impl From<Token> for Span {
    fn from(token: Token) -> Span {
        token.span
    }
}
