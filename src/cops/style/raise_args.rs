//! Adapted from RuboCop's `style/raise_args.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_ignored_node};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RaiseArgs", |config| {
        let styles = [("compact", true), ("exploded", false)];
        Ok(RaiseArgs {
            is_compact: EnforcedStyle::new(config, &styles)?,
            allowed: config.names("AllowedCompactTypes"),
        })
    })
}

struct RaiseArgs {
    /// `raise A.new(b)`, not `raise A, b`.
    is_compact: EnforcedStyle<bool>,
    allowed: Vec<String>,
}

impl Cop for RaiseArgs {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["raise", "fail"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.receiver().is_some() {
            return;
        }
        let mut arguments = node.arguments();
        let (first, second) = (arguments.next(), arguments.next());
        if self.is_compact.chosen() {
            let (Some(exception), Some(text)) = (first, second) else {
                return self.is_compact.correct_style_detected(cx);
            };
            let only_text = text.right_sibling().is_none().then_some(text);
            self.check_exploded(node, exception, only_text, cx);
        } else {
            let Some(exception) = first.filter(|_| second.is_none()) else {
                return self.is_compact.correct_style_detected(cx);
            };
            self.check_compact(node, exception, cx);
        }
    }
}

impl RaiseArgs {
    /// `raise a, b`. Without `text` there is more, and no fix.
    fn check_exploded<'a>(
        &self,
        node: Node<'a>,
        exception: Node<'a>,
        text: Option<Node<'a>>,
        cx: &mut Cx<'a>,
    ) {
        let first = exception.first_argument();
        if exception.kind() == Kind::Send && first.is_some_and(|it| it.kind() == Kind::Hash)
            || is_new(exception) && first.is_some()
        {
            return;
        }
        let method = node.method_name().unwrap_or_default();
        let message = format!("Provide an exception object as an argument to `{method}`.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            self.fix(node, cx, || {
                let Some(text) = text else {
                    return;
                };
                let class = exception.receiver().filter(|_| is_new(exception));
                let class = class.unwrap_or(exception);
                if node.is_parenthesized() && has_heredoc(text) {
                    fixer.replace(Span::new(class.span().end, text.span().start), ".new(");
                    return fixer.insert_after(text, ")");
                }
                let argument = format!("{}.new({})", class.source(), text.source());
                fixer.replace(node, with_arguments(node, &argument));
            });
        });
    }

    /// `raise a.new(b)`
    fn check_compact<'a>(&self, node: Node<'a>, exception: Node<'a>, cx: &mut Cx<'a>) {
        let Some(class) = exception.receiver().filter(|_| is_new(exception)) else {
            return;
        };
        let text = exception.first_argument();
        let passes_others = |it: Node<'_>| {
            let kinds = [
                Kind::Hash,
                Kind::ForwardedRestarg,
                Kind::Splat,
                Kind::ForwardedKwrestarg,
                Kind::ForwardedArgs,
            ];
            it.right_sibling().is_some() || it.is_any(&kinds)
        };
        let is_allowed = |name: String| self.allowed.contains(&name);
        if text.is_some_and(passes_others) || class.const_name().is_some_and(is_allowed) {
            return;
        }
        let method = node.method_name().unwrap_or_default();
        let message = format!("Provide an exception class and message as arguments to `{method}`.");
        cx.offense_with_fix(node, message, |fixer, cx| {
            let source = cx.source().text();
            self.fix(node, cx, || match text {
                Some(text)
                    if has_heredoc(text)
                        && (node.is_parenthesized() || !needs_parentheses(node)) =>
                {
                    explode_heredoc(fixer, exception, class, text, source);
                }
                Some(text) => {
                    let arguments = format!("{}, {}", class.source(), text.source());
                    fixer.replace(node, with_arguments(node, &arguments));
                }
                None => fixer.replace(node, with_arguments(node, class.source())),
            });
        });
    }

    /// `correct_raise`
    fn fix<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>, fix: impl FnOnce()) {
        self.is_compact.opposite_style_detected(cx);
        let mut around = node.ancestors().filter(|it| it.kind() == Kind::Send);
        if !around.any(|it| is_ignored_node(cx, it)) {
            fix();
            ignore_node(cx, node);
        }
    }
}

/// `use_new_method?`
fn is_new(node: Node<'_>) -> bool {
    node.kind() == Kind::Send && node.receiver().is_some() && node.is_method("new")
}

fn has_heredoc(node: Node<'_>) -> bool {
    node.each_node().any(Node::is_heredoc)
}

fn with_arguments(node: Node<'_>, arguments: &str) -> String {
    let method = node.method_name().unwrap_or_default();
    if needs_parentheses(node) {
        return format!("{method}({arguments})");
    }
    format!("{method} {arguments}")
}

/// `parenthesize?`
fn needs_parentheses(node: Node<'_>) -> bool {
    use Kind::{And, Array, Csend, Or, Pair, Send, Super, Yield};
    node.is_parenthesized()
        || node.parent().is_some_and(|parent| {
            parent.is_any(&[And, Or, Send, Csend, Super, Yield, Array, Pair])
                || parent.kind().is_any_def() && parent.is_endless()
                || parent.is_ternary()
        })
}

/// `raise a.new(<<~A)`, whose text stays where it is.
fn explode_heredoc(
    fixer: &mut Fixer,
    exception: Node<'_>,
    class: Node<'_>,
    text: Node<'_>,
    source: &str,
) {
    let (after, closing) = (text.span().end, exception.loc(Part::End));
    if closing.is_some() {
        let rest = &source[after as usize..];
        let next = rest.trim_start_matches([' ', '\t']);
        if next.starts_with(',') {
            let end = after + (rest.len() - next.len()) as u32 + 1;
            fixer.remove(Span::new(after, end));
        }
    }
    fixer.replace(Span::new(class.span().end, text.span().start), ", ");
    if let Some(closing) = closing {
        fixer.remove(closing);
    }
}
