//! Finds the cops in Ruby files, and what makes up each one's class.

use super::facts::is_inherited;
use super::ir::{Place, Refusal};
use crate::tree::{Ast, Kind, Node, RubyVersion};
use std::sync::Arc;

/// Mixins of RuboCop that add methods and nothing else. Calling one that we
/// don't have makes a refusal of its own.
const HARMLESS_MIXINS: [&str; 3] = ["IgnoredNode", "RangeHelp", "Alignment"];

pub(super) struct File {
    pub(super) path: Arc<str>,
    pub(super) ast: Ast,
}

/// Everything that was given to read.
#[derive(Default)]
pub(super) struct Library {
    pub(super) files: Vec<File>,
    /// Files that don't parse, and why.
    pub(super) broken: Vec<Refusal>,
}

/// The body of a `class` or `module`, and where it is.
#[derive(Clone)]
pub(super) struct Module<'l> {
    /// `RuboCop::Cop::Style::Foo`
    pub(super) path: String,
    pub(super) node: Node<'l>,
    pub(super) file: u16,
    /// What `Module.nesting` is inside, innermost first.
    pub(super) nesting: Vec<String>,
}

/// What a cop's class says, by what it is about. `Err` is what we can't judge.
#[derive(Default)]
pub(super) struct Parts<'l> {
    pub(super) corrects: bool,
    /// Methods and matchers, by name.
    pub(super) members: Vec<Member<'l>>,
}

pub(super) struct Member<'l> {
    pub(super) name: String,
    pub(super) kind: MemberKind<'l>,
    pub(super) is_public: bool,
    pub(super) at: Place,
}

#[derive(Clone, Copy)]
pub(super) enum MemberKind<'l> {
    Method(Node<'l>),
    /// Its pattern, and whether it searches.
    Matcher(Node<'l>, bool),
}

impl Library {
    pub(super) fn read(files: &[(&str, &str)]) -> Self {
        let mut library = Self::default();
        for (path, code) in files {
            match Ast::of(path, (*code).to_owned(), RubyVersion(3, 4)) {
                Ok(ast) => library.files.push(File {
                    path: (*path).into(),
                    ast,
                }),
                Err(_) => library.broken.push(Refusal {
                    path: (*path).into(),
                    line: 1,
                    what: "a syntax error".into(),
                }),
            }
        }
        library
    }

    /// Every class and module, in the order they are written.
    pub(super) fn modules(&self) -> Vec<Module<'_>> {
        let mut modules = Vec::new();
        for (file, of) in self.files.iter().enumerate() {
            if let Some(root) = of.ast.root() {
                collect(root, file as u16, &[], &mut modules);
            }
        }
        modules
    }

    pub(super) fn place(&self, file: u16, node: Node<'_>) -> Place {
        Place {
            file,
            line: node.first_line(),
        }
    }
}

fn collect<'l>(node: Node<'l>, file: u16, nesting: &[String], into: &mut Vec<Module<'l>>) {
    if !matches!(node.kind(), Kind::Class | Kind::Module) {
        for child in node.children() {
            collect(child, file, nesting, into);
        }
        return;
    }
    let name = node.identifier().and_then(Node::const_name);
    let Some(name) = name else { return };
    let path = match (nesting.first(), name.strip_prefix("::")) {
        (_, Some(top)) => top.to_owned(),
        (Some(outer), None) => format!("{outer}::{name}"),
        (None, None) => name,
    };
    let mut nesting = nesting.to_vec();
    nesting.insert(0, path.clone());
    if let Some(body) = node.body() {
        collect(body, file, &nesting, into);
    }
    into.push(Module {
        path,
        node,
        file,
        nesting,
    });
}

/// `Badge.for`: `RuboCop::Cop::Style::Foo` is `Style/Foo`.
pub(super) fn cop_name(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split("::").collect();
    Some(match parts.len() {
        0 | 1 => return None,
        2 | 3 => parts[parts.len() - 2..].join("/"),
        _ => parts[2..].join("/"),
    })
}

