use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::parentheses::has_parentheses;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

const OPTION: &str = "EnforcedStyle";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Parentheses,
    NoParentheses,
    NoParenthesesExceptMultiline,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MethodDefParentheses", |config| {
        let styles = [
            ("require_parentheses", Style::Parentheses),
            ("require_no_parentheses", Style::NoParentheses),
            (
                "require_no_parentheses_except_multiline",
                Style::NoParenthesesExceptMultiline,
            ),
        ];
        let style = EnforcedStyle::new(config, &styles)?;
        Ok(MethodDefParentheses { style })
    })
}

struct MethodDefParentheses {
    style: EnforcedStyle<Style>,
}

impl Cop for MethodDefParentheses {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(args) = node.args() else {
            return;
        };
        let requires_parentheses = match self.style.chosen() {
            Style::Parentheses => true,
            Style::NoParentheses => false,
            Style::NoParenthesesExceptMultiline => args.has_span() && args.is_multiline(),
        };
        if requires_parentheses {
            if node.has_arguments() && !has_parentheses(args) {
                report_missing(node, args, cx);
            } else {
                self.style.correct_style_detected(cx);
            }
        } else if needs_parentheses(node, args, cx) {
            self.style.correct_style_detected(cx);
        } else if has_parentheses(args) {
            report_unwanted(args, cx);
        }
    }
}

fn report_missing<'a>(node: Node<'a>, args: Node<'a>, cx: &mut Cx<'a>) {
    let message = "Use def with parentheses when there are parameters.";
    cx.offense_with_fix(args, message, |fixer, cx| {
        if let Some(name) = node.loc(Part::Name) {
            let space = cx.text(Span::new(name.end, args.span().start));
            let size = space.rfind('\n').unwrap_or(space.len());
            fixer.replace(Span::new(name.end, name.end + size as u32), "(");
        }
        fixer.insert_after(args, ")");
        cx.style_detected(OPTION, &[""]);
    });
}

fn report_unwanted<'a>(args: Node<'a>, cx: &mut Cx<'a>) {
    cx.offense_with_fix(args, "Use def without parentheses.", |fixer, cx| {
        let (Some(begin), Some(end)) = (args.loc(Part::Begin), args.loc(Part::End)) else {
            return;
        };
        fixer.replace(begin, " ");
        let line = cx.source().line_span(cx.line(end.start));
        let after = cx.text(Span::new(end.end, line.end));
        let after = after.trim_start_matches(is_space);
        if after.is_empty() || after.starts_with([';', '#']) {
            fixer.remove(end);
        } else {
            fixer.replace(end, ";");
        }
        cx.style_detected(OPTION, &[""]);
    });
}

/// `forced_parentheses?`
fn needs_parentheses(node: Node<'_>, args: Node<'_>, cx: &Cx<'_>) -> bool {
    node.is_endless()
        || has_anonymous_parameter(node)
        || node.first_argument().is_some_and(|first| {
            let begin = args.loc(Part::Begin);
            first.kind() == Kind::Mlhs
                || begin.is_some_and(|begin| cx.line(begin.start) != first.first_line())
        })
}

fn has_anonymous_parameter(node: Node<'_>) -> bool {
    let is_anonymous = |parameter: Node<'_>| parameter.name().is_none();
    node.arguments().any(|parameter| match parameter.kind() {
        Kind::ForwardArg => true,
        Kind::Restarg | Kind::Kwrestarg | Kind::Blockarg => is_anonymous(parameter),
        _ => false,
    })
}
