use crate::cops::support::line_length_help::LineLength;
use crate::cops::support::min_body_length::MinBodyLength;
use crate::cops::support::range_help::{by_whole_lines, by_whole_lines_with_newline};
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/GuardClause", |config| {
        let consecutive = config.get("AllowConsecutiveConditionals");
        Ok(GuardClause {
            line_length: LineLength::new(config)?,
            min_body_length: MinBodyLength::new(config)?,
            allows_consecutive: consecutive.is_some_and(Value::is_truthy),
        })
    })
}

struct GuardClause {
    line_length: LineLength,
    min_body_length: MinBodyLength,
    allows_consecutive: bool,
}

/// The branch that leaves the method.
#[derive(Clone, Copy, PartialEq)]
enum Guard {
    If,
    Else,
}

impl Cop for GuardClause {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Def, Kind::Defs, Kind::If])
            .blocks_of(&["define_method", "define_singleton_method"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::If {
            self.check_if(node, cx);
        } else if let Some(body) = node.body() {
            self.check_end_of(body, cx);
        }
    }
}

impl GuardClause {
    /// An `if` with an `else`, one of which does nothing but leave.
    fn check_if<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.has_else() || node.is_elsif() || is_accepted(node, cx) {
            return;
        }
        let (guard, clause, keyword) = if let Some(clause) = node.if_branch().and_then(guard_clause)
        {
            (Guard::If, clause, node.keyword().unwrap_or_default())
        } else if let Some(clause) = node.else_branch().and_then(guard_clause) {
            (Guard::Else, clause, inverse_keyword(node))
        } else {
            return;
        };
        let operation = clause.parent().filter(|parent| is_operation(*parent));
        let leave = operation.unwrap_or(clause).source();
        let guard = operation.is_none().then_some(guard);
        self.report(node, leave, keyword, guard, cx);
    }

    /// An `if` at the end of a method, and those at the end of its body.
    fn check_end_of<'a>(&self, body: Node<'a>, cx: &mut Cx<'a>) {
        let last = match body.kind() {
            Kind::Begin => body.children().last(),
            _ => Some(body),
        };
        let Some(node) = last.filter(|last| last.kind() == Kind::If) else {
            return;
        };
        if node.has_else()
            || is_accepted(node, cx)
            || !self.min_body_length.is_met(cx, node)
            || self.allows_consecutive && follows_conditional(node)
        {
            return;
        }
        self.report(node, "return", inverse_keyword(node), None, cx);
        if let Some(branch) = node.if_branch() {
            self.check_end_of(branch, cx);
        }
    }

    fn report<'a>(
        &self,
        node: Node<'a>,
        leave: &str,
        keyword: &str,
        guard: Option<Guard>,
        cx: &mut Cx<'a>,
    ) {
        let (Some(at), Some(condition)) = (node.loc(Part::Keyword), node.condition()) else {
            return;
        };
        let condition = condition.source();
        let mut example = format!("{leave} {keyword} {condition}");
        let mut block = None;
        let end = i64::from(cx.column(node.span().start)) + example.chars().count() as i64;
        if self.line_length.max.is_some_and(|max| end > max) {
            if is_trivial(node) {
                return;
            }
            example = format!("{keyword} {condition}; {leave}; end");
            block = Some(format!("{keyword} {condition}\n  {leave}"));
        }
        let message = format!(
            "Use a guard clause (`{example}`) instead of wrapping the code inside a conditional \
             expression."
        );
        cx.offense_with_fix(at, message, |fixer, cx| {
            if node.has_else() && guard.is_none() || needs_its_end(node, guard, cx) {
                return;
            }
            correct(fixer, node, guard, example, block, cx);
        });
    }
}

// --- what is accepted ---

fn is_accepted(node: Node<'_>, cx: &Cx<'_>) -> bool {
    node.is_modifier_form()
        || node.is_ternary()
        || node.is_elsif_conditional()
        || uses_variable_of_condition(node)
        || node.condition().is_some_and(Node::is_multiline)
        || !is_statement(node, cx)
}

/// `if a = b` and then `a` inside.
fn uses_variable_of_condition(node: Node<'_>) -> bool {
    let (Some(condition), Some(branch)) = (node.condition(), node.if_branch()) else {
        return false;
    };
    let mut assigned = condition.descendants().filter(|n| n.kind() == Kind::Lvasgn);
    assigned.any(|assigned| {
        let mut used = branch.descendants().filter(|n| n.kind() == Kind::Lvar);
        used.any(|used| used.name() == assigned.name())
    })
}