/// Whether a class with this superclass is a cop, as far as its name tells.
pub(super) fn is_cop(module: &Module<'_>) -> bool {
    let parent = module.node.parent_class().and_then(Node::const_name);
    module.node.kind() == Kind::Class
        && parent.is_some_and(|parent| parent.ends_with("Base") || parent.ends_with("Cop"))
}

/// Statements of a body, one by one.
pub(super) fn statements(body: Option<Node<'_>>) -> Vec<Node<'_>> {
    match body {
        Some(body) if body.kind() == Kind::Begin => body.children().collect(),
        Some(body) => vec![body],
        None => Vec::new(),
    }
}

/// Reads a cop's class, and adds all that can't be read to `refusals`.
pub(super) fn parts<'l>(
    library: &'l Library,
    modules: &[Module<'l>],
    cop: &Module<'l>,
    refusals: &mut Vec<Refusal>,
) -> Parts<'l> {
    let mut reader = Reader {
        library,
        file: cop.file,
        refusals,
        parts: Parts::default(),
    };
    let same = modules.iter().filter(|module| module.path == cop.path);
    if same.count() > 1 {
        reader.refuse(cop.node, "a class that is opened more than once");
    }
    let parent = cop.node.parent_class();
    let name = parent.and_then(Node::const_name).unwrap_or_default();
    let is_base = match name.trim_start_matches("::") {
        "RuboCop::Cop::Base" => true,
        "Cop::Base" => cop.nesting.iter().any(|outer| outer == "RuboCop"),
        "Base" => {
            // The nearest `Base` is RuboCop's own, unless a file has another.
            let inner = cop.nesting.iter().map(|outer| format!("{outer}::Base"));
            let inner: Vec<String> = inner.collect();
            inner.iter().any(|path| path == "RuboCop::Cop::Base")
                && !modules.iter().any(|module| inner.contains(&module.path))
        }
        _ => false,
    };
    if !is_base {
        reader.refuse(
            parent.unwrap_or(cop.node),
            format!("the superclass `{name}`"),
        );
    }
    reader.body(cop.node.body());
    reader.parts
}

struct Reader<'x, 'l> {
    library: &'l Library,
    file: u16,
    refusals: &'x mut Vec<Refusal>,
    parts: Parts<'l>,
}

