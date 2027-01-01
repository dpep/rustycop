use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::parser_tokens::last_token_start;
use crate::cops::support::range_help::offset_by;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Native,
    Lf,
    Crlf,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EndOfLine", |config| {
        let styles = [
            ("native", Style::Native),
            ("lf", Style::Lf),
            ("crlf", Style::Crlf),
        ];
        let style = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(EndOfLine {
            wants_crlf: style == Style::Crlf || style == Style::Native && cfg!(windows),
            forgives_last_line: style == Style::Crlf,
        })
    })
}

struct EndOfLine {
    wants_crlf: bool,
    forgives_last_line: bool,
}

impl Cop for EndOfLine {
    fn interests(&self) -> Interests {
        Interests::new().tokens()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let source = cx.source();
        let raw = source.raw();
        if !self.wants_crlf && !source.has_crlf() && !raw.ends_with(b"\r") {
            return;
        }
        let count = match last_token_start(cx.tokens(), cx) {
            Some(start) => cx.line(start),
            None => source.code_line_count(),
        };
        let lines = raw.split_inclusive(|&byte| byte == b'\n');
        let found = (1..=count).zip(lines).find(|&(line, text)| {
            if self.wants_crlf {
                let is_forgiven = self.forgives_last_line && line == count;
                !text.ends_with(b"\r\n") && !(is_forgiven && !text.ends_with(b"\n"))
            } else {
                text.ends_with(b"\r\n") || text.ends_with(b"\r")
            }
        });
        let Some((line, text)) = found else {
            return;
        };
        // As many characters as the line has on disk, and so one of the next line.
        let length = String::from_utf8_lossy(text).chars().count() as u32;
        let start = source.line_span(line).start;
        let end = offset_by(cx, start, length.into());
        let beyond = length - source.chars(Span::new(start, end));
        let message = if self.wants_crlf {
            "Carriage return character missing."
        } else {
            "Carriage return character detected."
        };
        cx.offense(Span::new(start, end + beyond), message);
    }
}
