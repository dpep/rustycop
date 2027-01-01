//! Adapted from RuboCop's `lint/unreachable_code.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UnreachableCode", |_| Ok(UnreachableCode))
}

const METHODS: [&str; 6] = ["raise", "fail", "throw", "exit", "exit!", "abort"];

struct UnreachableCode;

/// Something in the file may have unreachable code after it.
#[derive(Default)]
struct Suspected(bool);

impl Cop for UnreachableCode {
    fn interests(&self) -> Interests {
        use Kind::*;
        Interests::new()
            .kinds(&[Return, Next, Break, Retry, Redo])
            .sends(&METHODS)
    }

    // Few of these have code after them, and far fewer than statements that have to be
    // looked into.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !cx.state::<Suspected>().0 && is_suspect(node) {
            cx.state::<Suspected>().0 = true;
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        if !cx.state::<Suspected>().0 {
            return;
        }
        let mut redefined = Redefined::default();
        // RuboCop counts the blocks it is in, and doesn't count down for those with `_1`
        // or `it`.
        let mut stays_in_eval = false;
        for node in cx.root().into_iter().flat_map(Node::each_node) {
            match node.kind() {
                Kind::Begin | Kind::Kwbegin => check(node, stays_in_eval, &mut redefined, cx),
                Kind::Numblock | Kind::Itblock => stays_in_eval |= is_instance_eval(node),
                _ => {}
            }
        }
    }
}

/// Goes up from a command that leaves, as long as what is around leaves as well.
fn is_suspect(node: Node<'_>) -> bool {
    use Kind::*;
    let mut leaving = node;
    while let Some(around) = leaving.parent() {
        let goes_on = match around.kind() {
            Begin | Kwbegin if leaving.right_sibling().is_some() => return true,
            Begin | Kwbegin | When | InPattern => true,
            If => around.if_branch().is_some() && around.else_branch().is_some(),
            Case | CaseMatch => around.else_branch().is_some(),
            _ => false,
        };
        if !goes_on {
            break;
        }
        leaving = around;
    }
    false
}

/// By place in `METHODS`: those that the file has defined so far.
#[derive(Default)]
struct Redefined([bool; METHODS.len()]);

/// `self` may have its own methods there.
fn is_instance_eval(node: Node<'_>) -> bool {
    node.kind().is_any_block() && node.is_method("instance_eval")
}

fn check<'a>(node: Node<'a>, in_eval: bool, redefined: &mut Redefined, cx: &mut Cx<'a>) {
    let in_eval = in_eval || node.ancestors().any(is_instance_eval);
    let mut statements = node.children().peekable();
    while let Some(statement) = statements.next() {
        if statements.peek().is_some() && leaves(statement, in_eval, redefined) {
            break;
        }
    }
    for unreachable in statements {
        cx.offense(unreachable, "Unreachable code detected.");
    }
}

/// Nothing after it runs.
fn leaves(node: Node<'_>, in_eval: bool, redefined: &mut Redefined) -> bool {
    use Kind::*;
    let mut leaves_too = |node: Node<'_>| leaves(node, in_eval, redefined);
    match node.kind() {
        Return | Next | Break | Retry | Redo => true,
        Send => flow_method(node).is_some_and(|method| match node.receiver() {
            Some(on) => on.is_global_const("Kernel"),
            None => !in_eval && !redefined.0[method],
        }),
        Begin | Kwbegin => node.children().any(leaves_too),
        If => {
            let branches = node.if_branch().zip(node.else_branch());
            branches.is_some_and(|(one, other)| leaves_too(one) && leaves_too(other))
        }
        Case | CaseMatch => {
            let mut branches = node
                .children()
                .filter(|branch| matches!(branch.kind(), When | InPattern));
            node.else_branch().is_some_and(&mut leaves_too)
                && branches.all(|branch| branch.body().is_some_and(&mut leaves_too))
        }
        Def | Defs => {
            if let Some(method) = flow_method(node) {
                redefined.0[method] = true;
            }
            false
        }
        _ => false,
    }
}

fn flow_method(node: Node<'_>) -> Option<usize> {
    let name = node.method_name()?;
    METHODS.iter().position(|method| *method == name)
}
