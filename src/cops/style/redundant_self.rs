use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId, Part};

const MESSAGE: &str = "Redundant `self` detected.";

/// `Kernel.methods(false)` in a RuboCop process on Ruby 3.4.
#[rustfmt::skip]
const KERNEL_METHODS: &[&str] = &[
    "Array", "Complex", "Float", "Hash", "Integer", "Pathname", "Rational", "String", "URI",
    "__callee__", "__dir__", "__method__", "`", "abort", "at_exit", "autoload", "autoload?",
    "binding", "block_given?", "caller", "caller_locations", "catch", "eval", "exec", "exit",
    "exit!", "fail", "fork", "format", "gets", "global_variables", "iterator?", "lambda", "load",
    "local_variables", "loop", "open", "p", "print", "printf", "proc", "putc", "puts", "raise",
    "rand", "readline", "readlines", "require", "require_relative", "select", "set_trace_func",
    "sleep", "spawn", "sprintf", "srand", "syscall", "system", "test", "throw", "trace_var",
    "trap", "untrace_var", "warn",
];

#[rustfmt::skip]
const KEYWORDS: &[&str] = &[
    "alias", "and", "begin", "break", "case", "class", "def", "defined?", "do", "else", "elsif",
    "end", "ensure", "false", "for", "if", "in", "module", "next", "nil", "not", "or", "redo",
    "rescue", "retry", "return", "self", "super", "then", "true", "undef", "unless", "until",
    "when", "while", "yield", "__FILE__", "__LINE__", "__ENCODING__",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/RedundantSelf", |_config| Ok(RedundantSelf))
}

struct RedundantSelf;

impl Cop for RedundantSelf {
    /// The Ruby keeps the variables of every node in case a call on `self` comes. Here
    /// the first such call works them out.
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::SelfRef])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let call = node.parent().filter(|call| call.kind() == Kind::Send);
        let Some(call) = call.filter(|call| call.receiver().is_some_and(|r| r.is(node))) else {
            return;
        };
        let Some(name) = call.method_name() else {
            return;
        };
        if call.is_operator_method()
            || KEYWORDS.contains(&name)
            || call.is_camel_case_method()
            || call.is_setter_method()
            || call.is_implicit_call()
            || is_assigned_to(call)
            || KERNEL_METHODS.contains(&name)
            || is_block_parameter(call, name)
            || is_variable(call, name, cx)
        {
            return;
        }
        cx.offense_with_fix(node, MESSAGE, |fixer, _| {
            fixer.remove(node);
            if let Some(dot) = call.loc(Part::Dot) {
                fixer.remove(dot);
            }
        });
    }
}

/// `self.a ||= 1`, or one of several targets.
fn is_assigned_to(call: Node<'_>) -> bool {
    let Some(parent) = call.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::Mlhs => true,
        Kind::Splat => parent
            .parent()
            .is_some_and(|outer| outer.kind() == Kind::Mlhs),
        Kind::OpAsgn | Kind::OrAsgn | Kind::AndAsgn => parent.lhs().is_some_and(|lhs| lhs.is(call)),
        _ => false,
    }
}

/// `it` would be the block's parameter.
fn is_block_parameter(call: Node<'_>, name: &str) -> bool {
    let block = || call.ancestors().find(|a| a.kind() == Kind::Block);
    let is_bare = |args: Node<'_>| !args.has_span() && args.first_child().is_none();
    name == "it"
        && !call.has_arguments()
        && !call.has_block()
        && block().and_then(Node::args).is_some_and(is_bare)
}

/// Which code sees a variable, as RuboCop has it: all of a method, or outside of one all
/// of the outermost block, or else one node with what is inside it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Method(NodeId),
    Node(NodeId),
}

impl Scope {
    fn of(node: Node<'_>) -> Self {
        let mut outermost = node;
        for ancestor in node.ancestors() {
            if ancestor.kind().is_any_def() {
                return Scope::Method(ancestor.id());
            }
            if ancestor.kind().is_any_block() {
                outermost = ancestor;
            }
        }
        Scope::Node(outermost.id())
    }

