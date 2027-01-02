//! Finds the cops in Ruby files, and what makes up each one's class.

use super::facts::{Owned, is_class_method, is_inherited, owned};
use super::ir::{Place, Refusal, Requirement};
use super::loaded::Lacks;
use super::value::Const;
use crate::cop::{CopMeta, Severity};
use crate::tree::{Ast, Kind, Node, RubyVersion};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Mixins of RuboCop that add methods and nothing else. Without their source,
/// calling one that we don't have makes a refusal of its own.
pub(super) const HARMLESS_MIXINS: [&str; 3] = ["IgnoredNode", "RangeHelp", "Alignment"];
const BASE: &str = "RuboCop::Cop::Base";
/// What rubocop-rails has for `minimum_target_rails_version`.
const RAILS_MIXIN: &str = "RuboCop::Cop::TargetRailsVersion";
const RAILS: &str = "railties";
/// Every cop has these, after all else.
const UTIL: &str = "RuboCop::Cop::Util";

pub(super) struct File {
    pub(super) path: Arc<str>,
    pub(super) ast: Ast,
}

/// Everything that was given to read.
#[derive(Default)]
pub(super) struct Library {
    pub(super) files: Vec<File>,
    /// How many of them, from the first, are the project's cops. The rest is
    /// code that these use.
    pub(super) cops: usize,
    /// Files that don't parse, and why.
    pub(super) broken: Vec<Refusal>,
    /// Every method's name that any of the code may define, and whether someone asked.
    defined: FxHashMap<String, AtomicBool>,
    /// Attributes that are only ever set to one and the same part of the config,
    /// so that it doesn't matter which cop does it.
    set_by_config: FxHashSet<String>,
    /// RuboCop's own cops are read, and not what a project adds.
    pub(super) is_rubocop: bool,
    pub(super) lacks: Lacks,
    /// How many of the files are RuboCop's own, and the modules in them that other
    /// code has put its own in place of.
    pub(super) core: usize,
    pub(super) replaced: FxHashSet<String>,
    /// What Ruby says that these constants hold, by path.
    pub(super) constants: FxHashMap<String, Const>,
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

/// All of them, in the order they are written.
pub(super) struct Modules<'l> {
    all: Vec<Module<'l>>,
    by_path: FxHashMap<String, Vec<usize>>,
    /// The constants that each sets to a value, and the value if it is set once.
    constants: Vec<FxHashMap<&'l str, Option<Node<'l>>>>,
    /// By file, whether something was found in it.
    used: Vec<AtomicBool>,
}

impl<'l> std::ops::Index<usize> for Modules<'l> {
    type Output = Module<'l>;

    fn index(&self, module: usize) -> &Module<'l> {
        &self.all[module]
    }
}

/// What reading some cops took of all the code. With just that, they are read the
/// same way: what was found is there, and what wasn't is still missing.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Needed {
    pub(crate) cops: BTreeSet<String>,
    /// In the order of all files.
    pub(crate) files: Vec<String>,
    /// What only all of the code can tell: of the names that were asked for, those that some
    /// method has.
    pub(crate) defined: Vec<String>,
    /// See `Library::set_by_config`.
    pub(crate) set_by_config: Vec<String>,
}

impl<'l> Modules<'l> {
    /// What a constant is set to in this one: `None` within if it can't be read.
    pub(super) fn constant(&self, module: usize, name: &str) -> Option<Option<Node<'l>>> {
        let found = self.constants[module].get(name).copied();
        found.inspect(|_| self.uses(module))
    }

    /// Everywhere that this one is opened.
    pub(super) fn named(&self, path: &str) -> &[usize] {
        let found = self.by_path.get(path).map_or(&[][..], Vec::as_slice);
        found.iter().for_each(|module| self.uses(*module));
        found
    }

    /// The same, to look for something in one after the other. As each cop opens the
    /// module of its department, this doesn't use them all: two show that there are
    /// several, and whoever finds something in one says so with `uses`.
    pub(super) fn opened(&self, path: &str) -> &[usize] {
        let found = self.by_path.get(path).map_or(&[][..], Vec::as_slice);
        found.iter().take(2).for_each(|module| self.uses(*module));
        found
    }

    pub(super) fn uses(&self, module: usize) {
        self.used[usize::from(self.all[module].file)].store(true, Ordering::Relaxed);
    }

    /// All of them. Whoever takes one from here for a cop says so with `uses`.
    fn iter(&self) -> std::slice::Iter<'_, Module<'l>> {
        self.all.iter()
    }
}

/// What a name leads to.
pub(super) enum Named {
    /// The place of a module that we have the source of.
    Here(usize),
    /// Something of RuboCop's that we only know the name of.
    Rubocop(String),
    /// More than one file opens it, or one does so several times. See `Modules::opened`.
    Several(Vec<usize>),
    Unknown,
}

/// What a cop's class says and inherits.
#[derive(Default)]
pub(super) struct Parts<'l> {
    pub(super) corrects: bool,
    /// Whether it joins RuboCop's `VariableForce`.
    pub(super) joins_variables: bool,
    /// Which versions of Ruby the cop is for.
    pub(super) meta: CopMeta,
    pub(super) requirements: Vec<Requirement>,
    /// The class, its mixins and superclasses, in the order that Ruby asks them.
    pub(super) chain: Vec<usize>,
    /// Methods and matchers, in the same order. The first of a name counts.
    pub(super) members: Vec<Member<'l>>,
}

pub(super) struct Member<'l> {
    pub(super) name: String,
    pub(super) kind: MemberKind<'l>,
    pub(super) is_public: bool,
    pub(super) at: Place,
    /// The module it is written in.
    pub(super) home: usize,
}

