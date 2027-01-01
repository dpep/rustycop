use crate::cops::support::check_assignment::{assignments, extract_rhs};
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::offset_by;
use crate::cops::support::reparsed_equivalence::correction_parses;
use crate::cops::support::source_lines::lines_of;
use crate::cops::support::util::same_line;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, RubyRegex, Slot};
use crate::plugin::{Span, Value};

const TO_CONDITION: &str =
    "Use the return of the conditional for variable assignment and comparison.";
const INSIDE_CONDITION: &str = "Assign variables inside of conditionals.";

/// Besides setters. Code such as `a == 1` counts as an assignment here.
const OPERATORS: [&str; 11] = [
    "<<", "=~", "!~", "<=>", "<", ">", "==", "===", "!=", "<=", ">=",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ConditionalAssignment", |config| {
        let styles = [
            ("assign_to_condition", false),
            ("assign_inside_condition", true),
        ];
        let lines = config.for_cop("Layout/LineLength");
        let max = lines.limit_or("Max", 120)?;
        let end = config.for_cop("Layout/EndAlignment");
        let end_style = end.get("EnforcedStyleAlignWith").and_then(Value::as_str);
        Ok(ConditionalAssignment {
            assigns_inside: EnforcedStyle::new(config, &styles)?.chosen(),
            single_line_only: config.is_on("SingleLineConditionsOnly"),
            checks_ternaries: config.is_on("IncludeTernaryExpressions"),
            max_length: config.is_enabled("Layout/LineLength").then_some(max),
            old_parser: config.target_ruby() < (3, 3),
            end_is_below_keyword: end_style == Some("keyword"),
        })
    })
}

struct ConditionalAssignment {
    assigns_inside: bool,
    /// A branch has a single statement.
    single_line_only: bool,
    checks_ternaries: bool,
    /// Of a line. `None` if no cop checks it.
    max_length: Option<i64>,
    /// This one allows `a = return`.
    old_parser: bool,
    end_is_below_keyword: bool,
}

impl Cop for ConditionalAssignment {
    fn interests(&self) -> Interests {
        if self.assigns_inside {
            assignments().sends(&OPERATORS)
        } else {
            Interests::new().kinds(&[Kind::If, Kind::Case, Kind::CaseMatch])
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if self.assigns_inside {
            self.check_assignment(node, cx);
        } else if !node.is_elsif() {
            self.check_condition(node, cx);
        }
    }
}

/// The checks.
impl ConditionalAssignment {
    fn check_condition<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.is_ternary() && !self.checks_ternaries {
            return;
        }
        let Some(branches) = branches_to_assign(node) else {
            return;
        };
        let statements: Vec<Node<'a>> = branches.iter().filter_map(|&b| tail(b)).collect();
        let Some((&first, others)) = statements.split_first() else {
            return;
        };
        let is_same_kind = |other: &Node<'_>| other.kind() == first.kind();
        if !is_assignment_type(first)
            || first.kind() == Kind::Masgn
            || !others.iter().all(is_same_kind)
            || self.has_long_branch(branches.iter().copied())
        {
            return;
        }
        let target = target(first);
        if others.iter().any(|&other| self::target(other) != target)
            || tail(branches[0]).is_some_and(|first| self.is_too_long(node, first, cx))
            || !self.is_safe(node, cx)
        {
            return;
        }
        self.report(node, TO_CONDITION, cx);
    }

