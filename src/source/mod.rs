//! Bytes, positions, comments and tokens. Offsets are bytes; RuboCop counts
//! characters, so convert only when reporting.

mod token;

pub(crate) use token::ByKind;
pub use token::{Token, TokenKind};

use std::sync::OnceLock;

/// What is space to Ruby. To its parser, any other one is a letter.
pub(crate) fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r')
}

pub(crate) fn is_blank(text: &str) -> bool {
    text.chars().all(is_space)
}

/// The path of code that is in no file, as RuboCop has it.
pub(crate) const NO_FILE: &str = "(string)";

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

    /// The smallest span holding both, whichever comes first.
    pub fn join(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }

    pub fn contains(self, other: Span) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    pub fn overlaps(self, other: Span) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// The empty span where this one starts.
    pub fn at_start(self) -> Span {
        Span::new(self.start, self.start)
    }

    /// The empty span where this one ends.
    pub fn at_end(self) -> Span {
        Span::new(self.end, self.end)
    }

    pub fn len(self) -> u32 {
        self.end - self.start
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comment {
    pub span: Span,
    /// 1-based.
    pub line: u32,
    /// Nothing but whitespace precedes it on its line.
    pub own_line: bool,
    /// `comment_only_line?`: no other token starts on its line. A directive applies to
    /// more than its line only then.
    pub alone: bool,
}

impl From<Comment> for Span {
    fn from(comment: Comment) -> Span {
        comment.span
    }
}

/// Why a file's bytes can't be read as Ruby source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceError {
    /// RuboCop reports it too, in these words.
    Invalid(String),
    /// Ruby may know this encoding, but we don't: the file needs RuboCop.
    UnknownEncoding(String),
    /// Offsets are 31 bits.
    TooLarge,
}

/// One file's text, as RuboCop sees it: line endings are `\n` and a byte
/// order mark counts as a character.
#[derive(Debug, Default)]
pub struct Source {
    path: String,
    text: String,
    /// The bytes on disk, kept only when `text` differs.
    original: Option<Vec<u8>>,
    /// A column is its byte offset in the line.
    single_byte: bool,
    binary: bool,
    lines: OnceLock<Lines>,
    /// What the lines up to each one hold, from none at all.
    tally: OnceLock<Vec<LineTally>>,
    /// Where the lines of code end: see `data_start`.
    data: Option<u32>,
}

/// Cops ask for the line of an offset more than for anything else, so there is a way in
/// at every few lines.
#[derive(Debug, Default)]
struct Lines {
    /// Where each line starts.
    starts: Vec<u32>,
    /// The 1-based line that the first byte of each block of text is on.
    blocks: Vec<u32>,
}

/// About two lines of code.
const BLOCK: u32 = 64;

impl Lines {
    fn of(text: &str) -> Self {
        let mut lines = Self::default();
        lines.add(0);
        for newline in memchr::memchr_iter(b'\n', text.as_bytes()) {
            lines.add(newline as u32 + 1);
        }
        // For the end of the text, where a node may end.
        lines.add_blocks(text.len() as u32 + 1);
        lines
    }

    fn add(&mut self, start: u32) {
        self.add_blocks(start);
        self.starts.push(start);
    }

    /// Those that start before an offset, up to which all lines are known.
    fn add_blocks(&mut self, end: u32) {
        let count = end.div_ceil(BLOCK) as usize;
        self.blocks.resize(count, self.starts.len() as u32);
    }

    #[inline]
    fn line(&self, offset: u32) -> u32 {
        let block = (offset / BLOCK) as usize;
        let known = self.blocks.get(block).or(self.blocks.last());
        let mut line = known.copied().unwrap_or(1);
        while self
            .starts
            .get(line as usize)
            .is_some_and(|&next| next <= offset)
        {
            line += 1;
        }
        line
    }
}

/// How many of some lines are not blank, by what they hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineTally {
    pub code: u32,
    /// Nothing but a comment, or what looks like one in a string.
    pub comments: u32,
}

impl LineTally {
    /// Adds a line. RuboCop calls one of null bytes blank as well.
    pub fn add(&mut self, line: &str) {
        self.add_bytes(line.as_bytes());
    }