#[derive(Clone)]
pub(super) enum MemberKind<'l> {
    Method(Node<'l>),
    /// Its pattern, and whether it searches.
    Matcher(Node<'l>, bool),
    /// An instance variable.
    Reader(String),
    Writer(String),
    /// Of `exclude_limit`, for this option.
    Limit(String),
    /// The method of the same name of what this instance variable or method has.
    Delegate(String),
    /// Another name of one that the class inherits.
    Alias(String),
    /// Something defines it that we don't understand.
    Unknown(String),
}

impl Library {
    pub(super) fn read(cops: &[(&str, &str)], others: &[(&str, &str)]) -> Self {
        let mut library = Self::default();
        let files: Vec<_> = cops.iter().chain(others).collect();
        let trees = super::each(&files, |(path, code)| {
            Ast::of(path, (*code).to_owned(), RubyVersion(3, 4))
        });
        for (n, ((path, _), tree)) in files.into_iter().zip(trees).enumerate() {
            match tree {
                Ok(Ok(ast)) => {
                    library.cops += usize::from(n < cops.len());
                    library.files.push(File {
                        path: (*path).into(),
                        ast,
                    });
                }
                Ok(Err(_)) => library.broken.push(Refusal {
                    path: (*path).into(),
                    line: 1,
                    what: "a syntax error".into(),
                }),
                Err(panic) => library.broken.push(Refusal {
                    path: (*path).into(),
                    line: 1,
                    what: panic.to_string(),
                }),
            }
        }
        let mut defined = Vec::new();
        let mut setters: FxHashMap<&str, Vec<Option<Node<'_>>>> = FxHashMap::default();
        for file in &library.files {
            let all = file.ast.root().into_iter().flat_map(Node::each_node);
            for node in all {
                if let Some(name) = node.method_name().and_then(|name| name.strip_suffix('='))
                    && node.kind().is_call()
                {
                    setters.entry(name).or_default().push(node.first_argument());
                }
                let names: Vec<&str> = match node.kind() {
                    Kind::Def => node.method_name().into_iter().collect(),
                    Kind::Alias => node
                        .first_child()
                        .and_then(Node::name)
                        .into_iter()
                        .collect(),
                    Kind::Send if node.is_method("alias_method") || is_definer(node) => {
                        node.arguments().filter_map(literal_name).collect()
                    }
                    _ => Vec::new(),
                };
                if node.is_method("attr_accessor") || node.is_method("attr_writer") {
                    let writers = names.iter().map(|name| format!("{name}="));
                    defined.extend(writers);
                }
                defined.extend(names.into_iter().map(str::to_owned));
            }
        }
        let by_config = setters.into_iter().filter(|(_, values)| {
            let [Some(first), rest @ ..] = &values[..] else {
                return false;
            };
            let is_same = |value: &Option<Node<'_>>| value.is_some_and(|v| v.same_code(*first));
            is_part_of_config(*first) && rest.iter().all(is_same)
        });
        library.set_by_config = by_config.map(|(name, _)| name.to_owned()).collect();
        library.define(defined.into_iter());
        library
    }

    fn define(&mut self, names: impl Iterator<Item = String>) {
        self.defined
            .extend(names.map(|name| (name, AtomicBool::new(false))));
    }

    /// Whether any of the code may define a method of that name.
    pub(super) fn defines(&self, name: &str) -> bool {
        let known = self.defined.get(name);
        known.inspect(|asked| asked.store(true, Ordering::Relaxed));
        known.is_some()
    }

    /// Adds what all of the code says, if this is only what `needed` has of it.
    pub(super) fn complete(&mut self, needed: &Needed) {
        self.define(needed.defined.iter().cloned());
        self.set_by_config = needed.set_by_config.iter().cloned().collect();
    }

    /// What these cops, and all that were read before, have taken from here.
    pub(super) fn needed(&self, modules: &Modules<'_>, cops: &[&str]) -> Needed {
        let is_set = |flag: &AtomicBool| flag.load(Ordering::Relaxed);
        let files = self.files.iter().zip(&modules.used);
        let files = files.filter(|(_, used)| is_set(used));
        let asked = self.defined.iter().filter(|(_, asked)| is_set(asked));
        let mut needed = Needed {
            cops: cops.iter().map(ToString::to_string).collect(),
            files: files.map(|(file, _)| file.path.to_string()).collect(),
            defined: asked.map(|(name, _)| name.clone()).collect(),
            set_by_config: self.set_by_config.iter().cloned().collect(),
        };
        needed.defined.sort_unstable();
        needed.set_by_config.sort_unstable();
        needed
    }

    /// Every class and module, in the order they are written.
    pub(super) fn modules(&self) -> Modules<'_> {
        let mut modules = Vec::new();
        for (file, of) in self.files.iter().enumerate() {
            if let Some(root) = of.ast.root() {
                collect(root, file as u16, &[], &mut modules);
            }
        }
        modules.retain(|module: &Module<'_>| {
            usize::from(module.file) >= self.core || !self.replaced.contains(&module.path)
        });
        let mut by_path: FxHashMap<String, Vec<usize>> = FxHashMap::default();
        for (index, module) in modules.iter().enumerate() {
            match by_path.get_mut(&module.path) {
                Some(known) => known.push(index),
                None => drop(by_path.insert(module.path.clone(), vec![index])),
            }
        }
        let constants = modules.iter().map(|module| {
            let mut constants = FxHashMap::default();
            for node in statements(module.node.body()) {
                if node.kind() == Kind::Casgn
                    && node.namespace().is_none()
                    && let Some(name) = node.name()
                {
                    let known = constants.entry(name);
                    let value = known.and_modify(|value| *value = None);
                    value.or_insert(node.rhs());
                }
            }
            constants
        });
        Modules {
            constants: constants.collect(),
            used: self.files.iter().map(|_| AtomicBool::new(false)).collect(),
            all: modules,
            by_path,
        }
    }

    pub(super) fn place(&self, file: u16, node: Node<'_>) -> Place {
        Place {
            file,
            line: node.first_line(),
        }
    }

    pub(super) fn refusal(&self, at: Place, what: impl Into<String>) -> Refusal {
        Refusal {
            path: self.files[usize::from(at.file)].path.clone(),
            line: at.line,
            what: what.into(),
        }
    }

    fn is_cop_file(&self, file: u16) -> bool {
        usize::from(file) < self.cops
    }
}

