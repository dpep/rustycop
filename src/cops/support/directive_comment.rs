//! RuboCop's `DirectiveComment`, and what directives mean to a cop itself.

use crate::plugin::{Comment, Cx, Mode, Span, WrittenDirective};

/// `enabled?`: it turns cops on.
pub fn enables(comment: &Comment, cx: &Cx<'_>) -> bool {
    let directive = cx.directive(comment);
    let directive = directive.and_then(|at| WrittenDirective::each(cx.text(at)).next());
    directive.is_some_and(|it| matches!(it.mode(), Mode::Enable | Mode::EnableNext))
}

/// Whether an offense there is suppressed. RuboCop doesn't correct it then, so a cop that
/// raises or gives up while it corrects still reports it.
pub fn is_disabled_in(at: impl Into<Span>, cop: &str, cx: &Cx<'_>) -> bool {
    let at = at.into();
    (cx.line(at.start)..=cx.line(at.end)).any(|line| cx.is_disabled_at(cop, line))
}
