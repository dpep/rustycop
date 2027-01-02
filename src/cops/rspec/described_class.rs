//! Adapted from rubocop-rspec's `rspec/described_class.rb` (MIT, Copyright (c) 2014 Ian MacLeod).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::rspec::{Language, called, is_on_rspec};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId};

const DESCRIBED_CLASS: &str = "described_class";

pub(crate) fn def() -> CopDef {
    CopDef::new("RSpec/DescribedClass", |config| {
        let styles = [(DESCRIBED_CLASS, false), ("explicit", true)];
        let only_static = config.get("OnlyStaticConstants");
        Ok(DescribedClass {
            language: Language::new(config)?,
            is_explicit: EnforcedStyle::new(config, &styles)?.chosen(),
            skips_blocks: config.is_on("SkipBlocks"),
            only_static: only_static.is_none() || config.is_on("OnlyStaticConstants"),
        })
    })
}

struct DescribedClass {
    language: Language,
    is_explicit: bool,
    skips_blocks: bool,
    only_static: bool,
}

/// The groups around the current node that describe a class, with that class.
#[derive(Default)]
struct Open(Vec<(NodeId, NodeId)>);

/// A constant as written, or `None` for one in `self::A` and the like. Its first part is `None`
/// if it is not about the namespace, as in `::A`.
type Name<'a> = Option<Vec<Option<&'a str>>>;

/// RuboCop fails on a constant.
struct Fails;

impl Cop for DescribedClass {
    fn interests(&self) -> Interests {
        let interests = Interests::new().plain_blocks_of(&["describe"]);
        match self.is_explicit {
            true => interests.sends(&[DESCRIBED_CLASS]),
            false => interests.kinds(&[Kind::Const]),
        }
    }

    /// The Ruby starts from the groups, and looks into all of their code.
    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Block {
            if let Some(class) = described(node) {
                cx.state::<Open>().0.push((node.id(), class.id()));
            }
            return;
        }
        let (group, class) = loop {
            let Some(&(group, class)) = cx.state::<Open>().0.last() else {
                return;
            };
            if cx.node(group).contains(node) {
                break (cx.node(group), cx.node(class));
            }
            cx.state::<Open>().0.pop();
        };
        if node.is(class) || !self.is_explicit && !may_be(node, class) {
            return;
        }
        if !self.is_reached(node, group) {
            return;
        }
        if !self.is_explicit {
            match is_same(node, class) {
                Ok(true) => {}
                Ok(false) => return,
                Err(Fails) => return cx.hand_over("RuboCop fails on the namespace of a constant"),
            }
        }
        self.report(node, class, cx);
    }
}

impl DescribedClass {
    /// Whether the search from a group gets to the node: from this one, which is the closest, if
    /// the node is in its body, or from one around it.
    fn is_reached<'a>(&self, node: Node<'a>, group: Node<'a>) -> bool {
        let is_in_body = |group: Node<'a>, node: Node<'a>| {
            group
                .body()
                .is_some_and(|body| body.is(node) || body.contains(node))
        };
        for around in node.ancestors() {
            let is_group = around.is(group) || group.contains(node) && described(around).is_some();
            if is_group && is_in_body(around, node) {
                return true;
            }
            let is_const = self.only_static && around.kind() == Kind::Const;
            if is_const || self.ends_scope(around) {
                return false;
            }
        }
        false
    }

    fn report<'a>(&self, node: Node<'a>, class: Node<'a>, cx: &mut Cx<'a>) {
        let name = || class.const_name().unwrap_or_default();
        let (replacement, found) = match self.is_explicit {
            true => (name(), DESCRIBED_CLASS.to_owned()),
            false => (
                DESCRIBED_CLASS.to_owned(),
                node.const_name().unwrap_or_default(),
            ),
        };
        let message = format!("Use `{replacement}` instead of `{found}`.");
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, replacement));
    }

    fn ends_scope(&self, node: Node<'_>) -> bool {
        match node.kind() {
            Kind::Def | Kind::Class | Kind::Module => true,
            kind if kind.is_any_block() => {
                let Some(call) = node.send_node() else {
                    return false;
                };
                kind == Kind::Block && is_other_self(call)
                    || self.skips_blocks && !self.is_rspec(call)
            }
            _ => false,
        }
    }

    /// `rspec_block?`
    fn is_rspec(&self, call: Node<'_>) -> bool {
        let name = call.method_name().filter(|_| is_on_rspec(call));
        name.is_some_and(|name| self.language.has(name))
    }
}