/// A mixin's `included` that gives each class matchers and nothing else, with
/// its name for the class.
pub(super) fn included<'l>(hook: Node<'l>) -> Option<(&'l str, Vec<Node<'l>>)> {
    let mut params = hook.args()?.children();
    let (Some(param), None) = (params.next(), params.next()) else {
        return None;
    };
    let class = param.name().filter(|_| param.kind() == Kind::Arg)?;
    let matchers = statements(hook.body());
    let is_matcher = |node: &Node<'l>| {
        let receiver = node.receiver();
        let is_class = receiver.is_some_and(|r| r.kind() == Kind::Lvar && r.name() == Some(class));
        let mut args = node.arguments();
        is_class
            && (node.is_method("def_node_matcher") || node.is_method("def_node_search"))
            && args.next().is_some_and(|name| literal_name(name).is_some())
            && args.next().is_some()
            && args.next().is_none()
    };
    let is_plain = hook.is_method("included") && matchers.iter().all(is_matcher);
    is_plain.then_some((class, matchers))
}

fn is_definer(node: Node<'_>) -> bool {
    let name = node.method_name().unwrap_or_default();
    node.receiver().is_none()
        && (name.starts_with("attr_") || name.starts_with("def_node_") || name == "def_delegators")
}

fn collect<'l>(node: Node<'l>, file: u16, nesting: &[String], into: &mut Vec<Module<'l>>) {
    if !matches!(node.kind(), Kind::Class | Kind::Module) {
        for child in node.children() {
            collect(child, file, nesting, into);
        }
        return;
    }
    let name = node.identifier().and_then(constant_name);
    let Some(name) = name else { return };
    let path = match (nesting.first(), name.strip_prefix("::")) {
        (_, Some(top)) => top.to_owned(),
        // `class RuboCop::Foo` inside `module RuboCop` opens the outer one.
        (Some(outer), None) => match name.split_once("::") {
            Some((first, _)) if nesting.last().is_some_and(|last| last == first) => name,
            _ => format!("{outer}::{name}"),
        },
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

/// `Badge.for`: `RuboCop::Cop::Style::Foo` is `Style/Foo`, and a `Foo` outside
/// of any module is `Foo`.
pub(super) fn cop_name(path: &str) -> String {
    let parts: Vec<&str> = path.split("::").collect();
    let skipped = match parts.len() {
        0..4 => parts.len().saturating_sub(2),
        _ => 2,
    };
    parts[skipped..].join("/")
}

/// What `Base` has for the cop's department. This changed with RuboCop 1.91, so
/// its own code is asked, where we have it.
pub(super) fn default_severity(modules: &Modules<'_>, cop: &str) -> Option<Severity> {
    let name = cop_name(cop);
    let (department, _) = name.rsplit_once('/').unwrap_or_default();
    let base = modules.named(BASE).first().map(|base| &modules[*base]);
    let Some(base) = base else {
        return match department {
            "Lint" | "Security" => Some(Severity::Warning),
            "Metrics" => Some(Severity::Refactor),
            _ => Some(Severity::Convention),
        };
    };
    let table = statements(base.node.body())
        .into_iter()
        .find(|node| node.kind() == Kind::Casgn && node.name() == Some("DEPARTMENT_SEVERITIES"));
    let table = table.into_iter().flat_map(Node::each_node);
    let pairs = table.filter(|node| node.kind() == Kind::Pair);
    let listed: Vec<_> = pairs
        .filter_map(|pair| {
            let severity = pair.pair_value().and_then(Node::name)?;
            Some((pair.key()?.name()?, Severity::from_name(severity)?))
        })
        .collect();
    let listed = match listed.is_empty() {
        true => vec![("Lint", Severity::Warning)],
        false => listed,
    };
    let own = listed.iter().find(|(name, _)| *name == department);
    Some(own.map_or(Severity::Convention, |(_, severity)| *severity))
}

/// The module of this very path, if one file opens it.
pub(super) fn at_path(modules: &Modules<'_>, path: &str) -> Named {
    match modules.opened(path) {
        [index] => Named::Here(*index),
        [] if owned(path).is_some() => Named::Rubocop(path.to_owned()),
        [] => Named::Unknown,
        several => Named::Several(several.to_vec()),
    }
}

/// What a class or module's name means inside some others.
pub(super) fn resolve(modules: &Modules<'_>, nesting: &[String], name: &str) -> Named {
    if let Some(name) = name.strip_prefix("::") {
        return at_path(modules, name);
    }
    for outer in nesting {
        match at_path(modules, &format!("{outer}::{name}")) {
            Named::Unknown => {}
            found => return found,
        }
    }
    at_path(modules, name)
}

fn parent(modules: &Modules<'_>, class: &Module<'_>) -> Option<Named> {
    let name = constant_name(class.node.parent_class()?)?;
    // The superclass is looked up before the class is open.
    Some(resolve(modules, &class.nesting[1..], &name))
}

/// The cops that the project's files define or change, by their place.
pub(super) fn cops(library: &Library, modules: &Modules<'_>) -> Vec<usize> {
    let is_cop = |module: &Module<'_>| {
        let mut class = module;
        for _ in 0..20 {
            if class.path == BASE || owned(&class.path) == Some(Owned::Cop) {
                return true;
            }
            let name = class.node.parent_class().and_then(constant_name);
            let Some(name) = name else { return false };
            match parent(modules, class) {
                Some(Named::Here(index)) => class = &modules[index],
                Some(Named::Rubocop(path)) => {
                    return path == BASE || owned(&path) == Some(Owned::Cop);
                }
                // By its name, for a class we don't have.
                _ => return sounds_like_a_cop(&name) || has_hooks(module),
            }
        }
        false
    };
    let is_abstract = |module: &Module<'_>| {
        let calls = statements(module.node.body()).into_iter();
        calls
            .into_iter()
            .any(|node| node.is_command("exclude_from_registry"))
    };
    let all = modules.iter().enumerate().filter(|(_, module)| {
        library.is_cop_file(module.file) && module.node.kind() == Kind::Class
    });
    let mut found = Vec::new();
    let mut seen = FxHashSet::default();
    for (index, module) in all {
        let same = modules.named(&module.path);
        let mut same = same.iter().map(|other| &modules[*other]);
        let is_new = seen.insert(&*module.path);
        let is_base = module.path == BASE;
        let is_wanted = is_new && !is_base && same.any(is_cop) && !is_abstract(module);
        match is_wanted {
            true => found.push(index),
            // Another file may open it again, and not be abstract.
            false => drop(seen.remove(&*module.path)),
        }
    }
    found
}

