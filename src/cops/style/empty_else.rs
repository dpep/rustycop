//! Adapted from RuboCop's `style/empty_else.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyElse", |config| {
        // Whether an empty `else` counts, and one with `nil`.
        let styles = [
            ("empty", (true, false)),
            ("nil", (false, true)),
            ("both", (true, true)),
        ];
        let (empty, nil) = EnforcedStyle::new(config, &styles)?.chosen();
        let needed = config.for_cop("Style/MissingElse");
        let is_needed = config.is_enabled("Style/MissingElse");
        let needed = needed.get("EnforcedStyle").filter(|_| is_needed);
        Ok(EmptyElse {
            empty,
            nil,
            allows_comments: config.is_on("AllowComments"),
            needed: needed.and_then(Value::as_str).map(str::to_owned),
        })
    })
}

struct EmptyElse {
    empty: bool,
    nil: bool,
    allows_comments: bool,
    /// What `Style/MissingElse` wants an `else` of.
    needed: Option<String>,
}

impl Cop for EmptyElse {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If, Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(at) = node.loc(Part::Else).filter(|_| !node.is_ternary()) else {
            return;
        };
        let is_offense = match node.else_branch() {
            None => self.empty,
            Some(branch) => self.nil && branch.kind() == Kind::Nil,
        };
        if !is_offense || self.allows_comments && has_comment(node, cx) {
            return;
        }
        cx.offense_with_fix(at, "Redundant `else`-clause.", |fixer, cx| {
            let needed = self.needed.as_deref().unwrap_or_default();
            if needed == "both" || needed == node.kind().name() || has_comment(node, cx) {
                return;
            }
            let base = std::iter::once(node).chain(node.ancestors());
            let end = base
                .filter(|it| it.is_any(&[Kind::If, Kind::Case, Kind::When]))
                .find_map(|it| it.loc(Part::End));
            if let Some(end) = end {
                fixer.remove(Span::new(at.start, end.start));
            }
        });
    }
}

/// `comment_in_else?`, which for an `if` means from its first `elsif`.
fn has_comment(node: Node<'_>, cx: &Cx<'_>) -> bool {
    let mut whole = std::iter::once(node).chain(node.ancestors());
    let Some(whole) = whole.find(|it| !it.is_elsif()) else {
        return false;
    };
    whole.loc(Part::Else).is_some_and(|from| {
        let mut lines = cx.line(from.start)..=whole.last_line();
        lines.any(|line| cx.comment_on_line(line).is_some())
    })
}