    #[inline]
    fn add_bytes(&mut self, line: &[u8]) {
        let is_space = |byte: &u8| matches!(byte, b' ' | b'\t'..=b'\r');
        let mut rest = line.iter().skip_while(|byte| is_space(byte));
        match rest.next() {
            None => {}
            Some(b'#') => self.comments += 1,
            Some(0) if rest.all(|byte| *byte == 0 || is_space(byte)) => {}
            Some(_) => self.code += 1,
        }
    }
}

impl Source {
    pub fn new(path: impl Into<String>, bytes: Vec<u8>) -> Result<Self, SourceError> {
        if bytes.len() > i32::MAX as usize {
            return Err(SourceError::TooLarge);
        }
        let binary = check_encoding(&bytes)?;
        let text = String::from_utf8(bytes).map_err(|err| {
            if binary {
                // Ruby reads these as bytes that no `str` can hold.
                SourceError::UnknownEncoding("ASCII-8BIT".into())
            } else {
                let _ = err;
                SourceError::Invalid("Invalid byte sequence in utf-8.".into())
            }
        })?;
        let (text, original) = if memchr::memmem::find(text.as_bytes(), b"\r\n").is_some() {
            (text.replace("\r\n", "\n"), Some(text.into_bytes()))
        } else {
            (text, None)
        };
        Ok(Self {
            path: path.into(),
            single_byte: binary || text.is_ascii(),
            binary,
            text,
            original,
            data: None,
            ..Self::default()
        })
    }

