//! Adapted from RuboCop's `layout/heredoc_indentation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::heredoc::{self, indent_level};
use crate::cops::support::source_lines::{code_line, is_blank, lines_of};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/HeredocIndentation", |config| {
        let extensions = config.all_cops("ActiveSupportExtensionsEnabled");
        let lines = config.for_cop("Layout/LineLength");
        let has_max = config.is_enabled("Layout/LineLength") && !lines.is_on("AllowHeredoc");
        Ok(HeredocIndentation {
            width: Alignment::new(config).width.max(0) as usize,
            has_squish: extensions.is_some_and(Value::is_truthy),
            max_length: match has_max {
                true => Some(lines.limit_or("Max", 120)?),
                false => None,
            },
        })
    })
    .min_ruby(2, 3)
}

struct HeredocIndentation {
    width: usize,
    has_squish: bool,
    max_length: Option<i64>,
}

impl Cop for HeredocIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let mut reported: Option<Span> = None;
        for heredoc in heredoc::all(cx) {
            // Inside one that is reported, its own correction would be lost.
            if reported.is_some_and(|around| around.contains(heredoc.span())) {
                continue;
            }
            if self.check(heredoc, cx) {
                reported = heredoc.loc(Part::HeredocBody);
            }
        }
    }
}

impl HeredocIndentation {
    fn check<'a>(&self, heredoc: Node<'a>, cx: &mut Cx<'a>) -> bool {
        let (Some(body_at), Some(end_at)) = (
            heredoc.loc(Part::HeredocBody),
            heredoc.loc(Part::HeredocEnd),
        ) else {
            return false;
        };
        let body = cx.text(body_at);
        if is_blank(body) {
            return false;
        }
        let level = indent_level(body);
        let opening = heredoc.source();
        let is_squiggly = opening.starts_with("<<~");
        let base = code_line(cx, heredoc.first_line()).map_or(0, indent_level);
        let wanted = base + self.width;
        if is_squiggly && level == wanted {
            return false;
        }
        let is_squished = self.has_squish && is_squished(heredoc);
        if !is_squiggly && level != 0 && !is_squished {
            return false;
        }
        if self.would_be_too_long(body, wanted as i64 - level as i64) {
            return false;
        }
        let width = self.width;
        let message = if is_squiggly {
            format!("Use {width} spaces for indentation in a heredoc.")
        } else {
            let kind = if opening.starts_with("<<-") {
                "<<-"
            } else {
                "<<"
            };
            format!(
                "Use {width} spaces for indentation in a heredoc by using `<<~` instead of `{kind}`."
            )
        };
        cx.offense_with_fix(body_at, message, |fixer, cx| {
            if is_squiggly || is_squished {
                fixer.replace(body_at, indented(body, level, wanted));
                let end = cx.text(end_at);
                let end_level = indent_level(end);
                let end = match end_level < base {
                    true => indented(end, end_level, base),
                    false => end.to_owned(),
                };
                fixer.replace(end_at, end);
            }
            if !is_squiggly {
                let rest = opening.trim_start_matches("<<");
                let rest = rest.strip_prefix('-').unwrap_or(rest);
                fixer.replace(heredoc, format!("<<~{rest}"));
            }
        });
        true
    }

    /// `line_too_long?`
    fn would_be_too_long(&self, body: &str, by: i64) -> bool {
        self.max_length.is_some_and(|max| {
            let longest = lines_of(body).map(|line| line.chars().count()).max();
            longest.unwrap_or(0) as i64 + by >= max
        })
    }
}

/// `<<A.squish`
fn is_squished(heredoc: Node<'_>) -> bool {
    heredoc.parent().is_some_and(|call| {
        call.kind() == Kind::Send
            && matches!(call.method_name(), Some("squish" | "squish!"))
            && !call.has_arguments()
    })
}

/// With another indentation on each line that has this one. Without one, that is every
/// line, blank ones included.
fn indented(code: &str, from: usize, to: usize) -> String {
    let mut new = String::with_capacity(code.len());
    for line in code.split_inclusive('\n') {
        let is_horizontal = |byte: &u8| is_space((*byte).into()) && !matches!(byte, b'\n' | b'\r');
        let start = line.as_bytes().get(..from);
        if start.is_some_and(|start| start.iter().all(is_horizontal)) {
            new.extend(std::iter::repeat_n(' ', to));
            new.push_str(&line[from..]);
        } else {
            new.push_str(line);
        }
    }
    new
}
