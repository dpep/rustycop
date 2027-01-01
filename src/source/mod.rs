//! Bytes, positions and comments. Offsets are bytes; RuboCop counts
//! characters, so convert only when reporting.

/// A byte range of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: u32, end: u32) -> Self {
        Self { start, end }
    }

    /// From the start of `self` to the end of `other`.
    pub fn to(self, other: Span) -> Span {
        Span::new(self.start, other.end)
    }

    pub fn contains(self, other: Span) -> bool {
        self.start <= other.start && other.end <= self.end
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Comment {
    pub span: Span,
    /// 1-based.
    pub line: u32,
    /// Nothing but whitespace precedes it on its line.
    pub own_line: bool,
}