    /// Code that is in no file.
    pub(crate) fn of(path: &str, code: String) -> Self {
        Self {
            path: path.into(),
            single_byte: code.is_ascii(),
            text: code,
            ..Self::default()
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The file's bytes as they are on disk, `\r\n` included.
    pub fn raw(&self) -> &[u8] {
        self.original.as_deref().unwrap_or(self.text.as_bytes())
    }

    /// Whether the file on disk has `\r\n` line endings.
    pub fn has_crlf(&self) -> bool {
        self.original.is_some()
    }

    /// Whether its encoding comment says that it has bytes, not letters.
    pub fn is_binary(&self) -> bool {
        self.binary
    }

    /// Whether there is a line that could start a data section.
    pub(crate) fn has_end_marker(&self) -> bool {
        self.end_markers(1).next().is_some()
    }

    /// Whether a line has nothing but `__END__` after some space or a continued line.
    pub(crate) fn has_indented_end_marker(&self) -> bool {
        let text = self.text.as_bytes();
        memchr::memmem::find_iter(text, b"__END__").any(|at| {
            let indent = text[..at].iter().rev();
            let indent = indent.take_while(|byte| matches!(byte, b' ' | b'\t' | 11..=13));
            let indent = indent.count();
            (indent > 0 || text[..at].ends_with(b"\\\n"))
                && (at == indent || text[at - indent - 1] == b'\n')
                && matches!(text[at + 7..], [] | [b'\n' | b'\r', ..])
        })
    }

    /// Finds where the data section starts, for the start of the last token.
    pub(crate) fn set_data(&mut self, last_token: Option<u32>) {
        let line = last_token.map(|start| self.line(start) + 1);
        // RuboCop then takes the whole file for code.
        self.data = line.and_then(|line| self.end_markers(line).next());
    }

    /// Where the `__END__` lines start, from a line on.
    fn end_markers(&self, line: u32) -> impl Iterator<Item = u32> {
        let text = self.text.as_bytes();
        let from = match line {
            1 => Some(0),
            _ => self.line_starts().get(line as usize - 1).copied(),
        };
        let from = from.map_or(text.len(), |start| start as usize);
        let found = memchr::memmem::find_iter(&text[from..], b"__END__");
        found.map(move |at| from + at).filter_map(move |at| {
            let is_line = (at == 0 || text[at - 1] == b'\n')
                && matches!(
                    text[at + 7..],
                    [] | [b'\n', ..] | [b'\r'] | [b'\r', b'\n', ..]
                );
            is_line.then_some(at as u32)
        })
    }

    /// Where RuboCop's `processed_source.lines` end, at the first `__END__` line below
    /// the last token. Without tokens, or where that line is in a comment or a string,
    /// this isn't where the data section starts.
    pub fn data_start(&self) -> Option<u32> {
        self.data
    }

    /// # Panics
    /// If the span is out of bounds or splits a character.
    pub fn slice(&self, span: impl Into<Span>) -> &str {
        let span = span.into();
        &self.text[span.start as usize..span.end as usize]
    }

    /// The span with all of the characters that it starts or ends in.
    pub(crate) fn whole_characters(&self, span: Span) -> Span {
        let start = self.text.floor_char_boundary(span.start as usize);
        let end = self.text.ceil_char_boundary(span.end as usize);
        Span::new(start as u32, end as u32)
    }

    #[inline]
    fn index(&self) -> &Lines {
        self.lines.get_or_init(|| Lines::of(&self.text))
    }

    /// Where each line starts, the empty one after a final newline included.
    #[inline]
    pub fn line_starts(&self) -> &[u32] {
        &self.index().starts
    }

    /// The 1-based line holding this offset.
    #[inline]
    pub fn line(&self, offset: u32) -> u32 {
        self.index().line(offset)
    }

    /// How many lines there are, counting the empty one after a final newline.
    pub fn line_count(&self) -> u32 {
        self.line_starts().len() as u32
    }

    /// How many `code_lines` there are.
    pub fn code_line_count(&self) -> u32 {
        match self.data {
            Some(start) => self.line(start) - 1,
            None if self.text.is_empty() => 0,
            None => self.line_count(),
        }
    }

    /// RuboCop's `processed_source.lines`, each with its 1-based number: up to an
    /// `__END__` section (see `data_start`), and with the empty one after a final newline.
    /// Any other way to take a file apart into lines gets one of these cases wrong.
    pub fn code_lines(&self) -> impl DoubleEndedIterator<Item = (u32, Span)> {
        (1..=self.code_line_count()).map(|line| (line, self.chomped(line)))
    }

    /// A line without what `chomp` takes off. Its `line_span` has the carriage return that
    /// is left of `\r\r\n`.
    fn chomped(&self, line: u32) -> Span {
        let mut line = self.line_span(line);
        let bytes = &self.text.as_bytes()[line.start as usize..line.end as usize];
        if bytes.last() == Some(&b'\r') {
            line.end -= 1;
        }
        line
    }

    /// What these 1-based lines hold, those of an `__END__` section left out. Counted
    /// once per file.
    pub fn tally(&self, lines: std::ops::RangeInclusive<u32>) -> LineTally {
        let up_to_each = self.tally.get_or_init(|| {
            let (bytes, starts) = (self.text.as_bytes(), self.line_starts());
            let count = self.code_line_count() as usize;
            let mut up_to_each = Vec::with_capacity(count + 1);
            let mut tally = LineTally::default();
            up_to_each.push(tally);
            for (line, &start) in starts[..count].iter().enumerate() {
                let end = starts
                    .get(line + 1)
                    .map_or(bytes.len(), |&next| next as usize);
                tally.add_bytes(&bytes[start as usize..end]);
                up_to_each.push(tally);
            }
            up_to_each
        });
        let up_to = |line: u32| up_to_each[(line as usize).min(up_to_each.len() - 1)];
        if lines.is_empty() {
            return LineTally::default();
        }
        let (before, last) = (up_to(lines.start().saturating_sub(1)), up_to(*lines.end()));
        LineTally {
            code: last.code - before.code,
            comments: last.comments - before.comments,
        }
    }

    /// A 1-based line without its newline.
    ///
    /// # Panics
    /// If there is no such line.
    pub fn line_span(&self, line: u32) -> Span {
        let starts = self.line_starts();
        let start = starts[line as usize - 1];
        let end = match starts.get(line as usize) {
            Some(next) => next - 1,
            None => self.text.len() as u32,
        };
        Span::new(start, end)
    }

    /// A 1-based line without its newline, or `""` past either end. RuboCop has no
    /// carriage return there either.
    pub fn line_text(&self, line: u32) -> &str {
        if line == 0 || line > self.line_count() {
            return "";
        }
        self.slice(self.chomped(line))
    }

    /// The 0-based column of an offset, in characters.
    pub fn column(&self, offset: u32) -> u32 {
        self.position(offset).1
    }

    /// The line and the column.
    pub(crate) fn position(&self, offset: u32) -> (u32, u32) {
        let line = self.line(offset);
        let start = self.line_starts()[line as usize - 1];
        (line, self.chars(Span::new(start, offset)))
    }

    pub(crate) fn is_on_line(&self, offset: u32, line: u32) -> bool {
        let starts = self.line_starts();
        starts[line as usize - 1] <= offset
            && starts.get(line as usize).is_none_or(|&next| offset < next)
    }

    /// An offset counted in characters from the start of the file.
    pub fn char_offset(&self, offset: u32) -> u32 {
        self.chars(Span::new(0, offset))
    }

    pub(crate) fn char_cursor(&self) -> CharCursor<'_> {
        CharCursor {
            source: self,
            byte: 0,
            char: 0,
        }
    }

    /// The length of a span in characters. What is past the end of the file, where
    /// RuboCop's ranges may go, counts as one per byte.
    pub fn chars(&self, span: Span) -> u32 {
        if self.single_byte {
            return span.len();
        }
        let size = self.text.len() as u32;
        let (start, end) = (span.start.min(size), span.end.min(size));
        let bytes = &self.text.as_bytes()[start as usize..end as usize];
        // Every byte but the continuation bytes starts a character.
        let inside = bytes.iter().filter(|&&b| (b as i8) >= -0x40).count() as u32;
        inside + span.len() - (end - start)
    }
}

/// Character offsets, each counted from the one before. Cheap for offsets that
/// are close together.
pub(crate) struct CharCursor<'s> {
    source: &'s Source,
    byte: u32,
    char: u32,
}

