//! Empty lines at the start and the end of some code: RuboCop's `EmptyLinesAroundBody`.

use super::lines::{character_at, is_empty_line, line_start, next_line};
use super::util::is_space;
use crate::plugin::{Cx, Kind, Node, Part, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyStyle {
    NoEmptyLines,
    EmptyLines,
    EmptyLinesExceptNamespace,
    EmptyLinesSpecial,
    BeginningOnly,
    EndingOnly,
}

/// What a kind of body is called, and which style its cop wants.
#[derive(Clone, Copy, Debug)]
pub struct EmptyLinesAroundBody {
    pub kind: &'static str,
    pub style: BodyStyle,
}

#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Lines,
    NoLines,
}

/// The lines where a body can be too close to what is around it, as their starts.
#[derive(Clone, Copy)]
struct Edges {
    /// After the line that opens the body.
    second: u32,
    /// The one that closes it.
    last: u32,
}

impl EmptyLinesAroundBody {
    /// `opening` is an offset on the line before the body: the `class A` or `do |a|`.
    pub fn check<'a>(&self, node: Node<'a>, body: Option<Node<'a>>, opening: u32, cx: &mut Cx<'a>) {
        use Wanted::{Lines, NoLines};
        if body.is_none() && self.style != BodyStyle::NoEmptyLines {
            return;
        }
        let end = node.span().end;
        let Some(second) = next_line(cx, opening).filter(|&second| second <= end) else {
            return;
        };
        let edges = Edges {
            second,
            last: line_start(cx, end),
        };
        let (beginning, ending) = match self.style {
            BodyStyle::NoEmptyLines => (NoLines, NoLines),
            BodyStyle::EmptyLines => (Lines, Lines),
            BodyStyle::BeginningOnly => (Lines, NoLines),
            BodyStyle::EndingOnly => (NoLines, Lines),
            _ if body.is_some_and(is_constant_definition) => (NoLines, NoLines),
            BodyStyle::EmptyLinesExceptNamespace => (Lines, Lines),
            BodyStyle::EmptyLinesSpecial => {
                if let Some(body) = body {
                    self.check_special(body, edges, cx);
                }
                return;
            }
        };
        self.check_beginning(beginning, body, edges, cx);
        self.check_ending(ending, body, edges, cx);
    }

    fn check_beginning<'a>(
        &self,
        wanted: Wanted,
        body: Option<Node<'a>>,
        edges: Edges,
        cx: &mut Cx<'a>,
    ) {
        let is_beside = match wanted {
            Wanted::NoLines => body.is_some_and(|body| body.span().end < edges.second),
            Wanted::Lines => body.is_some_and(|body| body.span().start < edges.second),
        };
        if is_beside {
            return;
        }
        match wanted {
            Wanted::NoLines => self.check_extra(edges.second, "beginning", cx),
            Wanted::Lines if !is_empty_line(cx, edges.second) => {
                self.report_missing(edges.second, "beginning", cx);
            }
            Wanted::Lines => {}
        }
    }

    fn check_ending<'a>(
        &self,
        wanted: Wanted,
        body: Option<Node<'a>>,
        edges: Edges,
        cx: &mut Cx<'a>,
    ) {
        let text = cx.source().text().as_bytes();
        let newline = edges.last as usize - 1;
        let follows_empty_line = newline == 0 || text[newline - 1] == b'\n';
        match wanted {
            Wanted::NoLines if follows_empty_line => {
                report_extra(newline as u32, extra_message(self.kind, "end"), cx);
            }
            Wanted::NoLines => {}
            Wanted::Lines
                if !follows_empty_line && body.is_none_or(|body| body.span().end < edges.last) =>
            {
                self.report_missing(edges.last, "end", cx);
            }
            Wanted::Lines => {}
        }
    }

    fn check_extra(&self, line: u32, location: &str, cx: &mut Cx<'_>) {
        if is_empty_line(cx, line) {
            report_extra(line, extra_message(self.kind, location), cx);
        }
    }

    fn report_missing(&self, line: u32, location: &str, cx: &mut Cx<'_>) {
        // RuboCop asks for the type of the line's first token.
        let code = &cx.source().text()[line as usize..];
        let code = code.trim_start_matches(|c| c != '\n' && is_space(c));
        if code.starts_with("&.") || code.starts_with('.') && !code.starts_with("..") {
            return;
        }
        let kind = self.kind;
        report_missing(
            line,
            format!("Empty line missing at {kind} body {location}."),
            cx,
        );
    }

    fn check_special<'a>(&self, body: Node<'a>, edges: Edges, cx: &mut Cx<'a>) {
        let mut statements = Some(body);
        if body.kind() == Kind::Begin {
            statements = body.first_child();
        }
        if statements.is_some_and(requires_empty_line) {
            self.check_beginning(Wanted::Lines, Some(body), edges, cx);
        } else {
            let first = if body.kind() == Kind::Begin {
                body.children().find(|&child| requires_empty_line(child))
            } else {
                None
            };
            let is_deferred = first.is_some_and(|first| {
                // Nothing but comments before it: the line above the comments counts.
                first.span().start >= edges.second
                    && line_above_comments(first, cx) <= cx.line(edges.second)
            });
            if !is_deferred {
                self.check_beginning(Wanted::NoLines, Some(body), edges, cx);
            }
            if let Some(first) = first {
                check_deferred(first, cx);
            }
        }
        self.check_ending(Wanted::Lines, Some(body), edges, cx);
    }
}

