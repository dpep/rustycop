//! Adapted from RuboCop's `layout/leading_comment_space.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/LeadingCommentSpace", |config| {
        Ok(LeadingCommentSpace {
            allows_doxygen: config.is_on("AllowDoxygenCommentStyle"),
            allows_gemfile_ruby: config.is_on("AllowGemfileRubyComment"),
            allows_rbs: config.is_on("AllowRBSInlineAnnotation"),
            allows_steep: config.is_on("AllowSteepAnnotation"),
            allows_yard: config.is_on("AllowYARDCommentBlockSeparator"),
        })
    })
}

struct LeadingCommentSpace {
    allows_doxygen: bool,
    allows_gemfile_ruby: bool,
    allows_rbs: bool,
    allows_steep: bool,
    allows_yard: bool,
}

impl Cop for LeadingCommentSpace {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let file = cx.path().rsplit('/').next().unwrap_or_default();
        // The line of the last comment that continues a shebang.
        let mut shebang = None;
        for comment in cx.comments() {
            let text = cx.text(*comment);
            if !lacks_space(text) {
                continue;
            }
            if text.starts_with("#!") && (comment.line == 1 || shebang == Some(comment.line - 1)) {
                shebang = Some(comment.line);
                continue;
            }
            let is_options = comment.line == 1 && file == "config.ru" && text.starts_with("#\\");
            if is_options || self.is_allowed(text, file) {
                continue;
            }
            let start = comment.span.start;
            cx.offense_with_fix(*comment, "Missing space after `#`.", |fixer, _| {
                fixer.insert_after(Span::new(start, start + 1), " ");
            });
        }
    }
}

impl LeadingCommentSpace {
    fn is_allowed(&self, text: &str, file: &str) -> bool {
        let is_rbs = || {
            let type_arguments = text.strip_prefix("#[").and_then(|rest| rest.rfind(']'));
            text.starts_with("#:") || text.starts_with("#|") || type_arguments > Some(0)
        };
        self.allows_doxygen && text.starts_with("#*")
            || self.allows_gemfile_ruby && file == "Gemfile" && text.starts_with("#ruby")
            || self.allows_rbs && is_rbs()
            || self.allows_steep && (text.starts_with("#$") || text.starts_with("#:"))
            || self.allows_yard
                && (text.strip_prefix("#-")).is_some_and(|rest| rest.chars().all(is_space))
    }
}

fn lacks_space(comment: &str) -> bool {
    let after = comment.trim_start_matches('#').chars().next();
    comment.starts_with('#')
        && after.is_some_and(|c| !is_space(c) && c != '=')
        && !comment.starts_with("#++")
        && !comment.starts_with("#--")
}
