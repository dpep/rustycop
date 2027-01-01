//! Adapted from RuboCop's `lint/misplaced_magic_comment.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::magic_comment::{Magic, MagicComment};
use crate::cops::support::range_help::{
    Side, Space, by_whole_lines_with_newline, with_surrounding_space,
};
use crate::cops::support::source_lines::looks_like_comment;
use crate::plugin::{Comment, Cop, CopDef, Cx, Fixer, Interests, Span, TokenKind};

const ENCODING: &str = "The `encoding` magic comment is ignored unless placed on the first \
                        line (or below a shebang on the first line).";
const AFTER_CODE: &str = "The `frozen_string_literal` magic comment is ignored after any code.";
const ABOVE_SHEBANG: &str = "A magic comment above a shebang renders the shebang ineffective.";

const BINARY: &str = "a magic comment whose letters are no letters in the file's encoding";
const UNCLEAR: &str = "where Ruby runs decides what the encoding is";

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/MisplacedMagicComment", |_| Ok(MisplacedMagicComment))
}

struct MisplacedMagicComment;

impl Cop for MisplacedMagicComment {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let mut comments = cx.comments().iter();
        let shebang = comments.find(|comment| {
            comment.line > 1
                && cx.text(**comment).starts_with("#!")
                && starts_its_line(**comment, cx)
        });
        if let Some(shebang) = shebang
            && is_below_magic_comments(*shebang, cx)
        {
            cx.offense(*shebang, ABOVE_SHEBANG);
        }
        let is_binary = cx.source().is_binary();
        for &comment in cx.comments() {
            let Some(magic) = written_alone(comment, cx) else {
                continue;
            };
            if is_binary && !cx.text(comment).is_ascii() {
                return cx.hand_over(BINARY);
            }
            if let Some(name) = magic.value(Magic::Encoding) {
                if is_misplaced_encoding(comment, cx) {
                    check_encoding(comment, &name, cx);
                }
            } else if magic.is_specified(Magic::FrozenStringLiteral) {
                check_after_code(comment, cx);
            }
        }
    }
}

/// Ruby's encodings, each with its other names. Those that depend on where Ruby runs are
/// missing, such as `locale`.
const ENCODINGS: &str = "\
    ascii-8bit binary; utf-8 cp65001; us-ascii ascii ansi_x3.4-1968 646; \
    utf-16be ucs-2be; utf-16le; utf-32be ucs-4be; utf-32le ucs-4le; utf-16; utf-32; \
    utf8-mac utf-8-mac utf-8-hfs; euc-jp eucjp; \
    windows-31j cp932 cswindows31j sjis pck; big5; big5-hkscs big5-hkscs:2008; \
    big5-uao; cesu-8; cp949; emacs-mule; euc-kr euckr; euc-tw euctw; gb18030; \
    gbk cp936; iso-8859-1 iso8859-1; iso-8859-2 iso8859-2; iso-8859-3 iso8859-3; \
    iso-8859-4 iso8859-4; iso-8859-5 iso8859-5; iso-8859-6 iso8859-6; \
    iso-8859-7 iso8859-7; iso-8859-8 iso8859-8; iso-8859-9 iso8859-9; \
    iso-8859-10 iso8859-10; iso-8859-11 iso8859-11; iso-8859-13 iso8859-13; \
    iso-8859-14 iso8859-14; iso-8859-15 iso8859-15; iso-8859-16 iso8859-16; \
    koi8-r cp878; koi8-u; shift_jis; windows-1250 cp1250; windows-1251 cp1251; \
    windows-1252 cp1252; windows-1253 cp1253; windows-1254 cp1254; windows-1257 cp1257; \
    ibm437 cp437; ibm720 cp720; ibm737 cp737; ibm775 cp775; cp850 ibm850; ibm852; \
    cp852; ibm855; cp855; ibm857 cp857; ibm860 cp860; ibm861 cp861; ibm862 cp862; \
    ibm863 cp863; ibm864 cp864; ibm865 cp865; ibm866 cp866; ibm869 cp869; \
    windows-1258 cp1258; gb1988; maccenteuro; maccroatian; maccyrillic; macgreek; \
    maciceland; macroman; macromania; macthai; macturkish; macukraine; cp950; cp951; \
    ibm037 ebcdic-cp-us; stateless-iso-2022-jp; eucjp-ms euc-jp-ms; cp51932; \
    euc-jis-2004 euc-jisx0213; gb2312 euc-cn euccn; gb12345; iso-2022-jp iso2022-jp; \
    iso-2022-jp-2 iso2022-jp2; cp50220; cp50221; windows-1256 cp1256; \
    windows-1255 cp1255; tis-620; windows-874 cp874; macjapanese macjapan; \
    utf-7 cp65000; utf8-docomo; sjis-docomo; utf8-kddi; sjis-kddi; iso-2022-jp-kddi; \
    stateless-iso-2022-jp-kddi; utf8-softbank; sjis-softbank";