impl<'l> Reader<'_, 'l> {
    fn refuse(&mut self, node: Node<'_>, what: impl Into<String>) {
        self.refusals.push(Refusal {
            path: self.library.files[usize::from(self.file)].path.clone(),
            line: node.first_line(),
            what: what.into(),
        });
    }

    fn body(&mut self, body: Option<Node<'l>>) {
        let mut is_public = true;
        for node in statements(body) {
            match node.kind() {
                Kind::Send => self.class_call(node, &mut is_public),
                Kind::Def => self.method(node, is_public),
                Kind::Alias => {
                    let names = node.children().map(Node::name);
                    if let [Some(new), Some(old)] = names.collect::<Vec<_>>()[..] {
                        self.alias(node, new, old);
                    }
                }
                Kind::Defs if node.is_method("autocorrect_incompatible_with") => {}
                Kind::Defs => {
                    let name = node.method_name().unwrap_or_default();
                    self.refuse(node, format!("the class method `{name}`"));
                }
                // Constants are looked up when something uses them.
                Kind::Casgn | Kind::Str | Kind::Class | Kind::Module => {}
                kind => self.refuse(node, format!("`{}` in the class body", kind.name())),
            }
        }
    }

    fn class_call(&mut self, node: Node<'l>, is_public: &mut bool) {
        let name = node.method_name().unwrap_or_default();
        if node.receiver().is_some() {
            return self.refuse(node, format!("`{name}` in the class body"));
        }
        let args: Vec<Node<'l>> = node.arguments().collect();
        match (name, &args[..]) {
            ("extend", modules) => {
                for module in modules {
                    match module.const_name().as_deref().map(own_name) {
                        Some("AutoCorrector") => self.parts.corrects = true,
                        // Nothing that a class method could change.
                        Some("AST::NodePattern::Macros" | "NodePattern::Macros" | "Util") => {}
                        _ => self.refuse(node, format!("`extend {}`", module.source())),
                    }
                }
            }
            ("include", modules) => {
                for module in modules {
                    let name = module.const_name();
                    if !name.is_some_and(|name| HARMLESS_MIXINS.contains(&own_name(&name))) {
                        self.refuse(node, format!("`include {}`", module.source()));
                    }
                }
            }
            ("def_node_matcher" | "def_node_search", [name, pattern]) => {
                let Some(name) = literal_name(*name) else {
                    return self.refuse(node, "a matcher whose name is worked out");
                };
                let kind = MemberKind::Matcher(*pattern, node.is_method("def_node_search"));
                self.add(node, name, kind, *is_public);
            }
            ("def_node_matcher" | "def_node_search", _) => {
                self.refuse(node, "a matcher with default values");
            }
            ("private" | "protected", []) => *is_public = false,
            ("public", []) => *is_public = true,
            ("private" | "protected", [method]) if method.kind() == Kind::Def => {
                self.method(*method, false);
            }
            ("private" | "protected" | "public", names) => {
                for arg in names {
                    let name = literal_name(*arg);
                    let members = &mut self.parts.members;
                    let member = members
                        .iter_mut()
                        .find(|member| Some(&*member.name) == name);
                    match member {
                        Some(member) => member.is_public = node.is_method("public"),
                        None => self.refuse(node, format!("`{}`", node.source())),
                    }
                }
            }
            ("private_constant", _) => {}
            ("alias_method", [new, old]) => match (literal_name(*new), literal_name(*old)) {
                (Some(new), Some(old)) => self.alias(node, new, old),
                _ => self.refuse(node, "`alias_method` of a name that is worked out"),
            },
            _ => self.refuse(node, format!("`{name}` in the class body")),
        }
    }

    fn method(&mut self, node: Node<'l>, is_public: bool) {
        let name = node.method_name().unwrap_or_default();
        self.add(node, name, MemberKind::Method(node), is_public);
    }

    fn alias(&mut self, node: Node<'l>, new: &str, old: &str) {
        let members = &self.parts.members;
        let known = members.iter().find(|member| member.name == old);
        match known.map(|member| (member.kind, member.is_public)) {
            Some((kind, is_public)) => self.add(node, new, kind, is_public),
            None => self.refuse(node, format!("an alias of `{old}`")),
        }
    }

    fn add(&mut self, node: Node<'l>, name: &str, kind: MemberKind<'l>, is_public: bool) {
        const OURS: [&str; 3] = ["message", "on_new_investigation", "on_investigation_end"];
        if is_inherited(name) && !OURS.contains(&name) {
            return self.refuse(
                node,
                format!("`{name}`, which changes how RuboCop runs the cop"),
            );
        }
        if self.parts.members.iter().any(|member| member.name == name) {
            return self.refuse(node, format!("`{name}` defined twice"));
        }
        // A search has a method of another name behind it, and so on, which
        // nobody calls by accident.
        self.parts.members.push(Member {
            name: name.to_owned(),
            kind,
            is_public,
            at: self.library.place(self.file, node),
        });
    }
}

fn own_name(path: &str) -> &str {
    let path = path.trim_start_matches("::");
    let path = path.strip_prefix("RuboCop::").unwrap_or(path);
    path.strip_prefix("Cop::").unwrap_or(path)
}

fn literal_name<'l>(node: Node<'l>) -> Option<&'l str> {
    match node.kind() {
        Kind::Sym => node.name(),
        Kind::Str => node.str_value(),
        _ => None,
    }
}
