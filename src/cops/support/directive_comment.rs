//! RuboCop's `DirectiveComment`, as far as cops ask one comment about itself.

use crate::plugin::{Comment, Cx, Mode, WrittenDirective};

/// `enabled?`: it turns cops on.
pub fn enables(comment: &Comment, cx: &Cx<'_>) -> bool {
    let directive = cx.directive(comment);
    let directive = directive.and_then(|at| WrittenDirective::each(cx.text(at)).next());
    directive.is_some_and(|it| matches!(it.mode(), Mode::Enable | Mode::EnableNext))
}