    fn check_assignment<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_shorthand = |parent: Node<'_>| Kind::SHORTHAND_ASGN.contains(&parent.kind());
        let parent = node.parent();
        if node.kind() != Kind::Send
            && (parent.is_some_and(is_shorthand) || is_part_of_ignored_node(cx, node))
            || parent.is_some_and(|parent| parent.is_any(&[Kind::Mlhs, Kind::Resbody]))
        {
            return;
        }
        ignore_node(cx, node);
        // The variable of a `for` has no value.
        let value = extract_rhs(node).filter(|_| parent.is_none_or(|p| p.kind() != Kind::For));
        let Some(condition) = value.map(|value| only_child(value).unwrap_or(value)) else {
            return;
        };
        let is_condition = condition.is_any(&[Kind::If, Kind::Case, Kind::CaseMatch]);
        if !is_condition
            || condition.is_ternary() && !self.checks_ternaries
            || condition.else_branch().is_none()
            || self.has_long_branch(condition.children().skip(1))
        {
            return;
        }
        if !self.is_safe(node, cx) {
            if self.old_parser && has_jump(condition) {
                cx.hand_over("the value of a `return` or the like");
            }
            return;
        }
        self.report(node, INSIDE_CONDITION, cx);
    }

    fn has_long_branch<'a>(&self, mut branches: impl Iterator<Item = Node<'a>>) -> bool {
        self.single_line_only && branches.any(|branch| branch.kind() == Kind::Begin)
    }

    /// `correction_exceeds_line_limit?`
    fn is_too_long(&self, node: Node<'_>, first: Node<'_>, cx: &Cx<'_>) -> bool {
        let Some(max) = self.max_length else {
            return false;
        };
        let target = target(first);
        let Ok(pattern) = RubyRegex::new(&pattern(&target)) else {
            return false;
        };
        let length = |line: &str| match pattern.find_from(line, 0) {
            Some((start, end)) => line[..start].chars().count() + line[end..].chars().count(),
            None => line.chars().count(),
        };
        let longest = lines_of(cx.text(node)).map(length).max().unwrap_or(0);
        (target.chars().count() + longest) as i64 > max
    }

    fn is_safe<'a>(&self, node: Node<'a>, cx: &Cx<'a>) -> bool {
        let mut is_done = false;
        let parses = correction_parses(cx, node, |fixer| {
            is_done = self.correct(fixer, node, cx).is_some();
        });
        is_done && parses
    }

    fn report<'a>(&self, node: Node<'a>, message: &'static str, cx: &mut Cx<'a>) {
        cx.offense_with_fix(node, message, |fixer, cx| {
            // `is_safe` has shown that it can be done.
            self.correct(fixer, node, cx);
        });
    }
}

fn has_jump(condition: Node<'_>) -> bool {
    const JUMPS: [Kind; 5] = [
        Kind::Return,
        Kind::Break,
        Kind::Next,
        Kind::Redo,
        Kind::Retry,
    ];
    let branches = condition.branches().into_iter().flatten();
    branches
        .filter_map(tail)
        .any(|statement| statement.is_any(&JUMPS))
}

/// The fixes. `None` stands for an error in the Ruby, which the cop takes as a sign to
/// leave the code alone.
impl ConditionalAssignment {
    fn correct<'a>(&self, fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) -> Option<()> {
        if is_assignment_type(node) {
            return assign_inside(fixer, node, cx);
        }
        if node.is_ternary() {
            return assign_to_ternary(fixer, node);
        }
        let branches = node.branches().into_iter().map(|branch| tail(branch?));
        let branches: Vec<Node<'a>> = branches.collect::<Option<_>>()?;
        let (&first, &last) = (branches.first()?, branches.last()?);
        // They read the same, or there is no offense.
        let target = target(if node.kind() == Kind::If { first } else { last });
        fixer.insert_before(node, target.clone());
        let end = branches.len() - 1;
        for (index, branch) in branches.into_iter().enumerate() {
            let value = assigned_value(branch)?;
            let is_list = value.kind() == Kind::Array && !value.is_bracketed();
            let may_be_list = index == end || index == 0 && node.kind() == Kind::If;
            let source = match is_list && may_be_list {
                true => format!("[{}]", value.source()),
                false => value.source().to_owned(),
            };
            fixer.replace(branch, source);
        }
        let width = match self.end_is_below_keyword {
            true => target.chars().count(),
            false => 0,
        };
        fixer.insert_before(node.loc(Part::End)?, " ".repeat(width));
        Some(())
    }
}

