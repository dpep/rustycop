use crate::cops::support::module_names::{
    defined_module, is_new_class, is_new_module, parent_module_name,
};
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Literal, Node, NodeId, Part};
use crate::plugin::{Span, Value};
use std::collections::{HashMap, HashSet};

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
        match node.kind() {
            Kind::Def => {
                let name = node.method_name().unwrap_or("");
                if !is_conditional(node) {
                    self.found_instance_method(node, name, cx);
                }
            }
            Kind::Defs if !is_conditional(node) => self.found_singleton_method(node, cx),
            Kind::Alias => {
                let names: Vec<_> = node.children().filter_map(symbol).collect();
                if let [name, original] = names[..] {
                    self.found_alias(node, name, original, cx);
                }
            }
            Kind::Undef => removed(node, node.children().filter_map(symbol), cx),
            Kind::Send if node.receiver().is_none() => self.check_call(node, cx),
            _ => {}
        }
    }
}

/// Where each method was defined.
#[derive(Default)]
struct Definitions(HashMap<String, NodeId>);

/// The methods that were defined again in a `rescue` or `ensure`.
#[derive(Default)]
struct Redefined(HashSet<(Kind, String)>);

impl DuplicateMethods {
    fn check_call<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let arguments: Vec<Node<'a>> = node.arguments().collect();
        let name = node.method_name().unwrap_or("");
        match name {
            "alias_method" => {
                let names: Vec<_> = arguments.iter().copied().filter_map(symbol).collect();
                if let ([name, original], 2) = (&names[..], arguments.len()) {
                    self.found_alias(node, name, original, cx);
                }
            }
            "attr" | "attr_reader" | "attr_writer" | "attr_accessor" => {
                let is_writable = match (name, &arguments[..]) {
                    ("attr", [_, last]) => last.kind() == Kind::True,
                    _ => matches!(name, "attr_writer" | "attr_accessor"),
                };
                let count = if name == "attr" { 1 } else { arguments.len() };
                for attribute in arguments.into_iter().take(count).filter_map(symbol) {
                    if name != "attr_writer" {
                        self.found_instance_method(node, attribute, cx);
                    }
                    if is_writable {
                        self.found_instance_method(node, &format!("{attribute}="), cx);
                    }
                }
            }
            "remove_method" | "undef_method" => {
                if arguments.iter().all(|&argument| text(argument).is_some()) {
                    removed(node, arguments.into_iter().filter_map(text), cx);
                }
            }
            _ if is_conditional(node) => {}
            _ if self.delegating.iter().any(|known| known == name) => {
                self.found_delegate(node, &arguments, cx);
            }
            _ => {
                let names: Option<Vec<_>> = arguments.into_iter().map(text).collect();
                let names = names.unwrap_or_default();
                let defined = match name {
                    "def_delegator" | "def_instance_delegator" => match names[..] {
                        [_, _] | [_, _, _] => &names[names.len() - 1..],
                        _ => &[],
                    },
                    _ => names.get(1..).unwrap_or_default(),
                };
                for name in defined {
                    self.found_instance_method(node, name, cx);
                }
            }
        }
    }

    fn found_alias<'a>(&self, node: Node<'a>, name: &str, original: &str, cx: &mut Cx<'a>) {
        if name != original && !is_conditional(node) {
            self.found_instance_method(node, name, cx);
        }
    }

    /// `delegate :a, to: :b`
    fn found_delegate<'a>(&self, node: Node<'a>, arguments: &[Node<'a>], cx: &mut Cx<'a>) {
        let Some((&options, names)) = arguments.split_last() else {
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
                Some(prefix) => {
                    self.found_instance_method(node, &format!("{prefix}_{name}"), cx);
                }
                None => self.found_instance_method(node, name, cx),
            }
        }
    }

    fn found_singleton_method<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(on), Some(name)) = (node.receiver(), node.method_name()) else {
            return;
        };
        let mut block = None;
        let scope = match on.kind() {
            Kind::Const => on.name().and_then(|name| look_up(node, name)),
            Kind::SelfRef => parent_module_name(node).or_else(|| {
                block = anonymous_module(node);
                block.map(|block| qualified(parent_module_name(block), None, "Object"))
            }),
            _ => None,
        };
        if let Some(scope) = scope {
            self.found(node, &format!("{scope}.{name}"), block, cx);
        }
    }

    fn found_instance_method<'a>(&self, node: Node<'a>, name: &str, cx: &mut Cx<'a>) {
        if let Some((name, block)) = instance_method(node, name) {
            self.found(node, &name, block, cx);
        }
    }

    /// `block` is the one that has the method, if it makes a module without a name.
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

/// What is defined after `undef` isn't a duplicate.
fn removed<'a, 'n>(node: Node<'a>, names: impl Iterator<Item = &'n str>, cx: &mut Cx<'a>) {
    for name in names {
        if let Some((name, block)) = instance_method(node, name) {
            let key = key(node, &name, block);
            cx.state::<Definitions>().0.remove(&key);
        }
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
    let mut scope = scope.to_owned();
    if let Some(open) = scope.find(OPEN) {
        let inside = open + OPEN.len();
        let before = scope[..open].strip_suffix("::");
        let repeated = before.and_then(|before| {
            let mut starts = before.char_indices().map(|(at, _)| at);
            let repeats = |&at: &usize| {
                let rest = scope[inside..].strip_prefix(&before[at..]);
                rest.is_some_and(|rest| rest.starts_with('>'))
            };
            starts.find(repeats).map(|at| &before[at..])
        });
        if let Some(name) = repeated {
            let end = inside + name.len() + 1;
            scope.replace_range(open - 2..end, ".");
        } else if let Some(close) = scope.rfind('>').filter(|&close| close >= inside) {
            let name = scope[inside..close].to_owned();
            let after = &scope[close + 1..];
            let end = scope.len() - after.strip_prefix("::").unwrap_or(after).len();
            scope.replace_range(open..end, &format!("{name}."));
        }
    }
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