fn sounds_like_a_cop(class: &str) -> bool {
    class.ends_with("Base") || class.ends_with("Cop")
}

/// Whether a class has a method that RuboCop would call.
fn has_hooks(class: &Module<'_>) -> bool {
    statements(class.node.body()).into_iter().any(|node| {
        let name = match node.kind() {
            Kind::Def => node.method_name().unwrap_or_default(),
            _ => "",
        };
        name.starts_with("on_") || name.starts_with("after_")
    })
}

/// Where the project's files make a cop in a way that leaves its name unknown to
/// us. Leaving it out would be silent.
pub(super) fn unnamed_cops(library: &Library) -> Vec<Refusal> {
    let files = (0..).zip(&library.files);
    let files = files.filter(|(file, _)| library.is_cop_file(*file));
    let nodes = files.flat_map(|(file, read)| {
        let all = read.ast.root().into_iter().flat_map(Node::each_node);
        all.map(move |node| (file, node))
    });
    let made = nodes.filter(|(_, node)| {
        let parent = node.first_argument().and_then(constant_name);
        node.is_method("new")
            && node.receiver().and_then(constant_name).as_deref() == Some("Class")
            && parent.is_some_and(|parent| sounds_like_a_cop(&parent))
    });
    made.map(|(file, node)| {
        let what = format!("a cop made with `{}`", node.source());
        library.refusal(library.place(file, node), what)
    })
    .collect()
}

/// Where the project's files open something of RuboCop's that isn't a cop, so
/// that what we know of RuboCop may not hold.
pub(super) fn changes_rubocop(library: &Library, modules: &Modules<'_>) -> Vec<Refusal> {
    let ours = modules.iter().filter(|module| {
        !library.is_rubocop
            && library.is_cop_file(module.file)
            && owned(&module.path) == Some(Owned::Module)
    });
    ours.map(|module| {
        let what = format!("`{}`, which is RuboCop's own, is opened again", module.path);
        library.refusal(library.place(module.file, module.node), what)
    })
    .collect()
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
    modules: &Modules<'l>,
    cop: usize,
    refusals: &mut Vec<Refusal>,
) -> Parts<'l> {
    let mut reader = Reader::new(library, modules, cop, refusals);
    let node = modules[cop].node;
    let path = &modules[cop].path;
    if owned(path).is_some() && !library.is_rubocop {
        reader.refuse(
            node,
            format!("`{path}` is RuboCop's own cop, and this only changes parts of it"),
        );
    } else if let Named::Several(_) = at_path(modules, path) {
        reader.refuse(node, "a class that is opened more than once");
    }
    let mut parts = reader.class(cop);
    if let Named::Here(util) = at_path(modules, UTIL) {
        // What can't be read in there matters only to those who use it.
        let known = reader.refusals.len();
        let (_, members) = reader.module(util);
        reader.refusals.truncate(known);
        parts.chain.push(util);
        parts.members.extend(members);
    }
    resolve_aliases(&mut parts.members);
    parts
}

/// `def self.joining_forces = VariableForce`
fn joins_variables(node: Node<'_>) -> bool {
    let force = node.body().and_then(constant_name);
    node.is_method("joining_forces")
        && force.is_some_and(|name| {
            matches!(
                name.trim_start_matches("::"),
                "VariableForce" | "RuboCop::Cop::VariableForce"
            )
        })
}

/// Finds what an alias in a class is of, when that is something it inherits.
fn resolve_aliases(members: &mut [Member<'_>]) {
    for index in 0..members.len() {
        let (found, rest) = members.split_at_mut(index + 1);
        let alias = &mut found[index];
        let MemberKind::Alias(old) = &alias.kind else {
            continue;
        };
        let mut above = rest.iter().filter(|member| member.home != alias.home);
        match above.find(|member| member.name == *old) {
            None => {}
            // In it, `super` has the other name.
            Some(member) if !has_super(&member.kind) => {
                alias.kind = member.kind.clone();
                (alias.home, alias.at) = (member.home, member.at);
            }
            _ => alias.kind = MemberKind::Unknown(format!("an alias of `{old}`")),
        }
    }
}

fn has_super(kind: &MemberKind<'_>) -> bool {
    let MemberKind::Method(node) = kind else {
        return false;
    };
    node.each_node()
        .any(|node| matches!(node.kind(), Kind::Super | Kind::Zsuper))
}

/// Reads a class that isn't a cop.
///
/// # Errors
/// For the first thing in it that can't be read.
pub(super) fn plain_class<'l>(
    library: &'l Library,
    modules: &Modules<'l>,
    class: usize,
) -> Result<Parts<'l>, Refusal> {
    let mut refusals = Vec::new();
    let mut reader = Reader::new(library, modules, class, &mut refusals);
    reader.is_plain = true;
    let mut parts = reader.class(class);
    resolve_aliases(&mut parts.members);
    match refusals.into_iter().next() {
        Some(refusal) => Err(refusal),
        None => Ok(parts),
    }
}

/// rubocop-ast's classes of nodes.
#[derive(Default)]
pub(super) struct NodeClasses<'l> {
    /// By the type of node.
    pub(super) of: Vec<Option<usize>>,
    pub(super) parts: Vec<Arc<Parts<'l>>>,
}