fn assign_to_ternary(fixer: &mut Fixer, node: Node<'_>) -> Option<()> {
    let (first, second) = (node.if_branch()?, node.else_branch()?);
    let condition = node.condition()?.source();
    let (a, b) = (assigned_value(first)?, assigned_value(second)?);
    let ternary = format!("{condition} ? {} : {}", a.source(), b.source());
    let target = target(first);
    let is_operation = first.kind() == Kind::Send && !first.is_method("[]=");
    let code = match is_operation {
        true => format!("{target}({ternary})"),
        false => format!("{target}{ternary}"),
    };
    fixer.replace(node, code);
    Some(())
}

fn assign_inside<'a>(fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) -> Option<()> {
    let condition = extract_rhs(node)?;
    let assignment = Span::new(node.span().start, condition.span().start);
    let text = cx.text(assignment);
    let first = match condition.slots().next() {
        Some(Slot::Node(first)) => Some(first),
        _ => None,
    };
    // The first child of an `if` is its own condition, which RuboCop overlooks.
    if condition.is_ternary() || first.is_some_and(Node::is_ternary) {
        let mut parts = only_child(condition).unwrap_or(condition).slots().skip(1);
        let (Some(Slot::Node(a)), Some(Slot::Node(b))) = (parts.next(), parts.next()) else {
            return None;
        };
        if condition.loc_is(Part::End, ")") {
            fixer.remove(condition.loc(Part::Begin)?);
            fixer.remove(condition.loc(Part::End)?);
        }
        fixer.remove(assignment);
        fixer.insert_before(a, text);
        fixer.insert_before(b, text);
        return Some(());
    }
    let is_if = condition.kind() == Kind::If;
    if !is_if && !condition.is_any(&[Kind::Case, Kind::CaseMatch]) {
        return Some(());
    }
    fixer.remove(assignment);
    let column = cx.column(node.span().start);
    let mut branches = condition.branches();
    if !is_if && !condition.has_else() {
        branches.push(condition.else_branch());
    }
    let last = *branches.last()?;
    for branch in branches {
        let branch = branch?;
        fixer.insert_before(tail(branch)?, text);
        move_branch(fixer, branch, column, cx)?;
        outdent_keywords(fixer, condition, last?, column, cx)?;
        let part = if is_if { Part::Else } else { Part::Keyword };
        match branch.parent()?.loc(part) {
            Some(keyword) if !same_line(cx, keyword, condition) => {
                outdent(fixer, keyword, column, cx)?;
            }
            _ => {}
        }
    }
    Some(())
}

/// `remove_whitespace_in_branches`, as far as it is about the branch.
fn move_branch<'a>(fixer: &mut Fixer, branch: Node<'a>, column: u32, cx: &Cx<'a>) -> Option<()> {
    for node in branch.each_node().filter(|node| node.has_span()) {
        if node.parent()?.kind() == Kind::Dstr {
            continue;
        }
        let start = node.span().start;
        let size = i64::from(cx.column(start)) - i64::from(column) - 2;
        if size > 0 {
            let space = Span::new(offset_by(cx, start, -size), start);
            if cx.text(space).trim().is_empty() {
                fixer.remove(space);
            }
        }
    }
    Some(())
}

/// The `else` and the `end`.
fn outdent_keywords<'a>(
    fixer: &mut Fixer,
    condition: Node<'a>,
    last: Node<'a>,
    column: u32,
    cx: &Cx<'a>,
) -> Option<()> {
    let is_on_line =
        |branch: Option<Node<'a>>, at: Span| branch.is_some_and(|branch| same_line(cx, at, branch));
    if let Some(otherwise) = condition.loc(Part::Else)
        && !is_on_line(condition.else_branch(), condition.span())
    {
        outdent(fixer, otherwise, column, cx)?;
    }
    if let Some(end) = condition.loc(Part::End)
        && !is_on_line(last.parent()?.else_branch(), end)
    {
        outdent(fixer, end, column, cx)?;
    }
    Some(())
}