    /// Those of a node and of what is around it.
    fn around(node: Node<'_>) -> Vec<Self> {
        let mut scopes = Vec::new();
        let mut outside_methods = 0;
        for around in std::iter::once(node).chain(node.ancestors()) {
            if around.kind().is_any_def() && !around.is(node) {
                scopes.truncate(outside_methods);
                scopes.push(Scope::Method(around.id()));
                outside_methods = scopes.len();
            }
            if around.kind().is_any_block() && !around.is(node) {
                scopes.truncate(outside_methods);
            }
            scopes.push(Scope::Node(around.id()));
        }
        scopes
    }
}

/// A variable from the place where the cop comes across it, in order of scopes.
struct Variable {
    scope: Scope,
    from: NodeId,
    /// The node that has its name.
    named: NodeId,
}

#[derive(Default)]
struct Variables(Option<Vec<Variable>>);

fn is_variable<'a>(call: Node<'a>, name: &str, cx: &mut Cx<'a>) -> bool {
    if cx.state::<Variables>().0.is_none() {
        let variables = cx.root().map(variables).unwrap_or_default();
        cx.state::<Variables>().0 = Some(variables);
    }
    let Variables(Some(variables)) = cx.state() else {
        return false;
    };
    let mut named = Vec::new();
    for scope in Scope::around(call) {
        let start = variables.partition_point(|variable| variable.scope < scope);
        let inside = variables[start..].iter();
        let inside = inside.take_while(|variable| variable.scope == scope);
        named.extend(inside.filter(|v| v.from < call.id()).map(|v| v.named));
    }
    named.into_iter().any(|id| cx.node(id).name() == Some(name))
}

fn variables(root: Node<'_>) -> Vec<Variable> {
    use Kind::*;
    let mut variables = Vec::new();
    for node in root.each_node() {
        let mut add = |scope: Node<'_>, named: Node<'_>| {
            variables.push(Variable {
                scope: Scope::of(scope),
                from: node.id(),
                named: named.id(),
            });
        };
        match node.kind() {
            Arg | Optarg | Restarg | Kwarg | Kwoptarg | Kwrestarg | Blockarg | Shadowarg => {
                add(node, node);
            }
            Lvasgn | OrAsgn | AndAsgn | Masgn => assigned(node, node.rhs(), &mut add),
            Resbody => {
                let variable = node.exception_variable().filter(|v| v.kind() == Lvasgn);
                if let Some(variable) = variable {
                    add(node, variable);
                }
            }
            InPattern => {
                let found = node.descendants().filter(|n| n.kind() == MatchVar);
                found.for_each(|variable| add(node, variable));
            }
            If | While | Until => {
                for inner in node.descendants().filter(|n| n.is_any(&[Lvasgn, Masgn])) {
                    assigned(inner, node.condition(), &mut add);
                }
            }
            _ => {}
        }
    }
    variables.sort_unstable_by_key(|variable| variable.scope);
    variables
}

/// What an assignment adds: its variables, to the value, or to each argument if that is a
/// call.
fn assigned<'a>(
    assignment: Node<'a>,
    value: Option<Node<'a>>,
    add: &mut impl FnMut(Node<'a>, Node<'a>),
) {
    let Some(value) = value else {
        return;
    };
    let mut add_to_value = |target: Node<'a>| {
        if target.kind() != Kind::Lvasgn {
            return;
        }
        if value.kind() == Kind::Send && value.has_arguments() {
            value.arguments().for_each(|argument| add(argument, target));
        } else {
            add(value, target);
        }
    };
    match assignment.kind() {
        Kind::Lvasgn => add_to_value(assignment),
        Kind::Masgn => {
            let targets = assignment.lhs().into_iter().flat_map(Node::children);
            targets.for_each(add_to_value);
        }
        _ => assignment.lhs().into_iter().for_each(add_to_value),
    }
}
