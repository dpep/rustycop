use crate::cops::support::module_names::{
    defined_module, is_new_class, is_new_module, parent_module_name,
};
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Literal, Node, NodeId, Part};
use crate::plugin::{Span, Value};
use rustc_hash::FxBuildHasher;
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;

/// Without the part that needs a project index: RuboCop runs when that is on.
pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DuplicateMethods", |config| {
        let extensions = config.all_cops("ActiveSupportExtensionsEnabled");
        let delegating = match config.get("DelegatingMethods") {
            _ if !extensions.is_some_and(Value::is_truthy) => Vec::new(),
            Some(names) => names.strings().map(str::to_owned).collect(),
            None => vec!["delegate".to_owned()],
        };
        Ok(DuplicateMethods {
            config: config.clone(),
            delegating,
        })
    })
}

struct DuplicateMethods {
    config: CopConfig,
    /// Methods that are called like `delegate`.
    delegating: Vec<String>,
}

const DEFINING: [&str; 11] = [
    "alias_method",
    "attr",
    "attr_reader",
    "attr_writer",
    "attr_accessor",
    "def_delegator",
    "def_instance_delegator",
    "def_delegators",
    "def_instance_delegators",
    "remove_method",
    "undef_method",
];

impl Cop for DuplicateMethods {
    fn interests(&self) -> Interests {
        let delegating: Vec<&str> = self.delegating.iter().map(String::as_str).collect();
        Interests::new()
            .kinds(&[Kind::Def, Kind::Defs, Kind::Alias, Kind::Undef])
            .sends(&DEFINING)
            .sends(&delegating)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() != Kind::Send || node.receiver().is_none() {
            cx.state::<Places>().0.push(node.id());
        }
    }

    /// Working out which module a method is in is most of the work, and a name that
    /// occurs once needs none of it.
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        let places = std::mem::take(&mut cx.state::<Places>().0);
        let hasher = FxBuildHasher;
        let mut names = Vec::new();
        for &id in &places {
            self.each_name(cx.node(id), &mut |action, name| {
                if !matches!(action, Action::Remove) {
                    names.push(hasher.hash_one(name));
                }
            });
        }
        names.sort_unstable();
        let repeated = names.windows(2).filter(|pair| pair[0] == pair[1]);
        let repeated: Vec<u64> = repeated.map(|pair| pair[0]).collect();
        if repeated.is_empty() {
            return;
        }
        for id in places {
            let node = cx.node(id);
            self.each_name(node, &mut |action, name| {
                if repeated.binary_search(&hasher.hash_one(name)).is_ok() {
                    self.apply(action, node, name, cx);
                }
            });
        }
    }
}

/// What defines or removes methods.
#[derive(Default)]
struct Places(Vec<NodeId>);

/// Where each method was defined.
#[derive(Default)]
struct Definitions(HashMap<String, NodeId>);

/// The methods that were defined again in a `rescue` or `ensure`.
#[derive(Default)]
struct Redefined(HashSet<(Kind, String)>);

#[derive(Clone, Copy)]
enum Action {
    Define,
    /// `def self.name`
    DefineSingleton,
    /// What is defined after `undef` isn't a duplicate.
    Remove,
}

impl DuplicateMethods {
    /// The methods that a node defines or removes.
    fn each_name(&self, node: Node<'_>, act: &mut dyn FnMut(Action, &str)) {
        let name = node.method_name().unwrap_or("");
        match node.kind() {
            Kind::Def => act(Action::Define, name),
            Kind::Defs => act(Action::DefineSingleton, name),
            Kind::Alias => alias(node.children(), act),
            Kind::Undef => {
                let names = node.children().filter_map(symbol);
                names.for_each(|name| act(Action::Remove, name));
            }
            _ => self.each_name_in_call(node, name, act),
        }
    }