/// A guard clause leaves the rest of the code after it, so there has to be room for
/// several statements.
fn is_statement(node: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return true;
    };
    let is_node = |part: Option<Node<'_>>| part.is_some_and(|part| part.is(node));
    match parent.kind() {
        Begin | Kwbegin | Block | Numblock | Itblock | Class | Module | Sclass | Ensure => true,
        Def | Defs => !parent.is_endless(),
        Resbody => !is_rescue_modifier(cx, parent),
        Rescue => {
            let first = parent.resbody_branches().next();
            first.is_none_or(|first| !is_rescue_modifier(cx, first))
        }
        If => !parent.is_ternary() && !is_node(parent.condition()),
        When | InPattern | While | Until | For => is_node(parent.body()),
        Case | CaseMatch => is_node(parent.else_branch()),
        _ => false,
    }
}

/// RuboCop looks for the first statement with the same code.
fn follows_conditional(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let same = parent.children().find(|child| child.same_code(node));
    let before = same.and_then(Node::left_sibling);
    before.is_some_and(|before| before.kind() == Kind::If)
}

fn is_trivial(node: Node<'_>) -> bool {
    let branch = node.if_branch();
    branch.is_some_and(|branch| !branch.is_any(&[Kind::If, Kind::Begin])) && !node.has_else()
}

// --- parts ---

fn is_operation(node: Node<'_>) -> bool {
    node.is_any(&[Kind::And, Kind::Or])
}

/// The `return` or similar that a branch consists of or ends with.
fn guard_clause(branch: Node<'_>) -> Option<Node<'_>> {
    if !branch.is_guard_clause() {
        return None;
    }
    if is_operation(branch) {
        branch.rhs()
    } else {
        Some(branch)
    }
}

fn inverse_keyword(node: Node<'_>) -> &'static str {
    match node.keyword() {
        Some("if") => "unless",
        Some("unless") => "if",
        _ => "",
    }
}

fn guard_branch(node: Node<'_>, guard: Option<Guard>) -> Option<Node<'_>> {
    match guard {
        Some(Guard::Else) => node.else_branch(),
        _ => node.if_branch(),
    }
}

fn heredoc_argument(mut node: Node<'_>) -> Option<Node<'_>> {
    while node.kind() == Kind::Begin {
        node = node.first_child()?;
    }
    if node.is_heredoc() {
        return Some(node);
    }
    if !node.kind().is_call() {
        return None;
    }
    let arguments: Vec<Node<'_>> = node.arguments().collect();
    let in_arguments = arguments.into_iter().rev().find_map(heredoc_argument);
    in_arguments.or_else(|| heredoc_argument(node.receiver()?))
}

// --- the fix ---

/// Other code follows the `end`, and the body of a heredoc would come between.
fn needs_its_end(node: Node<'_>, guard: Option<Guard>, cx: &Cx<'_>) -> bool {
    let (Some(end), Some(_)) = (
        node.loc(Part::End),
        guard_branch(node, guard).and_then(heredoc_argument),
    ) else {
        return false;
    };
    let line = cx.source().line_span(cx.line(end.end));
    let rest = cx
        .text(Span::new(end.end, line.end))
        .trim_start_matches(is_space);
    !(rest.is_empty() || rest.starts_with(['#', ';', ')', ']', '}']))
}

fn correct<'a>(
    fixer: &mut Fixer,
    node: Node<'a>,
    guard: Option<Guard>,
    example: String,
    block: Option<String>,
    cx: &Cx<'a>,
) {
    let (Some(keyword), Some(condition), Some(end)) = (
        node.loc(Part::Keyword),
        node.condition(),
        node.loc(Part::End),
    ) else {
        return;
    };
    let head = keyword.join(condition.span());
    let needs_end = block.is_some();
    fixer.replace(head, block.unwrap_or(example));
    if node.has_then()
        && let Some(then) = node.loc(Part::Begin)
    {
        fixer.replace(then, "\n");
    }
    let leaving = guard_branch(node, guard);
    let heredoc = leaving.and_then(heredoc_argument);
    let heredoc_end = heredoc.and_then(|heredoc| heredoc.loc(Part::HeredocEnd));
    if needs_end {
        fixer.insert_after(
            heredoc_end.filter(|_| guard.is_some()).unwrap_or(head),
            "\nend",
        );
    }
    let Some(heredoc_end) = heredoc_end else {
        fixer.remove(end);
        if let (Some(otherwise), Some(leaving)) = (node.loc(Part::Else), leaving) {
            fixer.remove(otherwise);
            fixer.remove(leaving);
        }
        return;
    };

    if cx.text(by_whole_lines(cx, end)).trim() == cx.text(end) {
        fixer.remove(by_whole_lines_with_newline(cx, end));
    } else {
        fixer.remove(end);
    }
    let (Some(otherwise), Some(leaving)) = (node.loc(Part::Else), leaving) else {
        return;
    };
    let staying = match guard {
        Some(Guard::Else) => node.if_branch(),
        _ => node.else_branch(),
    };
    if let Some(staying) = staying {
        fixer.remove(by_whole_lines_with_newline(cx, staying));
        fixer.insert_after(heredoc_end, format!("\n{}", staying.source()));
    }
    fixer.remove(by_whole_lines_with_newline(cx, otherwise));
    fixer.remove(by_whole_lines_with_newline(cx, leaving));
}
