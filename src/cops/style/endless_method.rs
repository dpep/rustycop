//! Adapted from RuboCop's `style/endless_method.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::endless_method_body_help::EndlessBody;
use crate::cops::support::endless_method_rewriter::{EndlessMethodRewriter, receiver};
use crate::cops::support::line_length_help::LineLength;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EndlessMethod", |config| {
        let styles = [
            ("allow_single_line", Style::AllowSingleLine),
            ("allow_always", Style::AllowAlways),
            ("disallow", Style::Disallow),
            ("require_single_line", Style::RequireSingleLine),
            ("require_always", Style::RequireAlways),
        ];
        let parens = "Layout/SpaceInsideParens";
        let parens_style = config.for_cop(parens);
        let parens_style = parens_style.get("EnforcedStyle").and_then(Value::as_str);
        Ok(EndlessMethod {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            line_length: LineLength::new(config)?,
            pads_parentheses: config.is_enabled(parens) && parens_style != Some("no_space"),
            allows_command_in_argument: config.target_ruby() >= (4, 0),
            rewriter: EndlessMethodRewriter::new(config),
        })
    })
    .min_ruby(3, 0)
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    AllowSingleLine,
    AllowAlways,
    Disallow,
    RequireSingleLine,
    RequireAlways,
}

struct EndlessMethod {
    style: Style,
    line_length: LineLength,
    pads_parentheses: bool,
    allows_command_in_argument: bool,
    rewriter: EndlessMethodRewriter,
}

impl Cop for EndlessMethod {
    fn interests(&self) -> Interests {
        match self.style {
            Style::AllowAlways => Interests::new(),
            Style::AllowSingleLine => Interests::new().kinds(Kind::ANY_DEF).multiline(),
            _ => Interests::new().kinds(Kind::ANY_DEF),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_endless = node.is_endless();
        let message = match self.style {
            _ if is_endless && !self.is_rewritten(node) => return,
            Style::Disallow if is_endless => "Avoid endless method definitions.",
            _ if is_endless => "Avoid endless method definitions with multiple lines.",
            Style::RequireSingleLine => "Use endless method definitions for single line methods.",
            Style::RequireAlways => "Use endless method definitions.",
            _ => return,
        };
        if node.is_assignment_method() || uses_heredoc(node) {
            return;
        }
        if is_endless {
            cx.offense_with_fix(node, message, |fixer, cx| {
                if !self.is_inside_rewritten(node) {
                    self.rewriter.correct_to_multiline(fixer, node, cx);
                }
            });
        } else if let Some(body) = node.body()
            && self.is_convertible(node, body, cx)
        {
            cx.offense_with_fix(node, message, |fixer, _| {
                if self.style == Style::RequireAlways || !self.is_inside_rewritten(node) {
                    correct_to_endless(fixer, node, body);
                }
            });
        }
    }
}

impl EndlessMethod {
    /// `corrected_to_multiline?`, of an endless method without heredocs
    fn is_rewritten(&self, node: Node<'_>) -> bool {
        match self.style {
            Style::Disallow => true,
            Style::AllowSingleLine | Style::RequireSingleLine => node.is_multiline(),
            _ => false,
        }
    }

    /// `nested_in_multiline_correction?`
    fn is_inside_rewritten(&self, node: Node<'_>) -> bool {
        let mut methods = node.ancestors().filter(|it| it.is_endless());
        methods.any(|it| self.is_rewritten(it) && !uses_heredoc(it))
    }

    fn is_convertible(&self, node: Node<'_>, body: Node<'_>, cx: &Cx<'_>) -> bool {
        let (Some(name), Some(end)) = (node.loc(Part::Name), node.loc(Part::End)) else {
            return false;
        };
        let has_comment = |at: Span| !cx.comments_in(at).is_empty();
        let endless = EndlessBody {
            allows_command_in_argument: self.allows_command_in_argument,
            adds_parentheses: false,
        };
        if has_comment(Span::new(signature_end(node, name), body.span().start))
            || has_comment(Span::new(body.span().end, end.end))
            || !endless.fits(body)
            || is_ambiguous(node)
        {
            return false;
        }
        let code = self.endless(node, body, cx);
        if self.style == Style::RequireSingleLine && code.contains('\n') {
            return false;
        }
        self.line_length.max.is_none_or(|max| {
            let keyword = node.loc(Part::Keyword).unwrap_or(node.span());
            let first = cx.source().line_span(cx.line(keyword.start));
            let last = cx.source().line_span(cx.line(end.start));
            let before = cx.text(Span::new(first.start, keyword.start));
            let after = cx.text(Span::new(end.end, last.end));
            self.line_length.of(&format!("{before}{code}{after}")) <= max
        })
    }

    /// `endless_replacement`
    fn endless(&self, node: Node<'_>, body: Node<'_>, cx: &Cx<'_>) -> String {
        let (name, body) = (node.method_name().unwrap_or_default(), body.source());
        let padding = if self.pads_parentheses { " " } else { "" };
        let args = match parameters(node) {
            Some(args) if args.loc(Part::Begin).is_none() => {
                format!("({padding}{}{padding})", args.source())
            }
            args => args.map_or("", Node::source).to_owned(),
        };
        format!("def {}{name}{args} = {body}", receiver(node, cx))
    }
}

fn correct_to_endless(fixer: &mut Fixer, node: Node<'_>, body: Node<'_>) {
    let (Some(name), Some(end)) = (node.loc(Part::Name), node.loc(Part::End)) else {
        return;
    };
    let to_body = Span::new(signature_end(node, name), body.span().start);
    if let Some(args) = parameters(node).filter(|args| args.loc(Part::Begin).is_none()) {
        fixer.replace(Span::new(name.end, args.span().start), "(");
        fixer.replace(to_body, ") = ");
    } else {
        fixer.replace(to_body, " = ");
    }
    fixer.remove(Span::new(body.span().end, end.end));
}

/// None for `()`.
fn parameters(node: Node<'_>) -> Option<Node<'_>> {
    node.args().filter(|args| args.first_child().is_some())
}

fn signature_end(node: Node<'_>, name: Span) -> u32 {
    parameters(node).map_or(name, Node::span).end
}

fn uses_heredoc(node: Node<'_>) -> bool {
    node.body()
        .is_some_and(|body| body.is_heredoc() || body.heredocs().next().is_some())
}

/// `ambiguous_when_made_endless?`: `def a = b if c` would be read another way.
fn is_ambiguous(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return false;
    };
    let is_def = |it: Option<Node<'_>>| it.is_some_and(|it| it.kind().is_any_def());
    match parent.kind() {
        And | Or => is_def(parent.lhs()),
        If => parent.is_modifier_form() && (is_def(parent.place(1)) || is_def(parent.place(2))),
        While | Until => parent.is_modifier_form() && is_def(parent.body()),
        _ => false,
    }
}