/// `described_constant`: the class of `describe A do`.
fn described<'a>(node: Node<'a>) -> Option<Node<'a>> {
    let call = node.send_node().filter(|_| node.kind() == Kind::Block)?;
    let is_one = call.kind() == Kind::Send
        && call.is_method("describe")
        && node.args().is_some_and(|args| args.first_child().is_none());
    let class = call.first_argument().filter(|_| is_one)?;
    (class.kind() == Kind::Const).then_some(class)
}

/// `common_instance_exec_closure?`
fn is_other_self(call: Node<'_>) -> bool {
    let of = |names: &[&str]| {
        call.receiver().is_some_and(|it| {
            let name = it
                .name()
                .filter(|_| it.kind() == Kind::Const && it.namespace().is_none());
            name.is_some_and(|name| names.contains(&name))
        })
    };
    call.kind() == Kind::Send
        && match call.method_name() {
            Some("new") => of(&["Class", "Module", "Struct"]),
            Some("define") => of(&["Data"]),
            Some(
                "class_eval" | "module_eval" | "instance_eval" | "class_exec" | "module_exec"
                | "instance_exec",
            ) => true,
            _ => false,
        }
}

/// Most have another name, which costs less to see than the whole of it.
fn may_be(node: Node<'_>, class: Node<'_>) -> bool {
    node.name() == class.name() || !has_plain_scope(node)
}

fn has_plain_scope(node: Node<'_>) -> bool {
    let is_plain = |scope: Node<'_>| scope.is_any(&[Kind::Const, Kind::Cbase]);
    node.namespace().is_none_or(is_plain)
}

fn is_same(node: Node<'_>, class: Node<'_>) -> Result<bool, Fails> {
    let is_described = |it: Node<'_>| called(it) == Some(DESCRIBED_CLASS) && !it.has_arguments();
    if node.each_node().any(is_described) {
        return Ok(false);
    }
    // No module starts between the two.
    let is_as_written = has_plain_scope(node) && node.same_code(class);
    Ok(is_as_written || full_name(class)? == full_name(node)?)
}

/// `full_const_name`: with the modules that the code is in.
fn full_name(node: Node<'_>) -> Result<Name<'_>, Fails> {
    let name = written_name(node);
    let mut modules: Vec<Node<'_>> = node
        .ancestors()
        .filter(|it| it.is_any(&[Kind::Class, Kind::Module]))
        .filter_map(Node::identifier)
        .collect();
    if modules.is_empty() {
        return Ok(name);
    }
    let name = name.ok_or(Fails)?;
    if name.first().is_none_or(Option::is_none) {
        return Ok(Some(name));
    }
    modules.reverse();
    let mut full: Vec<Option<&str>> = modules.into_iter().flat_map(module_names).collect();
    // `A::B` in `A` is not another `A`.
    let least = full.len().saturating_sub(name.len());
    let shared = (least..=full.len()).find(|&from| name.starts_with(&full[from..]));
    full.truncate(shared.unwrap_or(full.len()));
    full.extend(name);
    Ok(Some(full))
}

/// `defined_module_name`, taken apart. What isn't a constant has an empty name.
fn module_names(identifier: Node<'_>) -> Vec<Option<&str>> {
    let mut names = vec![identifier.name()];
    let mut namespace = identifier.namespace();
    while let Some(scope) = namespace.filter(|it| it.kind() != Kind::Cbase) {
        let is_const = scope.kind() == Kind::Const;
        names.push(scope.name().filter(|_| is_const).or(Some("")));
        namespace = scope.namespace();
    }
    names.reverse();
    names
}

/// `const_name`
fn written_name(node: Node<'_>) -> Name<'_> {
    let own = node.name();
    let Some(namespace) = node.namespace() else {
        return Some(vec![own]);
    };
    match namespace.kind() {
        Kind::Const => {
            let mut names = written_name(namespace).unwrap_or_default();
            names.push(own);
            Some(names)
        }
        Kind::Lvar | Kind::Cbase | Kind::Send => Some(vec![None, own]),
        _ => None,
    }
}
