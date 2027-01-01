//! For `Style/TrailingCommaInArguments` and the two for literals.

use super::configurable_enforced_style::EnforcedStyle;
use super::util::{begins_its_line, is_space};
use crate::plugin::{Children, ConfigError, CopConfig, Cx, Kind, Node, Part, Span};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Comma,
    ConsistentComma,
    DiffComma,
    NoComma,
}

/// A cop's style, and its words for what it checks.
#[derive(Debug)]
pub struct TrailingComma {
    style: Style,
    /// Such as `item of` in "the last item of an array".
    item: &'static str,
    /// Such as `array`.
    of: &'static str,
}

impl TrailingComma {
    /// # Errors
    /// Without a valid `EnforcedStyleForMultiline`.
    pub fn new(
        config: &CopConfig,
        item: &'static str,
        of: &'static str,
    ) -> Result<Self, ConfigError> {
        let styles = [
            ("comma", Style::Comma),
            ("consistent_comma", Style::ConsistentComma),
            ("diff_comma", Style::DiffComma),
            ("no_comma", Style::NoComma),
        ];
        let style = EnforcedStyle::of(config, "EnforcedStyleForMultiline", &styles)?.chosen();
        Ok(Self { style, item, of })
    }

    /// An array or hash. A hash without braces is the last argument of a call,
    /// and is checked there.
    pub fn check_literal<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(last), Some(end)) = (node.children().last(), node.loc(Part::End)) else {
            return;
        };
        let after = Span::new(last.span().end, end.start);
        self.check(node, node.children(), last, after, cx);
    }

    /// `after` runs from the end of the last item to where a comma can't be any more.
    pub fn check<'a>(
        &self,
        node: Node<'a>,
        items: Children<'a>,
        last: Node<'a>,
        after: Span,
        cx: &mut Cx<'a>,
    ) {
        if let Some(comma) = comma_after(items, after, cx)
            && !is_inside_comment(after, comma, cx)
        {
            if !self.wants_comma(node, cx) {
                self.avoid_comma(comma, cx);
            }
        } else if self.wants_comma(node, cx) {
            self.put_comma(last, cx);
        }
    }

    fn wants_comma<'a>(&self, node: Node<'a>, cx: &Cx<'a>) -> bool {
        self.style != Style::NoComma
            && is_multiline(node, cx)
            && match self.style {
                Style::Comma => no_elements_on_same_line(node, cx),
                Style::ConsistentComma => !starts_on_last_line(node, cx),
                Style::DiffComma => last_item_precedes_newline(node, cx),
                Style::NoComma => false,
            }
    }

    fn avoid_comma(&self, comma: u32, cx: &mut Cx<'_>) {
        let why = match self.style {
            Style::Comma => ", unless each item is on its own line",
            Style::ConsistentComma => ", unless items are split onto multiple lines",
            Style::DiffComma => ", unless that item immediately precedes a newline",
            Style::NoComma => "",
        };
        let (item, of) = (self.item, self.of);
        let article = if of == "array" { "an" } else { "a" };
        let message = format!("Avoid comma after the last {item} {article} {of}{why}.");
        let comma = Span::new(comma, comma + 1);
        cx.offense_with_fix(comma, message, |fixer, _| fixer.remove(comma));
    }

    fn put_comma<'a>(&self, last: Node<'a>, cx: &mut Cx<'a>) {
        if matches!(last.kind(), Kind::BlockPass | Kind::ForwardedArgs) {
            return;
        }
        let (item, of) = (self.item, self.of);
        let message = format!("Put a comma after the last {item} a multiline {of}.");
        // Anchored to the whole item, so that parentheses another cop wraps
        // around a part of it go before the comma.
        cx.offense_with_fix(last_line(last), message, |fixer, _| {
            fixer.insert_after(last, ",");
        });
    }
}

/// Where the comma is that follows the last item.
fn comma_after(mut items: Children<'_>, after: Span, cx: &Cx<'_>) -> Option<u32> {
    let text = cx.text(after);
    let space = text.bytes().position(|byte| !is_space(byte.into()))?;
    if text.as_bytes()[space] != b',' {
        return None;
    }
    // With a heredoc among the items, its body is what follows the newline.
    if text[..space].contains('\n') && items.any(|item| is_heredoc(Some(item))) {
        return None;
    }
    Some(after.start + space as u32)
}

fn is_inside_comment(after: Span, comma: u32, cx: &Cx<'_>) -> bool {
    let comment = cx.comment_on_line(cx.line(after.start));
    comment.is_some_and(|comment| comment.span.start < comma)
}

/// The brackets are on different lines. A single argument that the closing
/// bracket follows doesn't count, even if it spans lines itself.
fn is_multiline<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    node.is_multiline() && (elements(node).len() != 1 || begins_its_line(cx, closing(node)))
}

fn closing(node: Node<'_>) -> Span {
    let end = node.span().end;
    node.loc(Part::End).unwrap_or(Span::new(end - 1, end))
}

/// The items, where a multiline hash without braces counts as its pairs.
fn elements(node: Node<'_>) -> Vec<Node<'_>> {
    if !node.kind().is_call() {
        return node.children().collect();
    }
    let mut elements = Vec::new();
    for argument in node.arguments() {
        if argument.kind() == Kind::Hash && argument.is_multiline() && !argument.has_braces() {
            elements.extend(argument.children());
        } else {
            elements.push(argument);
        }
    }
    elements
}

fn no_elements_on_same_line<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    let mut spans: Vec<Span> = elements(node).into_iter().map(Node::span).collect();
    spans.push(closing(node));
    let apart = |pair: &[Span]| cx.line(pair[0].end) != cx.line(pair[1].start);
    spans.windows(2).all(apart)
}

/// The method's name is on the line of the last argument and the closing bracket.
fn starts_on_last_line<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    let Some(last) = node.last_argument().filter(|_| node.kind().is_call()) else {
        return false;
    };
    let line = last.last_line();
    if node.last_line() != line {
        return false;
    }
    let name = node.selector().unwrap_or(node.span());
    last.kind() == Kind::Hash && last.has_braces() || cx.line(name.start) == line
}

fn last_item_precedes_newline<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    let Some(last) = node.children().last() else {
        return false;
    };
    let after = cx.text(Span::new(last.span().end, node.span().end));
    let after = after.strip_prefix(',').unwrap_or(after);
    let rest = after.trim_start_matches(is_space);
    after[..after.len() - rest.len()].contains('\n') || rest.starts_with('#') && rest.contains('\n')
}

/// From the first code on the last line of the item to its end.
fn last_line(item: Node<'_>) -> Span {
    let source = item.source();
    let line = source.rfind('\n').unwrap_or(0);
    let code = source[line..].find(|c| !is_space(c)).unwrap_or(0);
    let span = item.span();
    Span::new(span.start + (line + code) as u32, span.end)
}

/// Also one that a method is called on, or that is a hash's last value.
fn is_heredoc(node: Option<Node<'_>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    match node.kind() {
        _ if node.is_heredoc() => true,
        Kind::Send => is_heredoc(node.last_argument().or(node.receiver())),
        Kind::Pair | Kind::Hash => is_heredoc(node.children().last()),
        _ => false,
    }
}