/// Where the `do |a|` of a block ends, or its last line starts. The parameters of a
/// lambda come first.
pub fn end_of_block_opening(block: Node<'_>) -> Option<u32> {
    let begin = block.loc(Part::Begin)?;
    let parameters = block.args().filter(|args| args.first_child().is_some());
    let parameters = parameters.map_or(0, |args| args.span().end);
    Some(begin.start.max(parameters))
}

pub fn extra_message(kind: &str, location: &str) -> String {
    format!("Extra empty line detected at {kind} body {location}.")
}

/// `check_line` for `no_empty_lines`, for a line that is empty.
pub fn report_extra(line: u32, message: String, cx: &mut Cx<'_>) {
    let at = character_at(cx, line);
    cx.offense_with_fix(at, message, |fixer, _| fixer.remove(at));
}

fn report_missing(line: u32, message: String, cx: &mut Cx<'_>) {
    cx.offense_with_fix(character_at(cx, line), message, |fixer, _| {
        fixer.replace(Span::new(line - 1, line), "\n\n");
    });
}

fn check_deferred<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let previous = node.left_sibling();
    if previous.is_none_or(|previous| previous.last_line() == node.first_line()) {
        return;
    }
    let above = line_above_comments(node, cx);
    if cx.line_text(above).is_empty() {
        return;
    }
    let kind = node.kind().name();
    let line = cx.source().line_span(above + 1).start;
    report_missing(
        line,
        format!("Empty line missing before first {kind} definition"),
        cx,
    );
}

/// `previous_line_ignoring_comments`, counted from one.
fn line_above_comments(node: Node<'_>, cx: &Cx<'_>) -> u32 {
    let is_comment = |line: u32| {
        let code = cx.line_text(line).trim_start_matches(is_space);
        code.starts_with('#')
    };
    let above = (1..node.first_line()).rev().find(|&line| !is_comment(line));
    above.unwrap_or(1)
}

fn is_constant_definition(node: Node<'_>) -> bool {
    node.is_any(&[Kind::Class, Kind::Module])
}

fn requires_empty_line(node: Node<'_>) -> bool {
    let is_modifier = |node: Option<Node<'_>>| node.is_some_and(is_access_modifier);
    match node.kind() {
        Kind::Def | Kind::Defs | Kind::Class | Kind::Module => true,
        Kind::If if node.is_modifier_form() => {
            let (then, other) = (node.place(1), node.place(2));
            is_modifier(then) && other.is_none() || then.is_none() && is_modifier(other)
        }
        _ => is_access_modifier(node),
    }
}

/// `private`, `protected` or `public` alone, wherever it is.
fn is_access_modifier(node: Node<'_>) -> bool {
    node.kind() == Kind::Send
        && node.receiver().is_none()
        && !node.has_arguments()
        && matches!(node.method_name(), Some("private" | "protected" | "public"))
}