    fn each_name_in_call(&self, call: Node<'_>, method: &str, act: &mut dyn FnMut(Action, &str)) {
        let arguments = call.arguments();
        match method {
            "alias_method" => alias(arguments, act),
            "attr" | "attr_reader" | "attr_writer" | "attr_accessor" => {
                let is_attr = method == "attr";
                let is_true = |second: Node<'_>| second.kind() == Kind::True;
                let is_writable = if is_attr {
                    arguments.clone().count() == 2 && arguments.clone().nth(1).is_some_and(is_true)
                } else {
                    method != "attr_reader"
                };
                let count = if is_attr { 1 } else { usize::MAX };
                for name in arguments.take(count).filter_map(symbol) {
                    if method != "attr_writer" {
                        act(Action::Define, name);
                    }
                    if is_writable {
                        act(Action::Define, &format!("{name}="));
                    }
                }
            }
            _ if self.delegating.iter().any(|known| known == method) => delegated(call, act),
            _ => {
                let names: Option<Vec<&str>> = arguments.map(text).collect();
                let names = names.unwrap_or_default();
                let (action, from) = match (method, names.len()) {
                    ("remove_method" | "undef_method", _) => (Action::Remove, 0),
                    ("def_delegator" | "def_instance_delegator", 2 | 3) => {
                        (Action::Define, names.len() - 1)
                    }
                    ("def_delegators" | "def_instance_delegators", 2..) => (Action::Define, 1),
                    _ => return,
                };
                names[from..].iter().for_each(|name| act(action, name));
            }
        }
    }

    fn apply<'a>(&self, action: Action, node: Node<'a>, name: &str, cx: &mut Cx<'a>) {
        let is_attribute = ["attr", "attr_reader", "attr_writer", "attr_accessor"];
        let is_attribute = is_attribute.iter().any(|name| node.is_method(name));
        match action {
            Action::Remove => {
                if let Some((name, block)) = instance_method(node, name) {
                    let key = key(node, &name, block);
                    cx.state::<Definitions>().0.remove(&key);
                }
            }
            _ if is_conditional(node) && !(node.kind() == Kind::Send && is_attribute) => {}
            Action::Define => {
                if let Some((name, block)) = instance_method(node, name) {
                    self.found(node, &name, block, cx);
                }
            }
            Action::DefineSingleton => {
                if let Some((scope, block)) = singleton(node) {
                    self.found(node, &format!("{scope}.{name}"), block, cx);
                }
            }
        }
    }

    fn found<'a>(&self, node: Node<'a>, name: &str, block: Option<Node<'a>>, cx: &mut Cx<'a>) {
        let key = key(node, name, block);
        let Some(&earlier) = cx.state::<Definitions>().0.get(&key) else {
            cx.state::<Definitions>().0.insert(key, node.id());
            return;
        };
        let guard = node.ancestors().map(Node::kind);
        let guard = { guard }.find(|kind| matches!(kind, Kind::Rescue | Kind::Ensure));
        if let Some(guard) = guard
            && cx.state::<Redefined>().0.insert((guard, key.clone()))
        {
            cx.state::<Definitions>().0.insert(key, node.id());
            return;
        }
        let at = match node.kind().is_any_def() {
            true => node.loc(Part::Keyword).zip(node.loc(Part::Name)),
            false => None,
        };
        let at = at.map_or(node.span(), |(keyword, name): (Span, Span)| {
            keyword.join(name)
        });
        let path = self.config.smart_path(cx.path());
        let message = format!(
            "Method `{name}` is defined at both {path}:{} and {path}:{}.",
            cx.node(earlier).first_line(),
            node.first_line(),
        );
        cx.offense(at, message);
    }
}

/// One name for another. A method may have itself for an alias, to silence Ruby.
fn alias<'a>(names: impl Iterator<Item = Node<'a>>, act: &mut dyn FnMut(Action, &str)) {
    let names: Vec<_> = names.map(symbol).collect();
    if let [Some(name), Some(original)] = names[..]
        && name != original
    {
        act(Action::Define, name);
    }
}