impl CharCursor<'_> {
    pub(crate) fn offset(&mut self, byte: u32) -> u32 {
        let between = Span::new(self.byte.min(byte), self.byte.max(byte));
        let chars = self.source.chars(between);
        if byte >= self.byte {
            self.char += chars;
        } else {
            self.char -= chars;
        }
        self.byte = byte;
        self.char
    }

    /// The span with its ends counted in characters.
    pub(crate) fn span(&mut self, span: Span) -> Span {
        Span::new(self.offset(span.start), self.offset(span.end))
    }
}

/// Whether the source is binary. Mirrors `Parser::Source::Buffer.recognize_encoding`.
fn check_encoding(bytes: &[u8]) -> Result<bool, SourceError> {
    let Some(name) = magic_encoding(bytes) else {
        return Ok(false);
    };
    let ascii = || bytes.is_ascii();
    match name.to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" | "utf8-mac" | "utf-8-mac" => Ok(false),
        "ascii-8bit" | "binary" => Ok(true),
        "us-ascii" | "ascii" if !ascii() => Err(SourceError::Invalid(
            "Invalid byte sequence in us-ascii.".into(),
        )),
        "us-ascii" | "ascii" => Ok(false),
        // Supersets of ASCII, so an ASCII file reads the same in them.
        other
            if ascii()
                && [
                    "iso-8859-",
                    "windows-125",
                    "euc-jp",
                    "shift_jis",
                    "windows-31j",
                ]
                .iter()
                .any(|known| other.starts_with(known)) =>
        {
            Ok(false)
        }
        _ => Err(SourceError::UnknownEncoding(name.to_owned())),
    }
}