impl<'l> NodeClasses<'l> {
    /// What can't be read in them matters only to those who use it: `asked_type`
    /// and the like know what rubocop-ast makes in loops.
    pub(super) fn read(library: &'l Library, modules: &Modules<'l>) -> Self {
        const SCOPE: &str = "RuboCop::AST";
        let mut classes = Self::default();
        let is_map =
            |node: &Node<'_>| node.kind() == Kind::Casgn && node.name() == Some("NODE_MAP");
        let all = modules.iter().enumerate();
        let mut all = all.filter(|(_, module)| module.path.starts_with(SCOPE));
        let map = all.find_map(|(index, module)| {
            let map = statements(module.node.body()).into_iter().find(is_map)?;
            Some((index, map))
        });
        let Some((home, map)) = map else {
            return classes;
        };
        modules.uses(home);
        let pairs: Vec<Node<'l>> = map
            .each_node()
            .filter(|node| node.kind() == Kind::Pair)
            .collect();
        let class_of = |kind: &Kind| {
            let name = kind.name();
            let pair = pairs
                .iter()
                .find(|pair| pair.key().and_then(Node::name) == Some(name));
            let class = pair
                .and_then(|pair| pair.pair_value())
                .and_then(constant_name);
            format!("{SCOPE}::{}", class.as_deref().unwrap_or("Node"))
        };
        let mut known: Vec<String> = Vec::new();
        for kind in Kind::ALL {
            let path = class_of(kind);
            let index = known.iter().position(|known| *known == path).or_else(|| {
                let Named::Here(class) = at_path(modules, &path) else {
                    return None;
                };
                let mut refusals = Vec::new();
                let mut reader = Reader::new(library, modules, class, &mut refusals);
                reader.is_plain = true;
                let mut parts = reader.class(class);
                resolve_aliases(&mut parts.members);
                classes.parts.push(Arc::new(parts));
                known.push(path);
                Some(known.len() - 1)
            });
            classes.of.push(index);
        }
        classes
    }
}