/// `delegate :a, to: :b`
fn delegated(call: Node<'_>, act: &mut dyn FnMut(Action, &str)) {
    let arguments: Vec<_> = call.arguments().collect();
    let Some((options, names)) = arguments.split_last() else {
        return;
    };
    let option = |name| {
        let mut pairs = options.pairs();
        let pair = pairs.find(|pair| pair.key().and_then(symbol) == Some(name));
        pair.and_then(Node::pair_value)
    };
    let names: Option<Vec<_>> = names.iter().map(|&name| text(name)).collect();
    let (Some(names), Some(to)) = (names, option("to").and_then(text)) else {
        return;
    };
    let prefix = option("prefix").and_then(|prefix| match prefix.kind() {
        Kind::True => Some(to),
        _ => text(prefix),
    });
    for name in names {
        match prefix {
            Some(prefix) => act(Action::Define, &format!("{prefix}_{name}")),
            None => act(Action::Define, name),
        }
    }
}

/// The module of `def self.a` or `def A.a`, and the block that makes it if it has no name.
fn singleton(node: Node<'_>) -> Option<(String, Option<Node<'_>>)> {
    let on = node.receiver()?;
    match on.kind() {
        Kind::Const => Some((look_up(node, on.name()?)?, None)),
        Kind::SelfRef => match parent_module_name(node) {
            Some(name) => Some((name, None)),
            None => {
                let block = anonymous_module(node)?;
                let name = qualified(parent_module_name(block), None, "Object");
                Some((name, Some(block)))
            }
        },
        _ => None,
    }
}

fn symbol(node: Node<'_>) -> Option<&str> {
    text(node).filter(|_| node.kind() == Kind::Sym)
}

/// The value of a symbol or string.
fn text(node: Node<'_>) -> Option<&str> {
    match node.value() {
        Some(Literal::Str(text)) => Some(text),
        _ => None,
    }
}

/// Another definition may be used then, for example on another platform.
fn is_conditional(node: Node<'_>) -> bool {
    let mut ancestors = node.ancestors();
    ancestors.any(|a| a.is_any(&[Kind::If, Kind::Case, Kind::CaseMatch]))
}

/// A method's whole name, and the block that makes its module if that has no name.
fn instance_method<'a>(node: Node<'a>, name: &str) -> Option<(String, Option<Node<'a>>)> {
    if let Some(scope) = parent_module_name(node) {
        return Some((format!("{}{name}", humanized(&scope)), None));
    }
    if let Some(block) = anonymous_module(node) {
        let mut scope = qualified(parent_module_name(block), None, "Object");
        if node.ancestors().any(|a| a.kind() == Kind::Sclass) {
            scope = format!("#<Class:{scope}>");
        }
        return Some((format!("{}{name}", humanized(&scope)), Some(block)));
    }
    let singleton = node.ancestors().find(|a| a.kind() == Kind::Sclass)?;
    let of = singleton
        .identifier()
        .filter(|of| of.kind() == Kind::Send)?;
    Some((format!("{}.{name}", of.method_name()?), None))
}

