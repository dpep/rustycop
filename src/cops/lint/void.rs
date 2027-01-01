use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

const BINARY: [&str; 13] = [
    "*", "/", "%", "+", "-", "==", "===", "!=", "<", ">", "<=", ">=", "<=>",
];
const UNARY: [&str; 4] = ["+@", "-@", "~", "!"];

/// Methods that return something new, and have a variant with `!` that doesn't.
#[rustfmt::skip]
const WITH_BANG: [&str; 36] = [
    "capitalize", "chomp", "chop", "compact", "delete_prefix", "delete_suffix", "downcase",
    "encode", "flatten", "gsub", "lstrip", "merge", "next", "reject", "reverse", "rotate",
    "rstrip", "scrub", "select", "shuffle", "slice", "sort", "sort_by", "squeeze", "strip", "sub",
    "succ", "swapcase", "tr", "tr_s", "transform_values", "unicode_normalize", "uniq", "upcase",
    "collect", "map",
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/Void", |config| {
        let methods = config.get("CheckForMethodsWithNoSideEffects");
        Ok(Void {
            checks_methods: methods.is_some_and(Value::is_truthy),
        })
    })
}

struct Void {
    checks_methods: bool,
}

impl Cop for Void {
    /// Of blocks with a single expression, only those of `tap` discard it.
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Begin, Kind::Kwbegin, Kind::Ensure])
            .blocks_of(&["tap"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::Begin | Kind::Kwbegin => self.check_sequence(node, cx),
            Kind::Ensure => {
                let branch = node.ensure_branch();
                if let Some(branch) = branch.filter(|branch| branch.kind() != Kind::Begin) {
                    self.check_expression(branch, cx);
                }
            }
            _ => {
                let body = node.body().filter(|body| body.kind() != Kind::Begin);
                if let Some(body) = body {
                    check_operator(body, None, cx);
                    self.check_expression(body, cx);
                }
            }
        }
    }
}

impl Void {
    fn check_sequence<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut expressions = node.children().peekable();
        while let Some(expression) = expressions.next() {
            if expressions.peek().is_none() && is_result_used(node) {
                return;
            }
            check_operator(expression, Some(node), cx);
            self.check_expression(expression, cx);
        }
    }

    fn check_expression<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        match node.kind() {
            Kind::If => {
                if let Some(body) = node.body() {
                    self.check_value(body, cx);
                }
            }
            Kind::Case | Kind::CaseMatch => {
                let branches = node.children().filter_map(|branch| match branch.kind() {
                    Kind::When | Kind::InPattern => branch.body(),
                    _ => None,
                });
                for body in branches.chain(node.else_branch()) {
                    self.check_expression(body, cx);
                }
            }
            _ => self.check_value(node, cx),
        }
    }

    fn check_value<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let kind = node.kind();
        let may_be_void = match kind {
            Kind::Send | Kind::Csend => node.is_method("freeze") || node.is_method("new"),
            Kind::Block | Kind::Numblock | Kind::Itblock => node.is_lambda() || node.is_proc(),
            Kind::Const | Kind::SelfRef | Kind::Defined => true,
            _ => kind.is_literal() || Kind::VARIABLE.contains(&kind),
        };
        if may_be_void {
            report_value(node, cx);
        }
        if self.checks_methods {
            check_method(node, cx);
        }
    }
}

/// A literal, constant, variable, `self`, `defined?` or proc that nothing uses.
fn report_value<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let kind = node.kind();
    let source = node.source();
    let mut at = node.span();
    let is_range = matches!(kind, Kind::Irange | Kind::Erange);
    let message = if is_entirely_literal(node) {
        if is_range || matches!(kind, Kind::Xstr | Kind::Nil) {
            return;
        }
        format!("Literal `{source}` used in void context.")
    } else if kind == Kind::Const && !is_special(node) {
        format!("Constant `{source}` used in void context.")
    } else if kind == Kind::Const || Kind::VARIABLE.contains(&kind) {
        at = node
            .loc(Part::Name)
            .filter(|_| kind != Kind::Const)
            .unwrap_or(at);
        format!("Variable `{}` used in void context.", cx.text(at))
    } else if kind == Kind::SelfRef {
        "`self` used in void context.".to_owned()
    } else if kind == Kind::Defined || node.is_lambda() || node.is_proc() {
        format!("`{source}` used in void context.")
    } else {
        String::new()
    };
    if !message.is_empty() {
        cx.offense_with_fix(at, message, |fixer, cx| remove(fixer, node, cx));
    }
}