const VAGUE: [&str; 4] = ["locale", "external", "filesystem", "internal"];

/// What Ruby makes of an encoding's name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Named {
    /// The same for all names of an encoding.
    Known(usize),
    Unknown,
    /// This depends on where Ruby runs.
    Unclear,
}

fn encoding(name: &str) -> Named {
    if VAGUE.iter().any(|vague| vague.eq_ignore_ascii_case(name)) {
        return Named::Unclear;
    }
    let is_it = |names: &str| {
        names
            .split(' ')
            .any(|known| known.eq_ignore_ascii_case(name))
    };
    match ENCODINGS.split("; ").position(is_it) {
        Some(number) => Named::Known(number),
        None => Named::Unknown,
    }
}

fn check_encoding(comment: Comment, name: &str, cx: &mut Cx<'_>) {
    let named = encoding(name);
    if named == Named::Unknown {
        return;
    }
    let effective = effective_encoding(cx).map(|name| encoding(&name));
    if named == Named::Unclear || effective == Some(Named::Unclear) {
        return cx.hand_over(UNCLEAR);
    }
    cx.offense_with_fix(comment, ENCODING, |fixer, cx| match effective {
        None => move_to(encoding_line(cx), comment, fixer, cx),
        Some(effective) if effective == named => fixer.remove(with_its_space(comment, cx)),
        Some(_) => {}
    });
}

fn check_after_code(comment: Comment, cx: &mut Cx<'_>) {
    let mut code = cx.tokens().iter();
    let code = code.find(|token| token.kind != TokenKind::Comment);
    if !code.is_some_and(|code| comment.span.start > code.span.start) {
        return;
    }
    cx.offense_with_fix(comment, AFTER_CODE, |fixer, cx| {
        let line = encoding_line(cx);
        if effective_encoding(cx).is_some() {
            return move_to(line + 1, comment, fixer, cx);
        }
        // An encoding that is to go there as well goes first.
        let others = cx.comments().iter().filter_map(|other| {
            let name = written_alone(*other, cx)?.value(Magic::Encoding)?;
            is_misplaced_encoding(*other, cx).then(|| encoding(&name))
        });
        let others: Vec<Named> = others.filter(|other| *other != Named::Unknown).collect();
        if others.contains(&Named::Unclear) {
            cx.hand_over(UNCLEAR);
        } else if others.is_empty() {
            move_to(line, comment, fixer, cx);
        }
    });
}

/// A magic comment with no other comment inside.
fn written_alone<'a>(comment: Comment, cx: &Cx<'a>) -> Option<MagicComment<'a>> {
    let text = cx.text(comment);
    // All that matter here have one of these words.
    let has = |word: &[u8]| {
        let mut words = text.as_bytes().windows(word.len());
        words.any(|found| found.eq_ignore_ascii_case(word))
    };
    if !text.is_ascii() || has(b"coding") || has(b"frozen") {
        let is_alone = !text.strip_prefix('#')?.contains('#');
        return is_alone.then(|| MagicComment::parse(text));
    }
    None
}

/// The line where an encoding counts.
fn encoding_line(cx: &Cx<'_>) -> u32 {
    if cx.source().text().starts_with("#!") {
        2
    } else {
        1
    }
}

/// The encoding of the comment that sets it.
fn effective_encoding(cx: &Cx<'_>) -> Option<String> {
    let comment = cx.comment_on_line(encoding_line(cx))?;
    let magic = MagicComment::parse(cx.text(*comment));
    looks_like_comment(cx.line_text(comment.line)).then(|| magic.value(Magic::Encoding))?
}

fn is_misplaced_encoding(comment: Comment, cx: &Cx<'_>) -> bool {
    let is_effective =
        comment.line == encoding_line(cx) && looks_like_comment(cx.line_text(comment.line));
    !is_effective && !is_below_magic_comments(comment, cx)
}

fn is_below_magic_comments(comment: Comment, cx: &Cx<'_>) -> bool {
    (1..comment.line).all(|line| {
        let text = cx.line_text(line);
        (line == 1 && text.starts_with("#!")) || MagicComment::parse(text).is_valid()
    })
}

fn starts_its_line(comment: Comment, cx: &Cx<'_>) -> bool {
    cx.column(comment.span.start) == 0
}

fn with_its_space(comment: Comment, cx: &Cx<'_>) -> Span {
    if looks_like_comment(cx.line_text(comment.line)) {
        return by_whole_lines_with_newline(cx, comment);
    }
    let side = Side::Left;
    let space = Space {
        side,
        ..Space::default()
    };
    with_surrounding_space(cx, comment, space)
}

fn move_to(line: u32, comment: Comment, fixer: &mut Fixer, cx: &Cx<'_>) {
    fixer.remove(with_its_space(comment, cx));
    let (at, text) = (cx.source().line_span(line), cx.text(comment));
    if comment.line < line {
        fixer.insert_after(at, format!("\n{text}"));
    } else {
        fixer.insert_before(at, format!("{text}\n"));
    }
}