/// The methods that a module itself has, as `Foo.bar`.
pub(super) fn singletons<'l>(
    library: &'l Library,
    modules: &Modules<'l>,
    module: usize,
) -> Vec<Member<'l>> {
    let Module { node, file, .. } = modules[module];
    let member = |node: Node<'l>, name: &str, kind: MemberKind<'l>| Member {
        name: name.to_owned(),
        kind,
        is_public: true,
        at: library.place(file, node),
        home: module,
    };
    let mut members = Vec::new();
    let mut all = false;
    for node in statements(node.body()) {
        match node.kind() {
            Kind::Defs if node.receiver().is_some_and(|r| r.kind() == Kind::SelfRef) => {
                let name = node.method_name().unwrap_or_default();
                members.push(member(node, name, MemberKind::Method(node)));
            }
            Kind::Send if node.is_command("module_function") && !node.has_arguments() => all = true,
            Kind::Send if node.is_command("module_function") => {
                for name in node.arguments().filter_map(literal_name) {
                    let mut all = statements(modules[module].node.body()).into_iter();
                    let method = all
                        .find(|node| node.kind() == Kind::Def && node.method_name() == Some(name));
                    members.extend(method.map(|node| member(node, name, MemberKind::Method(node))));
                }
            }
            Kind::Def if all => {
                let name = node.method_name().unwrap_or_default();
                members.push(member(node, name, MemberKind::Method(node)));
            }
            Kind::Sclass => {
                for node in statements(node.body()) {
                    let name = node.method_name().unwrap_or_default();
                    match (node.kind(), name) {
                        (Kind::Def, name) => {
                            members.push(member(node, name, MemberKind::Method(node)));
                        }
                        (Kind::Send, "attr_accessor") => {
                            for name in node.arguments().filter_map(literal_name) {
                                if !library.set_by_config.contains(name) {
                                    let what = "what other cops may have set";
                                    let kind = MemberKind::Unknown(what.into());
                                    members.push(member(node, name, kind));
                                    continue;
                                }
                                let global = format!("{}.{name}", modules[module].path);
                                let reader = MemberKind::Reader(global.clone());
                                members.push(member(node, name, reader));
                                let writer = MemberKind::Writer(global);
                                members.push(member(node, &format!("{name}="), writer));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    members
}

struct Reader<'x, 'l> {
    library: &'l Library,
    modules: &'x Modules<'l>,
    /// The module being read.
    home: usize,
    depth: usize,
    is_class: bool,
    /// The class isn't a cop's.
    is_plain: bool,
    refusals: &'x mut Vec<Refusal>,
    corrects: bool,
    joins_variables: bool,
    meta: CopMeta,
    requirements: Vec<Requirement>,
    members: Vec<Member<'l>>,
    /// Those included, in the order that Ruby asks them.
    mixins: Vec<usize>,
}

impl<'x, 'l> Reader<'x, 'l> {
    fn new(
        library: &'l Library,
        modules: &'x Modules<'l>,
        home: usize,
        refusals: &'x mut Vec<Refusal>,
    ) -> Self {
        Self {
            library,
            modules,
            home,
            depth: 0,
            is_class: true,
            is_plain: false,
            joins_variables: false,
            refusals,
            corrects: false,
            meta: CopMeta::default(),
            requirements: Vec::new(),
            members: Vec::new(),
            mixins: Vec::new(),
        }
    }

    fn refuse(&mut self, node: Node<'_>, what: impl Into<String>) {
        let at = self.library.place(self.modules[self.home].file, node);
        self.refusals.push(self.library.refusal(at, what));
    }

    /// A class with all that it inherits.
    fn class(&mut self, class: usize) -> Parts<'l> {
        self.home = class;
        let node = self.modules[class].node;
        self.depth += 1;
        let inherited = match parent(self.modules, &self.modules[class]) {
            _ if self.depth > 10 => {
                self.refuse(node, "a class that inherits from itself");
                Parts::default()
            }
            Some(Named::Here(index)) if self.modules[index].path == BASE => Parts::default(),
            Some(Named::Here(index)) => self.class(index),
            Some(Named::Rubocop(path)) if path == BASE => Parts::default(),
            // One that is opened again doesn't name it.
            _ if node.parent_class().is_none() && (self.is_plain || !self.refusals.is_empty()) => {
                Parts::default()
            }
            _ => {
                let parent = node.parent_class();
                let name = parent.and_then(constant_name).unwrap_or_default();
                self.refuse(parent.unwrap_or(node), format!("the superclass `{name}`"));
                Parts::default()
            }
        };
        self.depth -= 1;
        self.home = class;
        self.is_class = true;
        self.corrects = inherited.corrects;
        self.joins_variables = inherited.joins_variables;
        self.requirements.clone_from(&inherited.requirements);
        let (mixins, members) = self.module(class);
        let mut read = FxHashMap::default();
        let mut chain = vec![class];
        self.include(&mixins, &inherited.chain, &mut chain, &mut read);
        let mut parts = Parts {
            corrects: self.corrects,
            joins_variables: self.joins_variables,
            meta: std::mem::take(&mut self.meta),
            requirements: std::mem::take(&mut self.requirements),
            chain,
            members,
        };
        for module in &parts.chain[1..] {
            let members = read.remove(module).map(|(_, members)| members);
            parts.members.extend(members.unwrap_or_default());
        }
        parts.chain.extend(inherited.chain);
        parts.members.extend(inherited.members);
        parts
    }

    /// Ruby's `include` of each of `mixins`, whose last one came first. What the
    /// chain or the superclass has already stays where it is.
    fn include(
        &mut self,
        mixins: &[usize],
        above: &[usize],
        chain: &mut Vec<usize>,
        read: &mut FxHashMap<usize, (Vec<usize>, Vec<Member<'l>>)>,
    ) {
        for mixin in mixins.iter().rev().filter(|mixin| !above.contains(mixin)) {
            if !read.contains_key(mixin) {
                self.is_class = false;
                let (its, members) = self.module(*mixin);
                let mut own = vec![*mixin];
                read.insert(*mixin, (own.clone(), members));
                self.include(&its, above, &mut own, read);
                if let Some(known) = read.get_mut(mixin) {
                    known.0 = own;
                }
            }
            let mut at = 1;
            for module in &read[mixin].0 {
                match chain.iter().position(|known| known == module) {
                    Some(known) => at = known + 1,
                    None => {
                        chain.insert(at, *module);
                        at += 1;
                    }
                }
            }
        }
    }

    /// Reads one module's body, and returns what it includes and defines.
    fn module(&mut self, home: usize) -> (Vec<usize>, Vec<Member<'l>>) {
        self.home = home;
        self.body(self.modules[home].node.body());
        // By a file of rubocop-rspec's that isn't among those read.
        if self.modules[home].path == "RuboCop::AST::Node"
            && let Named::Here(added) = at_path(self.modules, "RuboCop::RSpec::Node")
        {
            self.mixins.push(added);
        }
        (
            std::mem::take(&mut self.mixins),
            std::mem::take(&mut self.members),
        )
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
                Kind::Defs
                    if !self.is_class
                        && let Some((_, matchers)) = included(node) =>
                {
                    for matcher in matchers {
                        let args: Vec<_> = matcher.arguments().collect();
                        if let [name, pattern] = args[..]
                            && let Some(name) = literal_name(name)
                        {
                            let search = matcher.is_method("def_node_search");
                            self.add(matcher, name, MemberKind::Matcher(pattern, search), true);
                        }
                    }
                }
                Kind::Defs if self.is_class && joins_variables(node) => {
                    self.joins_variables = true;
                }
                Kind::Defs => {
                    let name = node.method_name().unwrap_or_default();
                    let is_harmless = self.is_plain
                        || name == "autocorrect_incompatible_with"
                        || !is_class_method(name)
                        || name == "inherited" && enlists(node);
                    if !is_harmless {
                        self.refuse(node, format!("the class method `{name}`"));
                    }
                }
                Kind::Sclass => {
                    let is_harmless = |node: &Node<'l>| match node.kind() {
                        Kind::Def => !is_class_method(node.method_name().unwrap_or_default()),
                        Kind::Send => {
                            node.is_command("private") || node.is_command("attr_accessor")
                        }
                        _ => false,
                    };
                    let all = statements(node.body());
                    if self.is_plain {
                        continue;
                    }
                    if let Some(odd) = all.iter().find(|node| !is_harmless(node)) {
                        self.refuse(*odd, format!("`{}` in `class << self`", odd.kind().name()));
                    }
                }
                Kind::Block if let Some(matchers) = self.matchers_of_each(node) => {
                    for (at, name, pattern) in matchers {
                        self.add(at, name, MemberKind::Matcher(pattern, false), is_public);
                    }
                }
                // The module's own, which a cop's methods don't see.
                Kind::Ivasgn if !self.is_class => {}
                // Constants are looked up when something uses them.
                Kind::Casgn | Kind::Lvasgn | Kind::Str | Kind::Class | Kind::Module => {}
                kind => self.refuse(node, format!("`{}` in the class body", kind.name())),
            }
        }
    }

    /// Names and patterns, each with its place, of
    /// `HASH.each { |name, options| def_node_matcher name, options[:key] }`.
    fn matchers_of_each(&self, node: Node<'l>) -> Option<Vec<(Node<'l>, &'l str, Node<'l>)>> {
        let each = node
            .send_node()
            .filter(|call| call.is_method("each") && !call.has_arguments())?;
        let list = each.receiver().filter(|list| list.namespace().is_none())?;
        let list = self.modules.constant(
            self.home,
            list.name().filter(|_| list.kind() == Kind::Const)?,
        )??;
        let hash = match list.is_method("freeze") {
            true => list.receiver()?,
            false => list,
        };
        let body = node
            .body()
            .filter(|body| body.is_command("def_node_matcher"))?;
        let args: Vec<_> = body.arguments().collect();
        let params: Vec<_> = node.arguments().collect();
        let (&[name, options], &[first, second]) = (&args[..], &params[..]) else {
            return None;
        };
        let is_param = |used: Node<'l>, param: Node<'l>| {
            used.kind() == Kind::Lvar && param.kind() == Kind::Arg && used.name() == param.name()
        };
        let key = options.first_argument().filter(|_| options.is_method("[]"));
        let key = key.filter(|key| key.kind() == Kind::Sym)?.name()?;
        if hash.kind() != Kind::Hash
            || !is_param(name, first)
            || !is_param(options.receiver()?, second)
        {
            return None;
        }
        let of_pair = |pair: Node<'l>| {
            let name = pair.key().filter(|key| key.kind() == Kind::Sym)?.name()?;
            let options = pair
                .pair_value()
                .filter(|value| value.kind() == Kind::Hash)?;
            let mut found = options
                .pairs()
                .filter(|pair| pair.key().and_then(Node::name) == Some(key));
            let pattern = found
                .next()
                .filter(|_| found.next().is_none())?
                .pair_value()?;
            Some((pair, name, pattern))
        };
        hash.children().map(of_pair).collect()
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
                    self.extend(node, *module);
                }
            }
            ("include", modules) => {
                let mut found = Vec::new();
                for module in modules {
                    let name = constant_name(*module).unwrap_or_default();
                    let nesting = &self.modules[self.home].nesting;
                    match resolve(self.modules, nesting, &name) {
                        // It has an `==` of its own.
                        Named::Unknown if self.is_plain && name == "Comparable" => {
                            let kind = MemberKind::Unknown("`==` of `Comparable`".into());
                            self.add(node, "==", kind, true);
                        }
                        // Calling a method of it makes a refusal of its own.
                        _ if name == "PathUtil" && self.modules[self.home].path == UTIL => {}
                        Named::Here(index) if self.modules[index].path == "RuboCop::PathUtil" => {}
                        Named::Here(index) => found.push(index),
                        Named::Rubocop(path) if HARMLESS_MIXINS.contains(&own_name(&path)) => {}
                        _ => self.refuse(node, format!("`include {}`", module.source())),
                    }
                }
                self.mixins.splice(..0, found);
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
            ("private" | "protected" | "module_function", []) => *is_public = false,
            ("public", []) => *is_public = true,
            ("private" | "protected", [method]) if method.kind() == Kind::Def => {
                self.method(*method, false);
            }
            ("private" | "protected" | "public" | "module_function", names) => {
                for arg in names {
                    let name = literal_name(*arg);
                    let members = &mut self.members;
                    let member = members
                        .iter_mut()
                        .find(|member| Some(&*member.name) == name);
                    match member {
                        Some(member) => member.is_public = node.is_method("public"),
                        None => self.refuse(node, format!("`{}`", node.source())),
                    }
                }
            }
            ("private_constant" | "exclude_from_registry", _) => {}
            ("attr_reader" | "attr_writer" | "attr_accessor", names) => {
                for arg in names {
                    let Some(attr) = literal_name(*arg) else {
                        return self.refuse(node, format!("`{name}` of a name that is worked out"));
                    };
                    let ivar = format!("@{attr}");
                    if name != "attr_writer" {
                        self.add(node, attr, MemberKind::Reader(ivar.clone()), *is_public);
                    }
                    if name != "attr_reader" {
                        let writer = MemberKind::Writer(ivar);
                        self.add(node, &format!("{attr}="), writer, *is_public);
                    }
                }
            }
            ("exclude_limit", [option, rest @ ..]) => {
                let name = match rest {
                    [] => literal_name(*option).map(snake_case),
                    [names] => {
                        let pair = names.pairs().next();
                        let value = pair.and_then(Node::pair_value);
                        value.and_then(literal_name).map(str::to_owned)
                    }
                    _ => None,
                };
                let (Some(option), Some(name)) = (literal_name(*option), name) else {
                    return self.refuse(node, "an unusual `exclude_limit`");
                };
                let kind = MemberKind::Limit(option.to_owned());
                self.add(node, &format!("{name}="), kind, true);
            }
            ("requires_gem", [gem, versions @ ..]) => {
                let versions = versions.iter().map(|version| version.str_value());
                let versions = versions.map(|version| version.map(str::to_owned));
                match (gem.str_value(), versions.collect()) {
                    (Some(gem), Some(versions)) => self.require(gem, versions, false),
                    _ => self.refuse(node, format!("`{}`", node.source())),
                }
            }
            ("minimum_target_rails_version", [version]) => {
                let version = match version.kind() {
                    Kind::Str => version.str_value().map(str::to_owned),
                    Kind::Int | Kind::Float => Some(format!(">= {}", version.source())),
                    _ => None,
                };
                match version {
                    Some(version) => self.require(RAILS, vec![version], self.targets_rails()),
                    None => self.refuse(node, format!("`{}`", node.source())),
                }
            }
            ("minimum_target_ruby_version" | "maximum_target_ruby_version", [version])
                if self.is_class =>
            {
                let Some(version) = ruby_version(version.source()) else {
                    return self.refuse(node, format!("an unusual `{name}`"));
                };
                match name {
                    // Derived classes don't inherit it.
                    _ if self.depth > 0 => {}
                    "minimum_target_ruby_version" => self.meta.min_ruby = Some(version),
                    _ => self.meta.max_ruby = Some(version),
                }
            }
            // Forwardable's.
            ("def_delegators", [to, names @ ..]) => {
                for name in names.iter().filter_map(|name| literal_name(*name)) {
                    let kind = match literal_name(*to) {
                        Some(to) => MemberKind::Delegate(to.to_owned()),
                        None => MemberKind::Unknown(format!("`def_delegators {}`", to.source())),
                    };
                    self.add(node, name, kind, *is_public);
                }
            }
            ("alias_method", [new, old]) => match (literal_name(*new), literal_name(*old)) {
                (Some(new), Some(old)) => self.alias(node, new, old),
                _ => self.refuse(node, "`alias_method` of a name that is worked out"),
            },
            _ => self.refuse(node, format!("`{name}` in the class body")),
        }
    }

    fn require(&mut self, gem: &str, versions: Vec<String>, is_target: bool) {
        self.requirements.retain(|known| known.gem != gem);
        self.requirements.push(Requirement {
            gem: gem.to_owned(),
            versions,
            is_target,
        });
    }

    /// Whether this rubocop-rails goes by the version that the config targets.
    /// Some versions in between look at the lockfile alone.
    fn targets_rails(&self) -> bool {
        let Named::Here(index) = at_path(self.modules, RAILS_MIXIN) else {
            return true;
        };
        let code = self.modules[index].node.source();
        !code.contains("requires_gem(") || code.contains("target_satisfies_all_gem_version")
    }

    fn extend(&mut self, node: Node<'l>, module: Node<'l>) {
        let name = constant_name(module).unwrap_or_default();
        let found = resolve(self.modules, &self.modules[self.home].nesting, &name);
        let path = match &found {
            Named::Here(index) => &self.modules[*index].path,
            Named::Rubocop(path) => path,
            _ => &name,
        };
        match &**path {
            // A mixin that extends it says nothing of the cop.
            "RuboCop::Cop::AutoCorrector" => {
                self.corrects |= self.is_class;
                return;
            }
            RAILS_MIXIN if self.is_class && matches!(found, Named::Here(_)) => return,
            "RuboCop::ExcludeLimit" | "RuboCop::Cop::TargetRubyVersion" => return,
            // Nothing that a class method could change.
            "RuboCop::Cop::Util" | "RuboCop::AST::NodePattern::Macros" | "Forwardable" => return,
            // `RuboCop::NodePattern` is another name of it.
            path if matches!(
                own_name(path),
                "AST::NodePattern::Macros" | "NodePattern::Macros"
            ) =>
            {
                return;
            }
            _ => {}
        }
        if let Named::Here(index) = found {
            // Its methods are only for the class itself. Of these, RuboCop and Ruby
            // would notice those that it already has.
            let is_harmless = |node: Node<'l>| match node.kind() {
                Kind::Def => !is_class_method(node.method_name().unwrap_or_default()),
                Kind::Casgn => true,
                _ => node.is_command("private"),
            };
            let all = statements(self.modules[index].node.body());
            if all.into_iter().all(is_harmless) {
                return;
            }
        }
        self.refuse(node, format!("`extend {}`", module.source()));
    }

    fn method(&mut self, node: Node<'l>, is_public: bool) {
        let name = node.method_name().unwrap_or_default();
        self.add(node, name, MemberKind::Method(node), is_public);
    }

    /// Whether this is a method of `Util` that `Base` doesn't call, so that only
    /// the cop's own code notices another.
    fn is_only_util(&self, name: &str) -> bool {
        let (Named::Here(util), Named::Here(base)) =
            (at_path(self.modules, UTIL), at_path(self.modules, BASE))
        else {
            return false;
        };
        let names = |module: usize, kind: Kind| {
            let all = self.modules[module].node.each_node();
            all.filter(move |node| node.kind() == kind)
                .any(|node| node.method_name() == Some(name))
        };
        names(util, Kind::Def) && !names(base, Kind::Def) && !names(base, Kind::Send)
    }

    fn alias(&mut self, node: Node<'l>, new: &str, old: &str) {
        let known = self.members.iter().find(|member| member.name == old);
        match known.map(|member| (member.kind.clone(), member.is_public)) {
            Some((kind, is_public)) => self.add(node, new, kind, is_public),
            None => self.add(node, new, MemberKind::Alias(old.to_owned()), true),
        }
    }

    fn add(&mut self, node: Node<'l>, name: &str, kind: MemberKind<'l>, is_public: bool) {
        // The checksum is for RuboCop's cache of results, `offenses` only raises in
        // `Base`, and `heredoc_range` is for `--disable-uncorrectable`.
        const OURS: [&str; 6] = [
            "message",
            "offenses",
            "heredoc_range",
            "on_new_investigation",
            "on_investigation_end",
            "external_dependency_checksum",
        ];
        let is_util = self.modules[self.home].path == UTIL;
        if !self.is_plain
            && is_inherited(name)
            && !OURS.contains(&name)
            && !is_util
            && !self.is_only_util(name)
        {
            return self.refuse(
                node,
                format!("`{name}`, which changes how RuboCop runs the cop"),
            );
        }
        if self.members.iter().any(|member| member.name == name) {
            return self.refuse(node, format!("`{name}` defined twice"));
        }
        // A search has a method of another name behind it, and so on, which
        // nobody calls by accident.
        self.members.push(Member {
            name: name.to_owned(),
            kind,
            is_public,
            at: self.library.place(self.modules[self.home].file, node),
            home: self.home,
        });
    }
}