/// Whether the value of a sequence may be used. An `each` block's isn't, but RuboCop
/// leaves its last expression alone.
fn is_result_used(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return true;
    };
    let discards = match parent.kind() {
        Kind::Def => parent.is_method("initialize") || parent.is_assignment_method(),
        Kind::Defs => parent.is_assignment_method(),
        Kind::For | Kind::Ensure => true,
        kind if kind.is_any_block() => parent.is_method("each") || parent.is_method("tap"),
        _ => false,
    };
    let last = match parent.kind() {
        Kind::Ensure => parent.ensure_branch(),
        _ => parent.body(),
    };
    !(discards && last.is_some_and(|last| last.same_code(node)))
        || is_in_each(node)
        || (parent.kind().is_any_def() && parent.is_assignment_method())
}

fn is_in_each(node: Node<'_>) -> bool {
    let block = node.ancestors().find(|a| a.kind().is_any_block());
    block.is_some_and(|block| block.is_method("each"))
}

/// An operator in an `each` block may be there for its effect: `list << a`.
fn check_operator<'a>(mut node: Node<'a>, sequence: Option<Node<'a>>, cx: &mut Cx<'a>) {
    while node.kind() == Kind::Begin {
        match node.first_child() {
            Some(first) => node = first,
            None => return,
        }
    }
    let Some(name) = node.method_name().filter(|_| node.kind().is_call()) else {
        return;
    };
    let is_word = name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    let is_operator = !is_word && (BINARY.contains(&name) || UNARY.contains(&name));
    if !is_operator || !is_operation(node, name, cx) || sequence.is_some_and(is_in_each) {
        return;
    }
    let (Some(selector), Some(receiver)) = (node.selector(), node.receiver()) else {
        return;
    };
    let message = format!("Operator `{name}` used in void context.");
    cx.offense_with_fix(selector, message, |fixer, cx| {
        if !node.has_arguments() {
            return fixer.replace(node, receiver.source());
        }
        if let Some(dot) = node.loc(Part::Dot) {
            fixer.remove(dot);
        }
        let space = Space {
            newlines: false,
            ..Space::default()
        };
        fixer.replace(with_surrounding_space(cx, selector, space), "\n");
    });
}

fn is_operation(node: Node<'_>, name: &str, cx: &Cx<'_>) -> bool {
    use Kind::{BlockPass, ForwardedArgs, ForwardedRestarg, Hash, Splat};
    let mut arguments = node.arguments();
    let Some(argument) = arguments.next() else {
        return UNARY.contains(&name) || node.loc(Part::Dot).is_none();
    };
    let after = Span::new(argument.span().end, node.span().end);
    if arguments.next().is_some() || cx.text(after).contains(',') {
        return false;
    }
    match argument.kind() {
        Hash => argument.has_braces(),
        kind => !matches!(kind, Splat | BlockPass | ForwardedArgs | ForwardedRestarg),
    }
}

fn check_method<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let call = node.send_node().unwrap_or(node);
    let name = node.method_name().unwrap_or("");
    let is_call = node.kind().is_call() || node.kind().is_any_block();
    if !is_call || !WITH_BANG.contains(&name) {
        return;
    }
    let better = match name {
        "collect" | "map" => "each".to_owned(),
        _ => format!("{name}!"),
    };
    let message = format!("Method `#{name}` used in void context. Did you mean `#{better}`?");
    cx.offense_with_fix(node, message, |fixer, _| {
        if let Some(selector) = call.selector() {
            fixer.replace(selector, better);
        }
    });
}

fn remove<'a>(fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) {
    use Kind::{Case, CaseMatch, If, InPattern, When};
    let in_setter = || {
        let def = node.ancestors().find(|a| a.kind().is_any_def());
        def.is_some_and(Node::is_assignment_method)
    };
    let is_branch = |parent: Node<'_>| parent.is_any(&[If, Case, When, CaseMatch, InPattern]);
    if node.kind() == Kind::Const && !is_special(node)
        || is_entirely_literal(node) && node.descendants().any(|n| n.kind() == Kind::Begin)
        || node.parent().is_some_and(is_branch)
        || in_setter()
    {
        return;
    }
    let span = node
        .span()
        .join(node.loc(Part::HeredocEnd).unwrap_or(node.span()));
    let space = Space {
        side: Side::Left,
        ..Space::default()
    };
    fixer.remove(with_surrounding_space(cx, span, space));
}

/// `__ENCODING__`, which is a constant to the parser.
fn is_special(node: Node<'_>) -> bool {
    matches!(node.source(), "__FILE__" | "__LINE__" | "__ENCODING__")
}

fn is_entirely_literal(node: Node<'_>) -> bool {
    match node.kind() {
        Kind::Array => node.children().all(is_entirely_literal),
        Kind::Hash => node
            .pairs()
            .all(|pair| pair.children().all(is_entirely_literal)),
        Kind::Send | Kind::Csend => {
            node.is_method("freeze") && node.receiver().is_some_and(is_entirely_literal)
        }
        kind => kind.is_literal(),
    }
}
