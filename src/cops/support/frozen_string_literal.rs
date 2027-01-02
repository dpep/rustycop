//! Whether a string literal is frozen: RuboCop's `FrozenStringLiteral`.

use super::magic_comment::{Magic, MagicComment, leading_comment_lines};
use crate::plugin::{CopConfig, Cx, Kind, Node, Value};

#[derive(Clone, Copy, Debug)]
pub struct FrozenStringLiteral {
    by_default: bool,
    /// Ruby 2.7 also freezes strings with interpolations.
    with_interpolation: bool,
}

/// What the file's magic comment says.
struct Comment(Option<bool>);

impl FrozenStringLiteral {
    pub fn new(config: &CopConfig) -> Self {
        let by_default = config.all_cops("StringLiteralsFrozenByDefault");
        Self {
            by_default: by_default.is_some_and(Value::is_truthy),
            with_interpolation: config.target_ruby() < (3, 0),
        }
    }

    /// `frozen_string_literal?`
    pub fn is_frozen(self, node: Node<'_>, cx: &mut Cx<'_>) -> bool {
        let may_be_frozen =
            node.kind() == Kind::Dstr && self.with_interpolation || is_uninterpolated(node);
        may_be_frozen && self.is_enabled(cx)
    }

    /// `frozen_string_literals_enabled?`
    pub fn is_enabled(self, cx: &mut Cx<'_>) -> bool {
        if cx.state::<Option<Comment>>().is_none() {
            let mut comments = leading_comment_lines(cx).map(MagicComment::parse);
            let comment = comments.find(|it| it.is_specified(Magic::FrozenStringLiteral));
            let says = comment.map(|it| it.frozen_string_literal() == Some(true));
            *cx.state() = Some(Comment(says));
        }
        let comment = cx.state::<Option<Comment>>().as_ref();
        comment
            .and_then(|comment| comment.0)
            .unwrap_or(self.by_default)
    }
}

/// `uninterpolated_string?` or `uninterpolated_heredoc?`
pub fn is_uninterpolated(node: Node<'_>) -> bool {
    use Kind::*;
    match node.kind() {
        Str => true,
        Dstr => !node
            .descendants()
            .any(|n| n.is_any(&[Begin, Ivar, Cvar, Gvar])),
        _ => false,
    }
}
