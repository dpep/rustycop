//! `a if b` for an `if` on lines of its own: RuboCop's `StatementModifier`.

use super::configurable_enforced_style::EnforcedStyle;
use super::line_length_help::LineLength;
use super::source_lines::lines_of;
use super::util::is_space;
use crate::plugin::{ConfigError, CopConfig, Cx, Kind, Node, Part, RubyRegex, Span};

pub struct StatementModifier {
    pub line_length: LineLength,
    spaces_inside_parens: bool,
    /// Finds a directive that turns this cop off.
    disables_cop: RubyRegex,
}

impl StatementModifier {
    /// # Errors
    /// On an invalid option of `Layout/LineLength`.
    pub fn new(cop: &str, config: &CopConfig) -> Result<Self, ConfigError> {
        let styles = [("space", true), ("compact", true), ("no_space", false)];
        let parens = config.for_cop("Layout/SpaceInsideParens");
        let spaces = EnforcedStyle::new(&parens, &styles).is_ok_and(|style| style.chosen());
        let directive = format!(r"#\s*rubocop\s*:\s*(disable|todo)\s*([^,],)*\s*(all|{cop})");
        Ok(Self {
            line_length: LineLength::new(config)?,
            spaces_inside_parens: config.is_enabled("Layout/SpaceInsideParens") && spaces,
            disables_cop: RubyRegex::new(&directive).map_err(ConfigError)?,
        })
    }

    /// `single_line_as_modifier?`, for cops with no rule of their own about the
    /// body. Otherwise combine the parts.
    pub fn fits_as_modifier(&self, cx: &Cx<'_>, node: Node<'_>) -> bool {
        self.is_eligible(cx, node)
            && node.body().is_some_and(|body| is_eligible_body(cx, body))
            && node.condition().is_some_and(is_eligible_condition)
            && self.fits_on_line(cx, node)
    }

    /// The opposite of `non_eligible_node?`.
    pub fn is_eligible(&self, cx: &Cx<'_>, node: Node<'_>) -> bool {
        let is_code = |line: &&str| !line.chars().all(is_space);
        !node.is_modifier_form()
            && lines_of(node.source()).filter(is_code).count() <= 3
            && cx.comment_on_line(node.last_line()).is_none()
            && !(self.comment(cx, node).is_some() && code_after(cx, node).is_some())
    }

    /// `modifier_fits_on_single_line?`. What `Layout/LineLength` excuses doesn't
    /// count: a fix should not write such a line.
    pub fn fits_on_line(&self, cx: &Cx<'_>, node: Node<'_>) -> bool {
        let (Some(max), Some(keyword)) = (self.line_length.max, node.loc(Part::Keyword)) else {
            return true;
        };
        let start = cx.source().line_span(cx.line(keyword.start)).start;
        let before = cx.text(Span::new(start, keyword.start));
        let after = code_after(cx, node).unwrap_or_default();
        let line = format!("{before}{}{after}", self.modifier_form(cx, node));
        let in_parens = self.spaces_inside_parens && needs_parentheses(node);
        self.line_length.of(&line) + if in_parens { 2 } else { 0 } <= max
    }

    /// `to_modifier_form`: the code to replace the node with.
    pub fn modifier_form(&self, cx: &Cx<'_>, node: Node<'_>) -> String {
        let body = node.body().map(|body| body_source(cx, body));
        let condition = node
            .condition()
            .map(|condition| condition.source().to_owned());
        let keyword = node.keyword().map(str::to_owned);
        let parts: Vec<String> = [body, keyword, condition].into_iter().flatten().collect();
        let mut code = parts.join(" ");
        if needs_parentheses(node) {
            code = format!("({code})");
        }
        if let Some(comment) = self.comment(cx, node) {
            code.push(' ');
            code.push_str(comment);
        }
        code
    }

    /// `first_line_comment`, unless it is a directive for this cop.
    pub fn comment<'a>(&self, cx: &Cx<'a>, node: Node<'_>) -> Option<&'a str> {
        let comment = cx.text(*cx.comment_on_line(node.first_line())?);
        (!self.disables_cop.is_match(comment)).then_some(comment)
    }
}

/// The opposite of `non_eligible_body?`.
pub fn is_eligible_body(cx: &Cx<'_>, body: Node<'_>) -> bool {
    let mut lines = body.first_line()..=body.last_line();
    !body.span().is_empty()
        && body.kind() != Kind::Begin
        && lines.all(|line| cx.comment_on_line(line).is_none())
}

/// The opposite of `non_eligible_condition?`: a variable set in the condition
/// would be unknown to a body that comes before it.
pub fn is_eligible_condition(condition: Node<'_>) -> bool {
    condition
        .each_node()
        .all(|node| node.kind() != Kind::Lvasgn)
}

/// The rest of the line after the `end`, spaces included.
pub fn code_after<'a>(cx: &Cx<'a>, node: Node<'_>) -> Option<&'a str> {
    let end = node.loc(Part::End)?;
    let line = cx.source().line_span(cx.line(end.end));
    Some(cx.text(Span::new(end.end, line.end))).filter(|code| !code.is_empty())
}

/// `parenthesize?`: whether the code around it would become part of the
/// condition, or the modifier apply to more than the body.
pub fn needs_parentheses(node: Node<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        And | Or | Array | Pair | Send | Csend | Yield | Super => true,
        If => parent.is_ternary(),
        Def | Defs => parent.is_endless(),
        _ => parent.is_assignment(),
    }
}

/// The body, with parentheses around arguments that end in `a:`, as the modifier
/// would be its value.
fn body_source(cx: &Cx<'_>, body: Node<'_>) -> String {
    if let Some(method) = method_before_omitted_value(cx, body) {
        let arguments: Vec<&str> = body.arguments().map(Node::source).collect();
        return format!("{method}({})", arguments.join(", "));
    }
    let Some(value) = wrapped_value(body) else {
        return body.source().to_owned();
    };
    let before = Span::new(body.span().start, value.span().start);
    let after = Span::new(value.span().end, body.span().end);
    format!(
        "{}{}{}",
        cx.text(before),
        body_source(cx, value),
        cx.text(after)
    )
}

/// `a.b` of `a.b c:`.
fn method_before_omitted_value<'a>(cx: &Cx<'a>, body: Node<'_>) -> Option<&'a str> {
    if !body.kind().is_call() || body.is_method("[]=") || body.is_parenthesized() {
        return None;
    }
    let hash = body
        .last_argument()
        .filter(|last| last.kind() == Kind::Hash)?;
    hash.pairs()
        .last()
        .filter(|pair| pair.is_value_omission())?;
    let name = body.loc(Part::Selector).or(body.loc(Part::Dot))?;
    Some(cx.text(Span::new(body.span().start, name.end)))
}

fn wrapped_value(body: Node<'_>) -> Option<Node<'_>> {
    use Kind::*;
    match body.kind() {
        Return | Next | Break => body
            .first_argument()
            .filter(|_| body.arguments().count() == 1),
        Lvasgn | Ivasgn | Cvasgn | Gvasgn | Casgn => body.rhs(),
        _ => None,
    }
}
