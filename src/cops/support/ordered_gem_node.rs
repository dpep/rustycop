//! Declarations of gems in alphabetical order: RuboCop's `OrderedGemNode` and
//! `OrderedGemCorrector`.

use crate::cops::support::ast_with_comments::comments_of;
use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::util::swap;
use crate::plugin::{CopConfig, Cx, Node, Span};

pub struct GemOrder {
    comments_separate: bool,
    considers_punctuation: bool,
}

impl GemOrder {
    pub fn new(config: &CopConfig) -> Self {
        Self {
            comments_separate: config.is_on("TreatCommentsAsGroupSeparators"),
            considers_punctuation: config.is_on("ConsiderPunctuation"),
        }
    }

    /// Reports `current` if it is right below `previous` but should be above. `rule` is the
    /// message's first part, and `what` the name of such a declaration.
    pub fn check<'a>(
        &self,
        [previous, current]: [Node<'a>; 2],
        rule: &str,
        what: &str,
        cx: &mut Cx<'a>,
    ) {
        let name = |node: Node<'a>| node.first_argument().and_then(Node::str_value);
        let (Some(before), Some(after)) = (name(previous), name(current)) else {
            return;
        };
        let start = self.start(current, cx);
        if previous.last_line() + 1 != cx.line(start)
            || self.canonical(after) >= self.canonical(before)
        {
            return;
        }
        let message = format!("{rule} {what} `{after}` should appear before `{before}`.");
        cx.offense_with_fix(current, message, |fixer, cx| {
            let current = self.with_comment(current, cx);
            let previous = self.with_comment(previous, cx);
            let code = cx.text(current);
            if code.ends_with('\n') {
                swap(fixer, current, previous, cx);
            } else {
                fixer.insert_before(previous, format!("{code}\n"));
                fixer.remove(current);
            }
        });
    }

    fn canonical(&self, name: &str) -> String {
        if self.considers_punctuation {
            return name.to_lowercase();
        }
        name.replace(['-', '_'], "").to_lowercase()
    }

    /// `get_source_range`, as far as it says where the declaration starts.
    fn start<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) -> u32 {
        let comments = if self.comments_separate {
            Vec::new()
        } else {
            comments_of(cx, node)
        };
        comments
            .first()
            .map_or(node.span(), |comment| comment.span)
            .start
    }

    /// `declaration_with_comment`
    fn with_comment<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) -> Span {
        let start = self.start(node, cx);
        by_whole_lines_with_newline(cx, Span::new(start, node.span().end))
    }
}