/// Takes away what is between the column and the keyword, which has to be to the right.
fn outdent(fixer: &mut Fixer, keyword: Span, column: u32, cx: &Cx<'_>) -> Option<()> {
    let size = cx.column(keyword.start).checked_sub(column)?;
    let start = offset_by(cx, keyword.start, -i64::from(size));
    fixer.remove(Span::new(start, keyword.start));
    Some(())
}

/// All branches, if each has code and there is an `else`.
fn branches_to_assign(node: Node<'_>) -> Option<Vec<Node<'_>>> {
    let mut branches: Vec<Option<Node<'_>>> = match node.kind() {
        Kind::If => {
            let mut branches = vec![node.if_branch()];
            let mut otherwise = node.else_branch();
            while let Some(elsif) = otherwise.filter(|branch| branch.is_elsif()) {
                branches.push(elsif.if_branch());
                otherwise = elsif.else_branch();
            }
            branches.push(otherwise);
            return branches.into_iter().collect();
        }
        Kind::Case => node.when_branches().map(Node::body).collect(),
        _ => node.in_pattern_branches().map(Node::body).collect(),
    };
    branches.push(node.else_branch());
    branches.into_iter().collect()
}

/// The last statement of a branch.
fn tail(branch: Node<'_>) -> Option<Node<'_>> {
    match branch.kind() {
        Kind::Begin => branch.children().last(),
        _ => Some(branch),
    }
}

/// What is in parentheses, if it is one thing.
fn only_child(node: Node<'_>) -> Option<Node<'_>> {
    let mut children = node.children();
    let first = children.next().filter(|_| node.kind() == Kind::Begin);
    first.filter(|_| children.is_empty())
}

/// The last child, unless it is a name or the only one.
fn assigned_value(node: Node<'_>) -> Option<Node<'_>> {
    match node.slots().skip(1).last() {
        Some(Slot::Node(value)) => Some(value),
        _ => None,
    }
}

/// `assignment_type?`
fn is_assignment_type(node: Node<'_>) -> bool {
    let is_operator = |name: &str| name.ends_with('=') || OPERATORS.contains(&name);
    node.is_any(Kind::ASSIGNMENTS)
        || node.kind() == Kind::Send && node.method_name().is_some_and(is_operator)
}

/// What an assignment or operation starts with, up to its value: `lhs`.
fn target(node: Node<'_>) -> String {
    let name = node.name().unwrap_or_default();
    match node.kind() {
        Kind::Send => {
            let receiver = node.receiver().map_or("", Node::source);
            if node.is_method("[]=") {
                let mut indices: Vec<&str> = node.arguments().map(Node::source).collect();
                indices.pop();
                format!("{receiver}[{}] = ", indices.join(", "))
            } else if node.is_setter_method() {
                format!("{receiver}.{} = ", name.trim_end_matches('='))
            } else {
                format!("{receiver} {name} ")
            }
        }
        Kind::OpAsgn | Kind::AndAsgn | Kind::OrAsgn => {
            let variable = node.lhs().map_or("", Node::source);
            format!("{variable} {}= ", node.operator().unwrap_or_default())
        }
        Kind::Casgn => match node.namespace() {
            None => format!("{name} = "),
            // `::A` has no name before the colons.
            Some(scope) => format!("{}::{name} = ", scope.const_name().unwrap_or_default()),
        },
        Kind::Lvasgn | Kind::Ivasgn | Kind::Gvasgn | Kind::Cvasgn => format!("{name} = "),
        _ => node.source().to_owned(),
    }
}

/// Finds a target in a line, however it is spaced.
fn pattern(target: &str) -> String {
    let mut pattern = r"\s*".to_owned();
    for c in target.chars() {
        match c {
            ' ' => pattern.push_str(r"\s*"),
            c if c.is_ascii_punctuation() => pattern.extend(['\\', c]),
            c => pattern.push(c),
        }
    }
    pattern
}
