use crate::cops::support::nil_methods::NilMethods;
use crate::cops::support::rescue_node::is_rescue_modifier;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

const MESSAGE: &str = "Do not chain ordinary method call after safe navigation operator.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/SafeNavigationChain", |config| {
        let nil_methods = NilMethods::new(config);
        Ok(SafeNavigationChain { nil_methods })
    })
    .min_ruby(2, 3)
}

struct SafeNavigationChain {
    nil_methods: NilMethods,
}

impl Cop for SafeNavigationChain {
    /// The Ruby starts from the call after it, and nearly all calls have no `&.`.
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Csend])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some((call, safe)) = chained(node) else {
            return;
        };
        let name = call.method_name().unwrap_or("");
        if self.nil_methods.has(name)
            || matches!(name, "+@" | "-@")
            || !needs_safe_navigation(call)
            || is_branch_on(safe, call, call.parent().and_then(Node::if_branch))
        {
            return;
        }
        let from = call.loc(Part::Dot).unwrap_or(safe.span().at_end());
        let at = from.join(call.span().at_end());
        cx.offense_with_fix(at, MESSAGE, |fixer, cx| {
            if is_branch_on(safe, call, call.parent().and_then(Node::else_branch)) {
                return;
            }
            fixer.replace(at, with_safe_navigation(call, at, cx));
            if call.loc(Part::Dot).is_none() && !is_index(call) && !may_be_command(call, cx) {
                fixer.wrap(call, "(", ")");
            }
        });
    }
}

/// The call made on the result of `a&.b`, of `a&.b { }` or of `(a&.b)`, and that.
fn chained(node: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    let on = |receiver: Node<'_>| {
        let call = receiver.parent().filter(|call| call.kind() == Kind::Send);
        call.is_some_and(|call| call.receiver().is_some_and(|r| r.is(receiver)))
    };
    let mut safe = node;
    if !on(node) {
        safe = node.parent()?;
        let is_alone = || node.left_sibling().is_none() && node.right_sibling().is_none();
        let holds = node.has_block() || safe.kind() == Kind::Begin && is_alone();
        if !holds || !on(safe) {
            return None;
        }
    }
    Some((safe.parent()?, safe))
}

/// `a&.b && a.b.c` has made sure of it.
fn needs_safe_navigation(call: Node<'_>) -> bool {
    let Some(parent) = call.parent().filter(|parent| parent.kind() == Kind::And) else {
        return true;
    };
    let (Some(lhs), Some(rhs)) = (parent.lhs(), parent.rhs()) else {
        return true;
    };
    !rhs.same_code(call)
        || match (lhs.receiver(), rhs.receiver()) {
            (Some(a), Some(b)) => !a.same_code(b),
            (None, None) => false,
            _ => true,
        }
}

/// `a&.b ? a&.b.c : d`
fn is_branch_on(condition: Node<'_>, call: Node<'_>, branch: Option<Node<'_>>) -> bool {
    let asked = call.parent().filter(|parent| parent.kind() == Kind::If);
    let asked = asked.and_then(Node::condition);
    branch.is_some_and(|branch| branch.is(call)) && asked.is_some_and(|c| c.same_code(condition))
}

fn with_safe_navigation(call: Node<'_>, at: Span, cx: &Cx<'_>) -> String {
    let code = if is_index(call) {
        let arguments: Vec<&str> = call.arguments().map(Node::source).collect();
        let name = call.method_name().unwrap_or("");
        format!("{name}({})", arguments.join(", "))
    } else {
        cx.text(at).to_owned()
    };
    let dot = if code.starts_with('.') { "" } else { "." };
    format!("&{dot}{code}")
}

fn is_index(call: Node<'_>) -> bool {
    matches!(call.method_name(), Some("[]" | "[]="))
}

/// `command_call_allowed?`: here `a&.+ b` can do without parentheses.
fn may_be_command(call: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let Some(parent) = call.parent() else {
        return true;
    };
    let kind = parent.kind();
    let takes_arguments = match kind {
        Send | Csend => !parent.is_assignment() && !parent.is_operator_method(),
        _ => matches!(kind, Yield | Super | Return | Break | Next),
    };
    if takes_arguments {
        return is_sole_argument(call, parent, cx);
    }
    let is_condition = parent.condition().is_some_and(|c| c.is(call));
    match kind {
        And | Or if parent.is_semantic_operator() => true,
        If if !parent.is_ternary() && is_condition => true,
        While | Until | WhilePost | UntilPost | Case | CaseMatch if is_condition => true,
        _ => is_statement(call, parent, cx),
    }
}

fn is_sole_argument(call: Node<'_>, parent: Node<'_>, cx: &Cx<'_>) -> bool {
    let mut arguments = parent.arguments();
    let after = &cx.source().text()[call.span().end as usize..];
    arguments.next().is_some_and(|first| first.is(call))
        && arguments.next().is_none()
        && !(parent.is_parenthesized() && parent.is_multiline())
        && !after.trim_start_matches(is_space).starts_with(',')
}

fn is_statement(node: Node<'_>, parent: Node<'_>, cx: &Cx<'_>) -> bool {
    use Kind::*;
    let is_body = || parent.body().is_some_and(|body| body.is(node));
    let is_condition = || parent.condition().is_some_and(|c| c.is(node));
    match parent.kind() {
        Begin | Kwbegin | Rescue | Ensure => true,
        Block | Numblock | Itblock | When | InPattern | While | Until | Class | Module | Sclass => {
            is_body()
        }
        If if parent.is_ternary() => false,
        If | Case | CaseMatch => !is_condition(),
        Def | Defs => !parent.is_endless(),
        Resbody => is_body() && !is_rescue_modifier(cx, parent),
        _ => {
            parent.is_assignment()
                && parent.children().last().is_some_and(|last| last.is(node))
                && parent
                    .parent()
                    .is_none_or(|outer| is_statement(parent, outer, cx))
        }
    }
}