fn magic_encoding(bytes: &[u8]) -> Option<&str> {
    if bytes.starts_with(b"\xef\xbb\xbf") {
        return None;
    }
    let mut lines = bytes.splitn(3, |&b| b == b'\n');
    let mut line = lines.next()?;
    if line.starts_with(b"#!") {
        line = lines.next()?;
    }
    if !line.starts_with(b"#") || memchr::memmem::find(line, b"coding").is_none() {
        return None;
    }
    let mut rest = line;
    while let Some(at) = memchr::memmem::find(rest, b"coding") {
        let before = &rest[..at];
        let before = before.strip_suffix(b"en").unwrap_or(before);
        let after = rest[at + 6..].trim_ascii_start();
        rest = &rest[at + 6..];
        let bounded = before
            .last()
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'#');
        let (true, Some((b':' | b'=', value))) = (bounded, after.split_first()) else {
            continue;
        };
        let value = value.trim_ascii_start();
        let len = value
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            .count();
        let name = std::str::from_utf8(&value[..len]).ok()?;
        if name.is_empty() {
            continue;
        }
        if name.eq_ignore_ascii_case("utf8-mac") {
            return Some(name);
        }
        // Emacs puts the line ending after the encoding.
        let suffixes = ["-unix", "-dos", "-mac"];
        return Some(
            suffixes
                .iter()
                .find_map(|s| name.strip_suffix(s))
                .unwrap_or(name),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(text: &str) -> Source {
        Source::new("t.rb", text.as_bytes().to_vec()).unwrap()
    }

    #[test]
    fn columns_count_characters() {
        let src = source("a = 1\n\u{e9}\u{1f600}b = 2\n");
        let b = src.text().find('b').unwrap() as u32;
        assert_eq!((src.line(b), src.column(b)), (2, 2));
        assert_eq!(src.char_offset(b), 8);
        assert_eq!(src.line_text(2), "\u{e9}\u{1f600}b = 2");
    }

    #[test]
    fn a_line_is_found_from_any_offset() {
        let gaps = [0, 0, 1, 62, 63, 64, 65, 0, 300, 1, 0];
        for from in 0..gaps.len() {
            let line = |gap: &usize| "a".repeat(*gap) + "\n";
            let text: String = gaps[from..].iter().map(line).collect();
            let source = Source::of("a.rb", text.clone());
            let mut expected = 1;
            for offset in 0..=text.len() {
                assert_eq!(source.line(offset as u32), expected, "{from} {offset}");
                expected += u32::from(text.as_bytes().get(offset) == Some(&b'\n'));
            }
        }
        assert_eq!(Source::of("a.rb", String::new()).line(0), 1);
    }

    #[test]
    fn lines_are_tallied_by_what_they_hold() {
        let text = "a\n\n \t# b\n\0 \0\n\0#\n  c # d\n__END__\ne\n";
        let mut source = Source::of("a.rb", text.into());
        source.set_data(text.find('d').map(|last| last as u32));
        let tally = |lines| {
            let LineTally { code, comments } = source.tally(lines);
            (code, comments)
        };
        assert_eq!(tally(1..=6), (3, 1));
        assert_eq!(tally(1..=100), (3, 1));
        assert_eq!(tally(2..=4), (0, 1));
        assert_eq!(tally(5..=5), (1, 0));
        #[expect(clippy::reversed_empty_ranges)]
        let none = tally(5..=4);
        assert_eq!(none, (0, 0));
    }

    #[test]
    fn a_line_ends_before_its_newline() {
        let src = source("ab\n\ncd");
        assert_eq!(src.line(2), 1);
        assert_eq!(src.line(3), 2);
        assert_eq!(src.line(6), 3);
        assert_eq!(
            (1..=4).map(|l| src.line_text(l)).collect::<Vec<_>>(),
            ["ab", "", "cd", ""]
        );
        // As `chomp` has it, which takes one.
        let src = source("a\r\r\n\r\r\nb\r");
        assert_eq!(
            (1..=3).map(|l| src.line_text(l)).collect::<Vec<_>>(),
            ["a", "", "b"]
        );
        let lines = src.code_lines().map(|(line, at)| (line, at.start, at.end));
        assert_eq!(lines.collect::<Vec<_>>(), [(1, 0, 1), (2, 3, 3), (3, 5, 6)]);
    }

    #[test]
    fn crlf_is_normalized_and_the_original_kept() {
        let src = source("a\r\nb\r\n");
        assert_eq!(src.text(), "a\nb\n");
        assert_eq!(src.raw(), b"a\r\nb\r\n");
        assert!(src.has_crlf());
    }

    #[test]
    fn a_byte_order_mark_is_one_character() {
        let src = source("\u{feff}a\n");
        assert_eq!(src.column(3), 1);
    }

    #[test]
    fn encodings() {
        let read = |bytes: &[u8]| Source::new("t.rb", bytes.to_vec());
        assert!(read(b"# encoding: utf-8-unix\n").is_ok());
        assert!(read(b"#!ruby\n# -*- coding: iso-8859-1 -*-\n").is_ok());
        assert_eq!(
            read(b"# coding: iso-8859-1\n'\xe9'").unwrap_err(),
            SourceError::UnknownEncoding("iso-8859-1".into())
        );
        assert!(matches!(
            read(b"'\xe9'").unwrap_err(),
            SourceError::Invalid(_)
        ));
        let binary = read("# encoding: ascii-8bit\n'\u{e9}' + 1".as_bytes()).unwrap();
        assert_eq!(binary.column(binary.text().find('+').unwrap() as u32), 5);
    }
}
