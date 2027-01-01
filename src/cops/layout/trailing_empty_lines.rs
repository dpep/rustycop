use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/TrailingEmptyLines", |config| {
        let styles = [("final_newline", false), ("final_blank_line", true)];
        let style = EnforcedStyle::new(config, &styles)?;
        Ok(TrailingEmptyLines {
            wants_blank_line: style.chosen(),
        })
    })
}

struct TrailingEmptyLines {
    wants_blank_line: bool,
}

impl Cop for TrailingEmptyLines {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let text = cx.source().text();
        let code = text.trim_end_matches(is_space);
        let blank_lines = text[code.len()..].matches('\n').count() as i64 - 1;
        let wanted = i64::from(self.wants_blank_line);
        // `%` and a newline open a string that the next newline closes.
        if blank_lines == wanted
            || text.is_empty()
            || text.contains("__END__")
            || text.ends_with("%\n\n")
        {
            return;
        }
        let message = match blank_lines {
            -1 => "Final newline missing.".to_owned(),
            0 => "Trailing blank line missing.".to_owned(),
            _ => {
                let instead = if self.wants_blank_line {
                    "instead of 1 "
                } else {
                    ""
                };
                format!("{blank_lines} trailing blank lines {instead}detected.")
            }
        };
        let (start, end) = (code.len() as u32, text.len() as u32);
        let reported = Span::new((start + 1).min(end), end);
        cx.offense_with_fix(reported, message, |fixer, _| {
            let newlines = if self.wants_blank_line { "\n\n" } else { "\n" };
            fixer.replace(Span::new(start, end), newlines);
        });
    }
}