/// `3.1` is a number, and so has one digit after the point.
fn ruby_version(text: &str) -> Option<(u8, u8)> {
    let (major, minor) = text.split_once('.')?;
    let has_one = minor.len() == 1;
    has_one.then_some(())?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// As `ExcludeLimit` names a method after an option.
fn snake_case(option: &str) -> String {
    let mut name = String::new();
    for c in option.chars() {
        if c.is_ascii_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(c.to_ascii_lowercase());
    }
    name
}

/// Whether this `inherited` does what the one of RuboCop does, as in
/// `RuboCop::Cop::RSpec::Base`.
fn enlists(node: Node<'_>) -> bool {
    let body = statements(node.body());
    matches!(body[..], [call] if matches!(
        call.source(),
        "super" | "RuboCop::Cop::Base.inherited(subclass)"
    ))
}

/// `config["A"]["B"]`
fn is_part_of_config(node: Node<'_>) -> bool {
    node.is_method("[]")
        && node.arguments().all(|arg| arg.kind() == Kind::Str)
        && node
            .receiver()
            .is_some_and(|of| of.is_command("config") || is_part_of_config(of))
}

fn own_name(path: &str) -> &str {
    let path = path.trim_start_matches("::");
    let path = path.strip_prefix("RuboCop::").unwrap_or(path);
    path.strip_prefix("Cop::").unwrap_or(path)
}

/// The name as written, `::` in front included. `None` for `self::Foo` and for
/// what isn't a constant.
pub(super) fn constant_name(node: Node<'_>) -> Option<String> {
    if node.kind() != Kind::Const {
        return None;
    }
    let name = node.name()?;
    Some(match node.namespace() {
        None => name.to_owned(),
        Some(scope) if scope.kind() == Kind::Cbase => format!("::{name}"),
        Some(scope) => format!("{}::{name}", constant_name(scope)?),
    })
}

pub(super) fn literal_name<'l>(node: Node<'l>) -> Option<&'l str> {
    match node.kind() {
        Kind::Sym => node.name(),
        Kind::Str => node.str_value(),
        _ => None,
    }
}