/// `A.` for `A::#<Class:A>` and for `#<Class:A>`, and `A#` for `A`.
fn humanized(scope: &str) -> String {
    const OPEN: &str = "#<Class:";
    // RuboCop's regular expression, which takes the first place where either of its parts
    // fits, and the longest name there.
    let opens_from = |at: usize| {
        scope[at..]
            .rmatch_indices(OPEN)
            .map(move |(open, _)| at + open)
    };
    let after_same_name = |at: usize| {
        let repeats = |&open: &usize| {
            let name = scope[at..open].strip_suffix("::");
            let inside = &scope[open + OPEN.len()..];
            name.and_then(|name| inside.strip_prefix(name))
                .is_some_and(|rest| rest.starts_with('>'))
        };
        let open = opens_from(at).find(repeats)?;
        let end = open + OPEN.len() + (open - 2 - at) + 1;
        Some((&scope[at..open - 2], end))
    };
    let in_brackets = |at: usize| {
        let inside = scope[at..].strip_prefix(OPEN)?;
        let close = inside.rfind('>')?;
        let after = at + OPEN.len() + close + 1;
        let separator = if scope[after..].starts_with("::") {
            2
        } else {
            0
        };
        Some((&inside[..close], after + separator))
    };
    let mut places = scope.char_indices().map(|(at, _)| at);
    let found = places.find_map(|at| {
        let (name, end) = after_same_name(at).or_else(|| in_brackets(at))?;
        Some((at, name, end))
    });
    let mut scope = match found {
        Some((at, name, end)) => format!("{}{name}.{}", &scope[..at], &scope[end..]),
        None => scope.to_owned(),
    };
    if !scope.ends_with('.') {
        scope.push('#');
    }
    scope
}

fn key(node: Node<'_>, name: &str, block: Option<Node<'_>>) -> String {
    let def = node.ancestors().find(|a| a.kind().is_any_def());
    let def = def.and_then(Node::method_name);
    let inside = def.map(|def| format!("{def}.")).unwrap_or_default();
    let place = block.and_then(place).map(|place| format!("@{place}"));
    format!("{inside}{name}{}", place.unwrap_or_default())
}

/// What tells a module without a name from another one.
fn place(block: Node<'_>) -> Option<String> {
    use Kind::{Begin, Casgn, Ivasgn};
    let parent = block.parent()?;
    let kind = parent.kind();
    let is_call = kind.is_call();
    let has_place = is_call || kind.is_any_block() || kind.is_any_def();
    if !has_place && !matches!(kind, Begin | Casgn | Ivasgn) {
        return None;
    }
    let receiver = parent.receiver().filter(|&on| !is_new_module(on));
    if let Some(receiver) = receiver.filter(|_| !(is_call && is_new_class(block))) {
        let name = parent.method_name().unwrap_or("");
        return Some(format!("{}.{name}", receiver.source()));
    }
    let is_statement = || {
        parent
            .parent()
            .is_some_and(|outer| outer.kind().is_any_block())
    };
    (kind != Begin || is_statement()).then(|| block.span().start.to_string())
}

/// The `Class.new { }` around a method, unless it is given to a local variable.
fn anonymous_module(node: Node<'_>) -> Option<Node<'_>> {
    let block = node.ancestors().find(|a| a.kind() == Kind::Block)?;
    let is_assigned = block.parent().is_some_and(|p| p.kind() == Kind::Lvasgn);
    let is_other = |class: Node<'_>| {
        class.kind() == Kind::Sclass
            && class
                .identifier()
                .is_some_and(|of| of.kind() != Kind::SelfRef)
    };
    (is_new_module(block) && !is_assigned && !node.ancestors().any(is_other)).then_some(block)
}

/// The module around a method that `def Name.method` is about.
fn look_up(node: Node<'_>, name: &str) -> Option<String> {
    for around in node.ancestors() {
        let mut next = defined_module(around);
        while let Some((namespace, known)) = next {
            if known == name {
                return Some(qualified(parent_module_name(around), namespace, known));
            }
            let outer = namespace.filter(|outer| outer.kind() == Kind::Const);
            next = outer.and_then(|outer| Some((outer.namespace(), outer.name()?)));
        }
    }
    None
}

fn qualified(enclosing: Option<String>, namespace: Option<Node<'_>>, name: &str) -> String {
    let namespace = namespace.map(|n| n.const_name().unwrap_or_default());
    let enclosing = enclosing.unwrap_or_default();
    let enclosing = Some(enclosing).filter(|enclosing| enclosing != "Object");
    let parts = enclosing.into_iter().chain(namespace);
    let parts: Vec<String> = parts.chain([name.to_owned()]).collect();
    parts.join("::")
}
