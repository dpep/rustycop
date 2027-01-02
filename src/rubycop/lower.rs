//! From a cop's syntax tree to what `run` can run. What it can't is an
//! `Escape` at that place, so that only the files that get there need Ruby.

use super::facts::{asked_type, is_rubocops_ivar, nodes_with, owned_in};
use super::ir::{
    AddOffense, Block, Call, Callee, Class, Expr, Given, Item, Matcher, Method as Compiled, Name,
    Params, Place, Program, Refusal, Section, Signature, Static, Supply, Target, Targets, Type,
};
use super::methods::Method;
use super::read::{
    Library, Member, MemberKind, Modules, Named, NodeClasses, Parts, at_path, constant_name,
    cop_name, literal_name, plain_class, singletons, statements,
};
use super::regex::Regex;
use super::value::Const;
use crate::pattern::{Pattern, is_predicate};
use crate::tree::{Kind, Literal, Node};
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// A constant found: its index, or why it has no value.
type Constant = Result<usize, String>;

/// Whose method is being read, which is what `self` is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Me {
    /// An object of the class being read, in this member. The first class is the
    /// cop's, and there is one object of it.
    Own(usize),
    /// A module's own method, as `Foo.bar`.
    Module(usize),
}

pub(super) struct Lowerer<'x, 'l> {
    library: &'l Library,
    modules: &'x Modules<'l>,
    nodes: &'x NodeClasses<'l>,
    /// By their place in `Program::types`.
    parts: Vec<Arc<Parts<'l>>>,
    /// Which of them is being read.
    class: usize,
    /// The classes of `parts` by their place in `modules`, and those of `nodes`.
    types: FxHashMap<usize, Result<usize, Refusal>>,
    node_types: FxHashMap<usize, usize>,
    /// Names that are called on what may be an object whose source we have.
    asked: Vec<String>,
    /// Symbols, and whether `public_send` may get any of them.
    symbols: Vec<String>,
    sends: bool,
    pub(super) program: Program,
    /// By the class and the place of their definition.
    callees: FxHashMap<(usize, usize), Result<Callee, Refusal>>,
    /// The methods of modules, by module and name.
    functions: FxHashMap<(usize, String), Callee>,
    /// By the module that looks them up.
    constants: FxHashMap<(usize, String), Constant>,
    /// The module whose code is being read.
    home: usize,
    me: Me,
    /// The modules that are values, by their place in `Program::modules`.
    handed_on: Vec<usize>,
    /// Methods whose body is still to be read.
    waiting: Vec<Waiting<'l>>,
}

struct Waiting<'l> {
    /// In the program.
    index: usize,
    node: Node<'l>,
    home: usize,
    me: Me,
    class: usize,
}

/// The names that a method's code can see.
#[derive(Default)]
struct Locals<'l> {
    slots: usize,
    /// Innermost last.
    scopes: Vec<Vec<(&'l str, usize)>>,
    /// Inside a method, rather than in the value of a constant.
    in_method: bool,
    in_block: bool,
    in_loop: bool,
    /// Its parameters, if all are plain, for a `super` that passes them on.
    params: Option<usize>,
}

impl<'l> Locals<'l> {
    fn find(&self, name: &str) -> Option<usize> {
        let names = self.scopes.iter().rev().flatten();
        let mut found = names.filter(|(known, _)| *known == name);
        found.next().map(|(_, slot)| *slot)
    }

    fn fresh(&mut self) -> usize {
        self.slots += 1;
        self.slots - 1
    }

    fn declare(&mut self, name: &'l str) -> usize {
        let slot = self.fresh();
        let scope = self.scopes.last_mut().expect("a method has a scope");
        scope.push((name, slot));
        slot
    }

    fn assign(&mut self, name: &'l str) -> usize {
        self.find(name).unwrap_or_else(|| self.declare(name))
    }
}

/// What the `included` hook around it calls the class.
fn including<'l>(node: Node<'l>) -> Option<&'l str> {
    let mut above = node.ancestors();
    let hook = above.find(|node| node.kind() == Kind::Defs)?;
    super::read::included(hook).map(|(class, _)| class)
}

impl<'x, 'l> Lowerer<'x, 'l> {
    pub(super) fn new(
        library: &'l Library,
        modules: &'x Modules<'l>,
        nodes: &'x NodeClasses<'l>,
        parts: Arc<Parts<'l>>,
    ) -> Self {
        let program = Program {
            files: library.files.iter().map(|file| file.path.clone()).collect(),
            corrects: parts.corrects,
            requirements: parts.requirements.clone(),
            lacks: library.lacks,
            types: vec![Type::default()],
            ..Program::default()
        };
        Self {
            library,
            modules,
            nodes,
            program,
            home: parts.chain[0],
            parts: vec![parts],
            class: 0,
            types: FxHashMap::default(),
            node_types: FxHashMap::default(),
            asked: Vec::new(),
            symbols: Vec::new(),
            sends: false,
            me: Me::Own(0),
            callees: FxHashMap::default(),
            functions: FxHashMap::default(),
            constants: FxHashMap::default(),
            handed_on: Vec::new(),
            waiting: Vec::new(),
        }
    }

    fn place(&self, node: Node<'_>) -> Place {
        self.library.place(self.modules[self.home].file, node)
    }

    fn escape(&mut self, node: Node<'_>, what: impl Into<String>) -> Expr {
        let refusal = self.program.refusal(self.place(node), what);
        if !self.program.escapes.contains(&refusal) {
            self.program.escapes.push(refusal.clone());
        }
        Expr::Escape(Box::new(refusal))
    }

    // --- members ---

    fn parts(&self) -> &Arc<Parts<'l>> {
        &self.parts[self.class]
    }

    fn member(&self, name: &str) -> Option<usize> {
        let members = &self.parts().members;
        members.iter().position(|member| member.name == name)
    }

    /// The method or matcher of this name, read if it wasn't yet.
    ///
    /// # Errors
    /// For a pattern that we can't use.
    pub(super) fn callee(&mut self, name: &str) -> Option<Result<Callee, Refusal>> {
        let index = self.member(name)?;
        Some(self.callee_at(index))
    }

    fn callee_at(&mut self, index: usize) -> Result<Callee, Refusal> {
        let key = (self.class, index);
        let parts = self.parts().clone();
        let member = &parts.members[index];
        if let Some(callee) = self.callees.get(&key) {
            return callee.clone();
        }
        // Names in a pattern mean what they mean where it is written.
        let before = std::mem::replace(&mut self.home, member.home);
        let callee = match &member.kind {
            MemberKind::Matcher(pattern, search) => match self.matcher(member, *pattern, *search) {
                Ok(matcher) => {
                    self.program.matchers.push(matcher);
                    Ok(Callee::Matcher(self.program.matchers.len() - 1))
                }
                Err(what) => Err(self.program.refusal(member.at, what)),
            },
            _ => self.define(member, Me::Own(index)).map(Callee::Method),
        };
        // It is known before its helpers, because one may call it again.
        let callee = callee.and_then(|callee| {
            self.callees.insert(key, Ok(callee));
            if let Callee::Matcher(matcher) = callee {
                self.supply(matcher)?;
            }
            Ok(callee)
        });
        self.home = before;
        self.callees.insert(key, callee.clone());
        callee
    }

    /// Adds a method to the program.
    fn define(&mut self, member: &Member<'l>, me: Me) -> Result<usize, Refusal> {
        let mut params = Signature::default();
        // An object comes before what its method is called with.
        let first = usize::from(self.has_self(me));
        params.targets.before.extend((0..first).map(Target::Local));
        let body = match &member.kind {
            MemberKind::Reader(name) | MemberKind::Writer(name) if self.is_node() => {
                let what = format!("`{name}` of a node");
                return Err(self.program.refusal(member.at, what));
            }
            MemberKind::Method(_) if let Some(note) = self.style_note(member) => {
                params.targets.before.extend(match note {
                    Expr::NoStyle => None,
                    _ => Some(Target::Local(first)),
                });
                note
            }
            MemberKind::Method(node) => {
                self.waiting.push(Waiting {
                    index: self.program.methods.len(),
                    node: *node,
                    home: member.home,
                    me,
                    class: self.class,
                });
                // A constant may ask for it while it is read.
                let what = format!("`{}`, which needs itself", member.name);
                Expr::Escape(Box::new(self.program.refusal(member.at, what)))
            }
            MemberKind::Reader(name) if name.starts_with('@') => self.ivar(name),
            MemberKind::Reader(name) => Expr::Global(self.slot_of(name), member.at),
            MemberKind::Writer(name) => {
                params.targets.before.push(Target::Local(first));
                match name.starts_with('@') {
                    true => self.set_ivar(name, Expr::Local(first)),
                    false => Expr::SetIvar(self.slot_of(name), Box::new(Expr::Local(first))),
                }
            }
            MemberKind::Limit(option) => {
                params.targets.before.push(Target::Local(0));
                Expr::Limit(option.clone(), member.at)
            }
            MemberKind::Delegate(to) => {
                let to = match to.starts_with('@') {
                    true => self.ivar(to),
                    false => match self.callee(to) {
                        Some(Ok(callee)) => {
                            let args = (0..first).map(Expr::Local).collect();
                            Expr::Own(callee, args, Vec::new(), None, member.at)
                        }
                        _ => {
                            let what = format!("`{}` of `{to}`", member.name);
                            return Err(self.program.refusal(member.at, what));
                        }
                    },
                };
                let known = self.name(&member.name, false);
                let Some(known) = known else {
                    let what = format!("`{}` of `{to:?}`", member.name);
                    return Err(self.program.refusal(member.at, what));
                };
                let (rest, block) = (first, first + 1);
                params.targets.rest = Some(Some(rest));
                params.block = Some(block);
                let call = |to, given| {
                    let args = Expr::Splat(Box::new(Expr::Local(rest)), member.at);
                    Expr::Call(Box::new(Call {
                        receiver: to,
                        name: known,
                        text: (*member.name).into(),
                        args: vec![args],
                        keywords: Vec::new(),
                        given,
                        safe: false,
                        at: member.at,
                    }))
                };
                // A block is rare, and has to be noticed.
                let what = format!("`{}` with a block", member.name);
                let odd = self.escape_as(self.program.refusal(member.at, what));
                Expr::If(Box::new((Expr::Local(block), odd, call(to, None))))
            }
            MemberKind::Alias(old) if self.class != 0 && named(old, true).is_some() => {
                let known = self.name(old, true).expect("it is known");
                let mut call = bare_call(known, old, member.at);
                call.receiver = Expr::Local(0);
                Expr::Call(Box::new(call))
            }
            MemberKind::Alias(old) => {
                return Err(self
                    .program
                    .refusal(member.at, format!("an alias of `{old}`")));
            }
            MemberKind::Unknown(what) => return Err(self.program.refusal(member.at, &**what)),
            MemberKind::Matcher(..) => unreachable!("only methods get here"),
        };
        // Above, others may have been added.
        let index = self.program.methods.len();
        self.program.methods.push(Compiled {
            name: member.name.clone(),
            params,
            slots: first + 2,
            body,
            at: member.at,
            is_pure: false,
        });
        Ok(index)
    }

    /// What `--auto-gen-config` is told of the style of some code. The engine
    /// keeps that, where RuboCop has a global variable.
    fn style_note(&mut self, member: &Member<'l>) -> Option<Expr> {
        let home = &self.modules[member.home].path;
        if home != "RuboCop::Cop::ConfigurableEnforcedStyle" {
            return None;
        }
        match &*member.name {
            "no_acceptable_style!" => Some(Expr::NoStyle),
            "style_detected" => {
                let option = match self.callee("style_parameter_name")? {
                    Ok(callee) => Expr::Own(callee, Vec::new(), Vec::new(), None, member.at),
                    Err(refusal) => self.escape_as(refusal),
                };
                let sides = Box::new((option, Expr::Local(0)));
                Some(Expr::StyleDetected(sides, member.at))
            }
            _ => None,
        }
    }

    /// A method of a module itself, as in `Foo.bar`.
    fn function(&mut self, module: usize, name: &str) -> Option<Result<Callee, Refusal>> {
        let key = (module, name.to_owned());
        if let Some(callee) = self.functions.get(&key) {
            return Some(Ok(*callee));
        }
        let members = singletons(self.library, self.modules, module);
        let mut named = members.iter().filter(|member| member.name == name);
        let member = named.next()?;
        if named.next().is_some() {
            return Some(Err(self
                .program
                .refusal(member.at, format!("`{name}` defined twice"))));
        }
        let callee = self.define(member, Me::Module(module)).map(Callee::Method);
        if let Ok(callee) = callee {
            self.functions.insert(key, callee);
        }
        Some(callee)
    }

    fn matcher(
        &mut self,
        member: &Member<'l>,
        pattern: Node<'l>,
        search: bool,
    ) -> Result<Matcher, String> {
        let text = match self.value(pattern) {
            Ok(Const::Str(text)) => text,
            Ok(_) => return Err("a pattern that isn't a string".into()),
            Err(what) => return Err(format!("a pattern made with {what}")),
        };
        let pattern = Pattern::parse(&*text).map_err(|err| {
            let message = err.to_string();
            let first = message.lines().next().unwrap_or_default();
            format!("the pattern of `{}`: {first}", member.name)
        })?;
        Ok(Matcher {
            name: member.name.clone(),
            pattern,
            has_self: self.class != 0,
            positional: 0,
            supplies: Vec::new(),
            search,
            at: member.at,
        })
    }

    /// Finds what a matcher's pattern refers to.
    fn supply(&mut self, index: usize) -> Result<(), Refusal> {
        let matcher = &self.program.matchers[index];
        let (at, name) = (matcher.at, matcher.name.clone());
        let text = matcher.pattern.text().to_owned();
        let needs = matcher.pattern.needs().to_vec();
        let mut supplies = Vec::new();
        let given_to = |asked: &str, me: &Self| {
            let what = format!("an argument of `{asked}` in the pattern of `{name}`");
            me.program.refusal(at, what)
        };
        for need in needs {
            let is_call = calls(&text, &need);
            let supply = if let Some((module, method)) = need.rsplit_once('.') {
                let callee = match self.find(module) {
                    Named::Here(module) => self.function(module, method),
                    _ => None,
                };
                match callee {
                    Some(callee) => Supply::Method(callee?),
                    None => {
                        let what = format!("`#{need}` in the pattern of `{name}`");
                        return Err(self.program.refusal(at, what));
                    }
                }
            } else if is_call {
                match self.callee(&need) {
                    Some(callee) if self.class != 0 => Supply::Own(callee?),
                    Some(callee) => Supply::Method(callee?),
                    None => {
                        let what = format!("`#{need}` in the pattern of `{name}`");
                        return Err(self.program.refusal(at, what));
                    }
                }
            } else if let Ok(number) = need.parse::<usize>() {
                let positional = &mut self.program.matchers[index].positional;
                *positional = number.max(*positional);
                match is_for_predicate(&text, &need) {
                    Some("equal?") => Supply::Identical(number - 1),
                    Some(asked) => return Err(given_to(asked, self)),
                    None => Supply::Positional(number - 1),
                }
            } else if let Some(asked) = is_for_predicate(&text, &need) {
                return Err(given_to(asked, self));
            } else if need.starts_with(|c: char| c.is_ascii_uppercase()) {
                match self.constant(&need) {
                    Ok(index) => Supply::Constant(index),
                    Err(what) => return Err(self.program.refusal(at, what)),
                }
            } else {
                Supply::Named(need.clone())
            };
            supplies.push((need, supply));
        }
        self.program.matchers[index].supplies = supplies;
        Ok(())
    }

    /// Reads the bodies of all methods that were asked for, and of those that
    /// they call.
    pub(super) fn finish(&mut self) {
        let (mut asked, mut of) = (0, 0);
        loop {
            self.bodies(0);
            // What may be called on any object is known only now, and reading it
            // may ask for more.
            let now = (self.asked.len() + self.symbols.len(), self.parts.len());
            if now == (asked, of) && self.waiting.is_empty() {
                break;
            }
            (asked, of) = now;
            self.tables();
        }
        self.class = 0;
        self.program.chains = self.parts.iter().map(|parts| parts.chain.clone()).collect();
        let mut uses = self.program.chains.concat();
        uses.extend(self.functions.keys().map(|(module, _)| module));
        uses.extend(self.types.keys());
        uses.sort_unstable();
        uses.dedup();
        self.program.uses = uses;
    }

    /// Fills `Program::types` with what has been asked for so far.
    fn tables(&mut self) {
        let mut names = self.asked.clone();
        if self.sends {
            names.extend(self.symbols.iter().cloned());
            for name in self.symbols.clone() {
                if let Some(known) = self.name(&name, false)
                    && !self.program.named.contains_key(&name)
                {
                    let call = bare_call(known, &name, Place { file: 0, line: 1 });
                    self.program.named.insert(name, call);
                }
            }
        }
        let nodes = self.nodes;
        for (place, parts) in nodes.parts.iter().enumerate() {
            let has = |name: &String| {
                named(name, true).is_none()
                    && parts.members.iter().any(|member| member.name == *name)
            };
            if !self.node_types.contains_key(&place) && names.iter().any(has) {
                self.node_types.insert(place, self.parts.len());
                self.add(parts.clone());
            }
        }
        let of = nodes.of.iter();
        self.program.node_types = of
            .map(|place| self.node_types.get(&(*place)?).copied())
            .collect();
        for class in 0..self.parts.len() {
            self.class = class;
            let is_node = self.is_node();
            for name in &names {
                let is_known = self.program.types[class].methods.contains_key(name);
                // A node's other methods are ours.
                if is_known || is_node && named(name, true).is_some() {
                    continue;
                }
                if let Some(callee) = self.callee(name) {
                    let methods = &mut self.program.types[class].methods;
                    methods.insert(name.clone(), callee);
                }
            }
        }
    }

    fn add(&mut self, parts: Arc<Parts<'l>>) {
        let paths = parts.chain.iter();
        self.program.types.push(Type {
            paths: paths.map(|home| self.modules[*home].path.clone()).collect(),
            ..Type::default()
        });
        self.parts.push(parts);
    }

    /// The place among `Program::types` of a class that isn't a cop.
    fn class_at(&mut self, module: usize) -> Result<usize, Refusal> {
        if let Some(known) = self.types.get(&module) {
            return known.clone();
        }
        let class = self.parts.len();
        let found = match plain_class(self.library, self.modules, module) {
            Ok(parts) => {
                self.add(Arc::new(parts));
                Ok(class)
            }
            Err(refusal) => Err(refusal),
        };
        self.types.insert(module, found.clone());
        if found.is_ok() {
            self.ask("==");
            self.ask("eql?");
            let before = std::mem::replace(&mut self.class, class);
            let initializer = self.callee("initialize").transpose();
            self.class = before;
            match initializer {
                Ok(initializer) => self.program.types[class].initializer = initializer,
                Err(refusal) => {
                    self.types.insert(module, Err(refusal.clone()));
                    return Err(refusal);
                }
            }
        }
        found
    }

    fn ask(&mut self, name: &str) {
        if !self.asked.iter().any(|known| known == name) {
            self.asked.push(name.to_owned());
        }
    }

    /// What a method's name means, if anything here may have it.
    fn name(&mut self, name: &str, is_bare: bool) -> Option<Name> {
        let known = named(name, is_bare);
        if known.is_none() && name != "new" && !self.library.defines(name) {
            return None;
        }
        self.ask(name);
        if let Some(Name::Method(method)) = &known {
            self.program.wants_comments |= method.asks_for_comments();
            self.program.wants_tokens |= method.asks_for_tokens();
        }
        Some(known.unwrap_or(Name::Library))
    }

    fn is_node(&self) -> bool {
        self.node_types.values().any(|known| *known == self.class)
    }

    fn has_self(&self, me: Me) -> bool {
        self.class != 0 && matches!(me, Me::Own(_))
    }

    /// Reads the bodies of the methods that were asked for so far, but for the first few.
    fn bodies(&mut self, but: usize) {
        while self.waiting.len() > but
            && let Some(next) = self.waiting.pop()
        {
            (self.home, self.me, self.class) = (next.home, next.me, next.class);
            let mut locals = Locals {
                in_method: true,
                scopes: vec![Vec::new()],
                ..Locals::default()
            };
            let has_self = self.has_self(next.me);
            if has_self {
                locals.declare("self");
            }
            let params = next.node.args().into_iter().flat_map(Node::children);
            let (params, body) = match self.signature(params.collect(), &mut locals) {
                Ok(mut params) => {
                    if has_self {
                        params.targets.before.insert(0, Target::Local(0));
                    }
                    locals.params = params.plain();
                    (params, self.optional(next.node.body(), &mut locals))
                }
                // What it is called with doesn't matter then.
                Err(escape) => {
                    let any = Signature {
                        targets: Targets {
                            rest: Some(None),
                            ..Targets::default()
                        },
                        ..Signature::default()
                    };
                    (any, escape)
                }
            };
            let method = &mut self.program.methods[next.index];
            method.slots = locals.slots.max(1);
            method.params = params;
            method.body = body;
        }
    }

    fn signature(
        &mut self,
        params: Vec<Node<'l>>,
        locals: &mut Locals<'l>,
    ) -> Result<Signature, Expr> {
        let mut signature = Signature::default();
        let has_rest = params.iter().any(|param| param.kind() == Kind::Restarg);
        for param in params {
            let name = param.name();
            let default = param.children().next();
            match param.kind() {
                Kind::Arg | Kind::Mlhs => self.target(param, &mut signature.targets, locals)?,
                Kind::Optarg => {
                    let slot = locals.declare(name.unwrap_or_default());
                    let default = self.optional(default, locals);
                    signature.optional.push((slot, default));
                    // Those to come are after them.
                    signature.targets.rest.get_or_insert(None);
                }
                Kind::Restarg => {
                    signature.targets.rest = Some(name.map(|name| locals.declare(name)));
                }
                Kind::Kwarg | Kind::Kwoptarg => {
                    let name = name.unwrap_or_default();
                    let slot = locals.declare(name);
                    let default = default.map(|default| self.expr(default, locals));
                    signature.keywords.push((name.to_owned(), slot, default));
                }
                Kind::Kwrestarg => {
                    signature.others = Some(locals.declare(name.unwrap_or_default()));
                }
                Kind::Blockarg if name.is_some() => {
                    signature.block = Some(locals.declare(name.unwrap_or_default()));
                }
                _ => {
                    let what = format!("the parameter `{}`", param.source());
                    return Err(self.escape(param, what));
                }
            }
        }
        if !has_rest {
            signature.targets.rest = None;
        }
        Ok(signature)
    }

    /// Adds what a name, `*rest` or `(a, b)` takes.
    fn target(
        &mut self,
        node: Node<'l>,
        into: &mut Targets,
        locals: &mut Locals<'l>,
    ) -> Result<(), Expr> {
        let name = node.name().unwrap_or_default();
        let target = match node.kind() {
            Kind::Arg => Target::Local(locals.declare(name)),
            Kind::Lvasgn => Target::Local(locals.assign(name)),
            Kind::Ivasgn if self.may_set(name, locals) => match self.class {
                0 => Target::Ivar(self.slot_of(name)),
                _ => Target::Field(self.field(name)),
            },
            Kind::Mlhs => {
                let mut parts = Targets::default();
                for part in node.children() {
                    self.target(part, &mut parts, locals)?;
                }
                Target::Apart(parts)
            }
            Kind::Restarg => {
                let slot = node.name().map(|name| locals.declare(name));
                into.rest = Some(slot);
                return Ok(());
            }
            Kind::Splat => {
                let slot = match node.first_child() {
                    None => None,
                    Some(inner) if inner.kind() == Kind::Lvasgn => {
                        Some(locals.assign(inner.name().unwrap_or_default()))
                    }
                    Some(_) => return Err(self.escape(node, "an unusual assignment")),
                };
                into.rest = Some(slot);
                return Ok(());
            }
            _ => {
                let what = format!("an assignment to `{}`", node.source());
                return Err(self.escape(node, what));
            }
        };
        match into.rest {
            None => into.before.push(target),
            Some(_) => into.after.push(target),
        }
        Ok(())
    }

    /// The `initialize` of a cop, without its `super`. `Err` for one that does
    /// something with its arguments.
    pub(super) fn initializer(&mut self) -> Result<Option<usize>, Refusal> {
        self.class = 0;
        let parts = self.parts().clone();
        let Some(index) = self.member("initialize") else {
            return Ok(None);
        };
        let member = &parts.members[index];
        if self.above(index).is_some() {
            return Err(self
                .program
                .refusal(member.at, "more than one `initialize`"));
        }
        (self.home, self.me) = (member.home, Me::Own(index));
        let MemberKind::Method(node) = member.kind else {
            return Ok(None);
        };
        let refuse = |what: &str| self.program.refusal(member.at, what);
        let body = statements(node.body());
        let Some((first, rest)) = body.split_first() else {
            return Err(refuse("an `initialize` without `super`"));
        };
        let args: Vec<Node<'l>> = node.args().into_iter().flat_map(Node::children).collect();
        let names: Vec<&str> = args.iter().filter_map(|arg| arg.name()).collect();
        let passes_on = match first.kind() {
            Kind::Zsuper => true,
            Kind::Super => {
                let passed = first.arguments().map(Node::name);
                passed.eq(names.iter().map(|name| Some(*name)))
            }
            _ => false,
        };
        let uses = |name: &&str| {
            let mut nodes = rest.iter().flat_map(|node| node.each_node());
            nodes.any(|node| node.kind() == Kind::Lvar && node.name() == Some(name))
        };
        if !passes_on || names.iter().any(uses) {
            return Err(refuse("an `initialize` that looks at its arguments"));
        }
        let mut locals = Locals {
            in_method: true,
            scopes: vec![Vec::new()],
            ..Locals::default()
        };
        let body = rest.iter().map(|node| self.expr(*node, &mut locals));
        let body = Expr::Seq(body.collect());
        self.program.methods.push(Compiled {
            name: "initialize".into(),
            params: Signature::default(),
            slots: locals.slots.max(1),
            body,
            at: member.at,
            is_pure: false,
        });
        Ok(Some(self.program.methods.len() - 1))
    }

    /// The member that `super` in this one calls.
    fn above(&self, index: usize) -> Option<usize> {
        let members = &self.parts().members;
        let name = &members[index].name;
        let mut above = members.iter().enumerate().skip(index + 1);
        above
            .find(|(_, member)| member.name == *name)
            .map(|(index, _)| index)
    }

    fn call_super(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let Me::Own(index) = self.me else {
            return self.escape(node, "`super` in a module's own method");
        };
        let args = match (node.kind(), locals.params) {
            (Kind::Super, _) => match self.arguments(node, locals) {
                Ok(mut args) if args.keywords.is_empty() && args.passed.is_none() => {
                    if self.class != 0 {
                        args.args.insert(0, Expr::Local(0));
                    }
                    args.args
                }
                Ok(_) => return self.escape(node, "the arguments of `super`"),
                Err(escape) => return escape,
            },
            (_, Some(count)) => (0..count).map(Expr::Local).collect(),
            (_, None) => return self.escape(node, "`super` with unusual parameters"),
        };
        let at = self.place(node);
        let Some(above) = self.above(index) else {
            let name = self.parts().members[index].name.clone();
            return match &*name {
                "initialize" if self.class != 0 => Expr::Nil,
                // These do nothing in RuboCop.
                "on_new_investigation" | "on_investigation_end" => Expr::Nil,
                name => self.escape(node, format!("`super` in `{name}`")),
            };
        };
        match self.callee_at(above) {
            Ok(callee) => Expr::Own(callee, args, Vec::new(), None, at),
            Err(refusal) => self.escape_as(refusal),
        }
    }

    fn escape_as(&mut self, refusal: Refusal) -> Expr {
        if !self.program.escapes.contains(&refusal) {
            self.program.escapes.push(refusal.clone());
        }
        Expr::Escape(Box::new(refusal))
    }

    // --- constants ---

    /// What a constant holds, looked up from the code being read.
    pub(super) fn constant(&mut self, name: &str) -> Constant {
        let found = self.assignment(name);
        self.constant_at(name, self.home, found)
    }

    /// The same for one that the cop sets, and not just RuboCop for all cops.
    pub(super) fn own_constant(&mut self, name: &str) -> Option<Constant> {
        let found = self.assignment_in(&self.parts().chain, name)?;
        Some(self.constant_at(&format!("self.class::{name}"), self.home, found))
    }

    /// The same for one that the cop's class has or inherits, as `self.class::MSG`.
    pub(super) fn inherited(&mut self, name: &str) -> Option<Constant> {
        let found = self.in_chain(0, name)?;
        Some(self.constant_at(&format!("self.class::{name}"), self.home, found))
    }

    fn constant_at(
        &mut self,
        name: &str,
        home: usize,
        found: Option<(usize, Node<'l>)>,
    ) -> Constant {
        let key = (home, name.to_owned());
        if let Some(known) = self.constants.get(&key) {
            return known.clone();
        }
        let missing = Err(format!("the constant `{name}`"));
        self.constants.insert(key.clone(), missing.clone());
        let found = match found {
            Some((home, value)) => {
                let before = std::mem::replace(&mut self.home, home);
                let value = self.value(value);
                self.home = before;
                let of = name.rsplit("::").next().unwrap_or(name);
                let path = format!("{}::{of}", self.modules[home].path);
                let value = match value {
                    Err(_) | Ok(Const::Partly(_)) => {
                        let known = self.library.constants.get(&path).cloned();
                        known.map_or(value, Ok)
                    }
                    value => value,
                };
                match value {
                    Ok(value) => {
                        self.program.constants.push(value);
                        Ok(self.program.constants.len() - 1)
                    }
                    Err(what) => Err(format!("`{name}`, made with {what}")),
                }
            }
            None => match name.trim_start_matches("::") {
                "Float::INFINITY" => Ok(Const::Float(f64::INFINITY)),
                "File::SEPARATOR" => Ok(Const::Str("/".into())),
                path => self.library.constants.get(path).cloned().ok_or(()),
            }
            .map(|value| {
                self.program.constants.push(value);
                self.program.constants.len() - 1
            })
            .or(missing),
        };
        self.constants.insert(key, found.clone());
        found
    }

    /// A module by its name in the code being read.
    fn find(&self, name: &str) -> Named {
        if let Some(name) = name.strip_prefix("::") {
            return at_path(self.modules, name);
        }
        let inherited = self.parts().chain.iter();
        let inherited = inherited.skip_while(|index| **index != self.home);
        let inherited = inherited.map(|index| &self.modules[*index].path);
        for outer in self.modules[self.home].nesting.iter().chain(inherited) {
            match at_path(self.modules, &format!("{outer}::{name}")) {
                Named::Unknown => {}
                found => return found,
            }
        }
        at_path(self.modules, name)
    }

    /// Where the value of a constant is written, and in which module.
    fn assignment(&self, name: &str) -> Option<(usize, Node<'l>)> {
        if name.contains("::") {
            let (module, name) = name.rsplit_once("::")?;
            return match self.find(module) {
                Named::Here(module) => self.assignment_in(&[module], name)?,
                _ => None,
            };
        }
        let nesting = &self.modules[self.home].nesting;
        for outer in nesting {
            if let Some(found) = self.assignment_in(self.modules.opened(outer), name) {
                return found;
            }
        }
        // Then what the innermost class or module inherits.
        let chain = &self.parts().chain;
        let from = chain.iter().position(|home| *home == self.home)?;
        self.in_chain(from, name)?
    }

    /// Looks in some modules, one after the other. `Some(None)` is a constant that
    /// is there but that we can't read.
    fn assignment_in(&self, modules: &[usize], name: &str) -> Option<Option<(usize, Node<'l>)>> {
        for &index in modules {
            if let Some(value) = self.modules.constant(index, name) {
                return Some(value.map(|value| (index, value)));
            }
            if owned_in(&self.modules[index].path, name).is_some() {
                return Some(None);
            }
        }
        None
    }

    /// Looks in the cop's classes and mixins, from one of them on.
    fn in_chain(&self, from: usize, name: &str) -> Option<Option<(usize, Node<'l>)>> {
        let is_base = || owned_in("RuboCop::Cop::Base", name).is_some();
        let found = self.assignment_in(&self.parts().chain[from..], name);
        found.or_else(|| is_base().then_some(None))
    }

    /// Works out a constant expression.
    fn value(&mut self, node: Node<'l>) -> Result<Const, String> {
        let mut locals = Locals {
            scopes: vec![Vec::new()],
            ..Locals::default()
        };
        // What can't be read here is no escape of the cop, until it is used.
        let escapes = self.program.escapes.len();
        let waiting = self.waiting.len();
        let expr = self.expr(node, &mut locals);
        // It may call what isn't read yet.
        let reading = (self.home, self.me, self.class);
        self.bodies(waiting);
        (self.home, self.me, self.class) = reading;
        self.program.escapes.truncate(escapes);
        super::run::constant(&self.program, &expr, locals.slots).map_err(|refusal| refusal.what)
    }

    // --- expressions ---

    fn optional(&mut self, node: Option<Node<'l>>, locals: &mut Locals<'l>) -> Expr {
        node.map_or(Expr::Nil, |node| self.expr(node, locals))
    }

    fn all(&mut self, nodes: impl Iterator<Item = Node<'l>>, locals: &mut Locals<'l>) -> Vec<Expr> {
        nodes.map(|node| self.expr(node, locals)).collect()
    }

    fn expr(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let at = self.place(node);
        match node.kind() {
            Kind::Nil => Expr::Nil,
            Kind::True => Expr::True,
            Kind::False => Expr::False,
            Kind::Int | Kind::Float | Kind::Str => match node.value() {
                Some(Literal::Int(value)) => Expr::Int(value),
                Some(Literal::Float(value)) => Expr::Float(value),
                Some(Literal::Str(text)) => {
                    // `public_send` may get it.
                    if text.ends_with('?') && !self.symbols.iter().any(|known| known == text) {
                        self.symbols.push(text.to_owned());
                    }
                    Expr::Str(text.into())
                }
                _ => self.escape(node, "an unusual literal"),
            },
            Kind::Sym => match node.name() {
                Some(name) => {
                    if !self.symbols.iter().any(|known| known == name) {
                        self.symbols.push(name.to_owned());
                    }
                    Expr::Sym(name.into())
                }
                None => self.escape(node, "an unusual literal"),
            },
            Kind::Dstr => Expr::Join(self.all(node.children(), locals), at),
            Kind::Dsym => {
                let text = Expr::Join(self.all(node.children(), locals), at);
                method_call(text, Method::ToSym, Vec::new(), at)
            }
            Kind::Regexp => self.regexp(node, locals),
            Kind::Array => {
                let mut items = Vec::new();
                for child in node.children() {
                    items.push(match child.kind() {
                        Kind::Splat => Item::All(self.optional(child.first_child(), locals)),
                        _ => Item::One(self.expr(child, locals)),
                    });
                }
                Expr::Array(items, at)
            }
            Kind::Irange | Kind::Erange => {
                let from = self.optional(node.range_begin(), locals);
                let to = self.optional(node.range_end(), locals);
                Expr::Ints(Box::new((from, to)), node.kind() == Kind::Erange, at)
            }
            Kind::Hash => match self.pairs(node, locals) {
                Ok(pairs) => Expr::Hash(pairs, at),
                Err(escape) => escape,
            },
            Kind::Const => {
                let Some(name) = constant_name(node) else {
                    let scope = node.namespace().map_or("", Node::source);
                    let name = node.name().unwrap_or_default();
                    let found = match scope {
                        "self" | "self.class" => self.inherited(name),
                        scope if including(node) == Some(scope) => self.inherited(name),
                        _ => None,
                    };
                    return match found {
                        Some(Ok(index)) => Expr::Constant(index),
                        _ => self.escape(node, format!("the constant `{}`", node.source())),
                    };
                };
                if let Some(class) = Class::named(&name)
                    && self.assignment(&name).is_none()
                {
                    return Expr::Class(class);
                }
                let class = match self.assignment(&name) {
                    None => self.class_named(&name),
                    Some(_) => None,
                };
                if let Some(class) = class {
                    return match class {
                        Ok(class) => Expr::Class(Class::Type(class)),
                        Err(refusal) => self.escape_as(refusal),
                    };
                }
                match self.constant(&name) {
                    Ok(index) => Expr::Constant(index),
                    Err(what) => match self.module_named(&name) {
                        Some(module) if locals.in_method => Expr::Class(module),
                        _ => self.escape(node, what),
                    },
                }
            }
            Kind::Lvar => match node.name().and_then(|name| locals.find(name)) {
                Some(slot) => Expr::Local(slot),
                None if !locals.in_method => self.class_local(node),
                None => self.escape(node, "a variable that isn't set"),
            },
            Kind::SelfRef if self.class != 0 && self.has_ivars(locals) => Expr::Local(0),
            Kind::Ivar if self.is_node() && self.has_ivars(locals) => {
                let method = match node.name() {
                    Some("@location") => Method::Loc,
                    Some("@type") => Method::Type,
                    Some("@children") => Method::Children,
                    _ => return self.escape(node, format!("`{}` of a node", node.source())),
                };
                method_call(Expr::Local(0), method, Vec::new(), at)
            }
            Kind::Ivar if self.has_ivars(locals) => match node.name() {
                Some("@processed_source") if self.class == 0 => Expr::Source,
                Some(name) if self.may_set(name, locals) => self.ivar(name),
                _ => self.escape(node, format!("`{}`, which is RuboCop's", node.source())),
            },
            Kind::Lvasgn | Kind::Ivasgn if node.rhs().is_some() => {
                // The value may already mention the variable.
                if let (Kind::Lvasgn, Some(name)) = (node.kind(), node.name()) {
                    locals.assign(name);
                }
                let value = self.optional(node.rhs(), locals);
                self.assign(node, value, locals)
            }
            Kind::OrAsgn | Kind::AndAsgn | Kind::OpAsgn => self.op_assign(node, locals),
            Kind::Masgn => self.unpack(node, locals),
            // One with a `rescue` or `ensure` has that as its only child.
            Kind::Begin | Kind::Kwbegin => {
                let mut all = self.all(node.children(), locals);
                match all.len() {
                    0 => Expr::Nil,
                    1 => all.remove(0),
                    _ => Expr::Seq(all),
                }
            }
            Kind::If => {
                let condition = self.optional(node.condition(), locals);
                let yes = self.optional(node.place(1), locals);
                let no = self.optional(node.place(2), locals);
                Expr::If(Box::new((condition, yes, no)))
            }
            Kind::And | Kind::Or => {
                let left = self.optional(node.lhs(), locals);
                let right = self.optional(node.rhs(), locals);
                let sides = Box::new((left, right));
                match node.kind() {
                    Kind::And => Expr::And(sides),
                    _ => Expr::Or(sides),
                }
            }
            Kind::Case => self.case(node, locals),
            Kind::While | Kind::Until => {
                let condition = self.optional(node.condition(), locals);
                let condition = match node.kind() {
                    Kind::Until => method_call(condition, Method::Not, Vec::new(), at),
                    _ => condition,
                };
                let was_in_loop = std::mem::replace(&mut locals.in_loop, true);
                let body = self.optional(node.body(), locals);
                locals.in_loop = was_in_loop;
                Expr::While(Box::new((condition, body)))
            }
            Kind::Return | Kind::Next | Kind::Break => {
                let mut args = node.children();
                let value = self.optional(args.next(), locals);
                if args.next().is_some() {
                    return self.escape(
                        node,
                        format!("`{}` with several values", node.kind().name()),
                    );
                }
                let value = Box::new(value);
                match node.kind() {
                    Kind::Return if locals.in_method => Expr::Return(value),
                    Kind::Next if locals.in_block || locals.in_loop => Expr::Next(value),
                    Kind::Break if locals.in_block || locals.in_loop => Expr::Break(value),
                    _ => self.escape(node, "a jump out of nowhere"),
                }
            }
            Kind::Send | Kind::Csend => self.call(node, None, locals),
            Kind::Block | Kind::Numblock | Kind::Itblock => match node.send_node() {
                Some(send) if send.is_command("lambda") => self.lambda(node, locals),
                Some(send) if send.kind().is_call() => self.call(send, Some(node), locals),
                _ => self.escape(node, "a block of `super`"),
            },
            Kind::Zsuper | Kind::Super if locals.in_method => self.call_super(node, locals),
            // What raises in Ruby is an escape here, so the body either does all of
            // it or the file is handed over.
            Kind::Rescue
                if node
                    .slots()
                    .last()
                    .is_none_or(|slot| matches!(slot, crate::tree::Slot::Nil)) =>
            {
                self.optional(node.place(0), locals)
            }
            Kind::Yield if locals.in_method => match self.arguments(node, locals) {
                Ok(args) if args.keywords.is_empty() && args.passed.is_none() => {
                    Expr::Yield(args.args, at)
                }
                Ok(_) => self.escape(node, "the arguments of `yield`"),
                Err(escape) => escape,
            },
            // What a method remembers as `nil` is only worked out again.
            Kind::Defined if is_remembered(node) => {
                let value = self.optional(node.first_child(), locals);
                let is_nil = method_call(value, Method::IsNil, Vec::new(), at);
                method_call(is_nil, Method::Not, Vec::new(), at)
            }
            Kind::Defined if self.is_known_to_ruby(node) => Expr::Str("constant".into()),
            kind => self.escape(node, format!("`{}`", kind.name())),
        }
    }

    /// Whether this is `defined?` of a constant that Ruby has given the value of.
    fn is_known_to_ruby(&self, node: Node<'l>) -> bool {
        let name = node.first_child().and_then(constant_name);
        name.is_some_and(|name| {
            let constants = &self.library.constants;
            constants.contains_key(name.trim_start_matches("::"))
        })
    }

    /// A variable of the class body, in a constant or a pattern there.
    fn class_local(&mut self, node: Node<'l>) -> Expr {
        let all = self.modules[self.home].node.body();
        let all = all.into_iter().flat_map(Node::each_node);
        let mut written = all.filter(|other| {
            other.is_any(Kind::ASSIGNMENTS) && other.name() == node.name()
                || other.kind() == Kind::Arg && other.name() == node.name()
        });
        let value = match (written.next(), written.next()) {
            (Some(one), None) if one.kind() == Kind::Lvasgn => one.rhs(),
            _ => None,
        };
        match value.map(|value| self.value(value)) {
            Some(Ok(value)) => {
                self.program.constants.push(value);
                Expr::Constant(self.program.constants.len() - 1)
            }
            _ => self.escape(node, "a variable of the class body"),
        }
    }

    /// One that differs from one time to the next.
    fn worked_out_regexp(&mut self, node: Node<'l>, flags: &str, locals: &mut Locals<'l>) -> Expr {
        // Its first value stays.
        if flags.contains('o') {
            return self.escape(node, "a regexp with the flag `o`");
        }
        let mut args = vec![Expr::Str(flags.into())];
        for part in node.children() {
            if part.kind() != Kind::Regopt {
                args.push(self.expr(part, locals));
            }
        }
        Expr::Static(Static::JoinRegexp, args, self.place(node))
    }

    fn regexp(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let flags = node.regopt().map_or("", |regopt| regopt.source());
        // The pieces are kept as written, and that is what the engine reads.
        let mut source = String::new();
        for child in node.children() {
            match (child.kind(), child.str_value()) {
                (Kind::Regopt, _) => {}
                (Kind::Str, Some(text)) => source.push_str(text),
                (Kind::Begin, _) => {
                    let text = child.first_child().map(|inner| self.value(inner));
                    match text {
                        Some(Ok(Const::Str(text))) => source.push_str(&text),
                        Some(Ok(Const::Regex(regex))) => source.push_str(&regex.to_s()),
                        _ => return self.worked_out_regexp(node, flags, locals),
                    }
                }
                _ => return self.escape(node, "an unusual regexp"),
            }
        }
        match Regex::new(&source, flags) {
            Ok(regex) => Expr::Regex(Box::new(regex)),
            Err(what) => self.escape(node, what),
        }
    }

    /// A module's own variables outlive the file.
    fn has_ivars(&self, locals: &Locals<'l>) -> bool {
        locals.in_method && matches!(self.me, Me::Own(_))
    }

    /// Whether an instance variable is the class's own. rubocop-ast's classes have
    /// some, and we have no place for them.
    fn may_set(&self, name: &str, locals: &Locals<'l>) -> bool {
        let is_own = match self.class {
            0 => !is_rubocops_ivar(name),
            _ => !self.is_node(),
        };
        self.has_ivars(locals) && is_own
    }

    fn ivar(&mut self, name: &str) -> Expr {
        match self.class {
            0 => Expr::Ivar(self.slot_of(name)),
            _ => Expr::Field(Box::new(Expr::Local(0)), self.field(name)),
        }
    }

    fn set_ivar(&mut self, name: &str, value: Expr) -> Expr {
        match self.class {
            0 => Expr::SetIvar(self.slot_of(name), Box::new(value)),
            _ => {
                let field = self.field(name);
                Expr::SetField(Box::new(Expr::Local(0)), field, Box::new(value))
            }
        }
    }

    fn field(&mut self, name: &str) -> usize {
        place_of(&mut self.program.types[self.class].fields, name)
    }

    /// A class by its name in the code being read, if it has one of ours.
    fn class_named(&mut self, name: &str) -> Option<Result<usize, Refusal>> {
        let Named::Here(module) = self.find(name) else {
            return None;
        };
        let is_class = self.modules[module].node.kind() == Kind::Class;
        is_class.then(|| self.class_at(module))
    }

    /// A module as a value, with what can be called on it.
    fn module_named(&mut self, name: &str) -> Option<Class> {
        let Named::Here(module) = self.find(name) else {
            return None;
        };
        let known = self.handed_on.iter().position(|known| *known == module);
        Some(Class::Module(known.unwrap_or_else(|| {
            self.handed_on.push(module);
            self.program.modules.push(FxHashMap::default());
            let members = singletons(self.library, self.modules, module);
            for Member { name, .. } in members {
                let callee = self.function(module, &name);
                let methods = self.program.modules.last_mut();
                if let (Some(callee), Some(methods)) = (callee, methods) {
                    methods.insert(name, callee);
                }
            }
            self.handed_on.len() - 1
        })))
    }

    fn slot_of(&mut self, name: &str) -> usize {
        place_of(&mut self.program.ivars, name)
    }

    fn assign(&mut self, target: Node<'l>, value: Expr, locals: &mut Locals<'l>) -> Expr {
        let name = target.name().unwrap_or_default();
        match target.kind() {
            Kind::Lvasgn => Expr::SetLocal(locals.assign(name), Box::new(value)),
            Kind::Ivasgn if self.may_set(name, locals) => self.set_ivar(name, value),
            kind => self.escape(target, format!("an assignment to `{}`", kind.name())),
        }
    }

    /// `a ||= b`, `a &&= b` and `a += b`.
    fn op_assign(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let Some(target) = node.lhs() else {
            return Expr::Nil;
        };
        let name = target.name().unwrap_or_default();
        if target.is_method("[]") {
            return self.op_assign_element(node, target, locals);
        }
        let old = match target.kind() {
            Kind::Lvasgn => Expr::Local(locals.assign(name)),
            Kind::Ivasgn if self.may_set(name, locals) => self.ivar(name),
            kind => return self.escape(node, format!("an assignment to `{}`", kind.name())),
        };
        let value = self.optional(node.rhs(), locals);
        match node.kind() {
            Kind::OrAsgn => Expr::Or(Box::new((old, self.assign(target, value, locals)))),
            Kind::AndAsgn => Expr::And(Box::new((old, self.assign(target, value, locals)))),
            _ => {
                let operator = node.operator().and_then(Method::named);
                let Some(operator) = operator else {
                    return self.escape(node, "an unusual assignment");
                };
                let value = method_call(old, operator, vec![value], self.place(node));
                self.assign(target, value, locals)
            }
        }
    }

    /// `a[b] ||= c`, where `a` and `b` are worked out once.
    fn op_assign_element(
        &mut self,
        node: Node<'l>,
        target: Node<'l>,
        locals: &mut Locals<'l>,
    ) -> Expr {
        let (None, Some(key), None) = (
            target.block_node(),
            target.first_argument(),
            target.arguments().nth(1),
        ) else {
            return self.escape(node, "an unusual assignment");
        };
        if let (Me::Module(module), true) = (self.me, node.kind() == Kind::OrAsgn)
            && is_memo(self.modules[module].node, target, node.rhs())
        {
            return self.optional(node.rhs(), locals);
        }
        let at = self.place(node);
        let (list, slot) = (locals.fresh(), locals.fresh());
        let mut parts = vec![
            Expr::SetLocal(list, Box::new(self.optional(target.receiver(), locals))),
            Expr::SetLocal(slot, Box::new(self.expr(key, locals))),
        ];
        let value = self.optional(node.rhs(), locals);
        let old = method_call(Expr::Local(list), Method::At, vec![Expr::Local(slot)], at);
        let set = |value| {
            let args = vec![Expr::Local(slot), value];
            method_call(Expr::Local(list), Method::SetAt, args, at)
        };
        let result = match node.kind() {
            Kind::OrAsgn => Expr::Or(Box::new((old, set(value)))),
            Kind::AndAsgn => Expr::And(Box::new((old, set(value)))),
            _ => match node.operator().and_then(Method::named) {
                Some(operator) => set(method_call(old, operator, vec![value], at)),
                None => return self.escape(node, "an unusual assignment"),
            },
        };
        parts.push(result);
        Expr::Seq(parts)
    }

    fn unpack(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let mut targets = Targets::default();
        for target in node.lhs().into_iter().flat_map(Node::children) {
            if let Err(escape) = self.target(target, &mut targets, locals) {
                return escape;
            }
        }
        let value = self.optional(node.rhs(), locals);
        Expr::Unpack(targets, Box::new(value), self.place(node))
    }

    fn case(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let subject = node.condition().map(|subject| {
            let value = self.expr(subject, locals);
            (locals.fresh(), value)
        });
        let slot = subject.as_ref().map(|(slot, _)| *slot);
        let mut result = self.optional(node.else_branch(), locals);
        let branches: Vec<Node<'l>> = node.when_branches().collect();
        // Later branches are nested in earlier ones, but each variable has to be
        // met in the order it is written.
        let mut lowered = Vec::new();
        for branch in branches {
            let mut test: Option<Expr> = None;
            for condition in branch.conditions() {
                let at = self.place(condition);
                let one = if condition.kind() == Kind::Splat {
                    // `*LIST` is every item, so any of these may match.
                    let list = self.optional(condition.first_child(), locals);
                    match slot {
                        Some(slot) => Expr::AnyCase(Box::new((list, Expr::Local(slot))), at),
                        None => self.escape(condition, "`when` with a splat"),
                    }
                } else {
                    let condition = self.expr(condition, locals);
                    match slot {
                        Some(slot) => {
                            method_call(condition, Method::CaseEq, vec![Expr::Local(slot)], at)
                        }
                        None => condition,
                    }
                };
                test = Some(match test {
                    Some(test) => Expr::Or(Box::new((test, one))),
                    None => one,
                });
            }
            let body = self.optional(branch.body(), locals);
            lowered.push((test.unwrap_or(Expr::False), body));
        }
        for (test, body) in lowered.into_iter().rev() {
            result = Expr::If(Box::new((test, body, result)));
        }
        match subject {
            Some((slot, value)) => Expr::Seq(vec![Expr::SetLocal(slot, Box::new(value)), result]),
            None => result,
        }
    }

    // --- calls ---

    /// What is between the parentheses.
    fn arguments(
        &mut self,
        node: Node<'l>,
        locals: &mut Locals<'l>,
    ) -> Result<Arguments<'l>, Expr> {
        let mut found = Arguments::default();
        for arg in node.arguments() {
            match arg.kind() {
                Kind::Hash if !arg.has_braces() || node.is_method("%") => {
                    let key = |pair: Node<'l>| {
                        let key = pair.key().filter(|key| key.kind() == Kind::Sym);
                        key.filter(|_| pair.kind() == Kind::Pair)
                            .and_then(Node::name)
                    };
                    let keys: Vec<Option<&str>> = arg.children().map(key).collect();
                    if keys.iter().all(Option::is_some) {
                        for (pair, key) in arg.children().zip(keys) {
                            let value = self.optional(pair.pair_value(), locals);
                            let key = key.unwrap_or_default().to_owned();
                            found.keywords.push((key, value));
                        }
                    } else if arg.children().all(|pair| pair.kind() == Kind::Pair) {
                        // `"a" => 1` is no keyword, and makes a hash of them all.
                        let pairs = self.pairs(arg, locals)?;
                        found.args.push(Expr::Hash(pairs, self.place(arg)));
                    } else {
                        return Err(self.escape(arg, format!("the arguments `{}`", arg.source())));
                    }
                }
                Kind::BlockPass => {
                    found.passed = Some(arg);
                }
                Kind::Splat => {
                    let list = self.optional(arg.first_child(), locals);
                    found
                        .args
                        .push(Expr::Splat(Box::new(list), self.place(arg)));
                }
                Kind::Kwsplat | Kind::ForwardedArgs | Kind::ForwardedRestarg => {
                    return Err(self.escape(arg, format!("the argument `{}`", arg.source())));
                }
                _ => {
                    let value = self.expr(arg, locals);
                    found.args.push(value);
                }
            }
        }
        Ok(found)
    }

    fn pairs(
        &mut self,
        hash: Node<'l>,
        locals: &mut Locals<'l>,
    ) -> Result<Vec<(Expr, Option<Expr>)>, Expr> {
        let mut pairs = Vec::new();
        for pair in hash.children() {
            match pair.kind() {
                Kind::Pair => {
                    let key = self.optional(pair.key(), locals);
                    let value = self.optional(pair.pair_value(), locals);
                    pairs.push((key, Some(value)));
                }
                Kind::Kwsplat => {
                    let other = self.optional(pair.first_child(), locals);
                    pairs.push((other, None));
                }
                _ => return Err(self.escape(pair, format!("`{}`", pair.source()))),
            }
        }
        Ok(pairs)
    }

    fn call(&mut self, node: Node<'l>, block: Option<Node<'l>>, locals: &mut Locals<'l>) -> Expr {
        let name = node.method_name().unwrap_or_default();
        let receiver = node.receiver();
        let is_own = receiver.is_none_or(|receiver| receiver.kind() == Kind::SelfRef);
        let Arguments {
            args,
            keywords,
            passed,
        } = match self.arguments(node, locals) {
            Ok(arguments) => arguments,
            Err(escape) => return escape,
        };
        let at = self.place(node);
        if name == "%" && !keywords.is_empty() && args.is_empty() && block.is_none() {
            let text = self.optional(receiver, locals);
            return Expr::Format(Box::new(text), args, keywords, at);
        }
        let given = match (block, passed) {
            (Some(block), _) => match self.block(block, locals) {
                Ok(block) => Some(Given::Block(block)),
                Err(escape) => return escape,
            },
            (None, Some(passed)) => match self.passed(passed, locals) {
                Ok(given) => Some(given),
                Err(escape) => return escape,
            },
            (None, None) => None,
        };
        if matches!(name, "public_send" | "send" | "__send__") {
            let is_plain = keywords.is_empty() && given.is_none() && locals.in_method;
            let receiver = match (self.class, is_own, self.me) {
                _ if !is_plain || node.kind() == Kind::Csend => {
                    return self.escape(node, format!("`{name}`"));
                }
                (_, true, Me::Module(_)) => return self.escape(node, format!("`{name}`")),
                (0, true, _) => None,
                (_, true, _) => Some(Box::new(Expr::Local(0))),
                _ => Some(Box::new(self.optional(receiver, locals))),
            };
            self.sends = true;
            if let [Expr::Str(name), ..] = &args[..]
                && !self.symbols.contains(name)
            {
                self.symbols.push(name.clone());
            }
            return Expr::Send(receiver, args, at);
        }
        let is_mine = is_own && self.has_self(self.me) && locals.in_method;
        if is_own && !(is_mine && self.member(name).is_none() && !is_everywhere(name)) {
            return self.own_call(node, name, args, keywords, given, locals);
        }
        if let Some(receiver) = receiver {
            if let Some(setting) = self.setting(node, receiver, locals) {
                return setting;
            }
            if let Some(class) = constant_name(receiver)
                && self.constant(&class).is_err()
            {
                return self.on_class(node, &class, args, keywords, given, locals);
            }
        }
        if name == "count"
            && args.is_empty()
            && given.is_none()
            && let Some(inner) = receiver.filter(|inner| inner.is_command("to_enum"))
            && let Some(called) = inner.first_argument().and_then(literal_name)
            && self.class == 0
            && inner.block_node().is_none()
        {
            return self.count_yields(inner, called, locals);
        }
        // `map.with_index { ... }` maps, and an enumerator here doesn't know.
        if name == "with_index"
            && let Some(inner) = receiver
            && let ("map", None) = (inner.method_name().unwrap_or_default(), inner.block_node())
            && !inner.has_arguments()
        {
            return Expr::Call(Box::new(Call {
                receiver: self.optional(inner.receiver(), locals),
                name: Name::Method(Method::MapWithIndex),
                text: name.into(),
                args,
                keywords,
                given,
                safe: false,
                at,
            }));
        }
        let Some(known) = self.name(name, args.is_empty()) else {
            // With what it is called on, when that is short enough to help.
            let source = receiver
                .map(Node::source)
                .filter(|source| source.len() < 40);
            let source = source.filter(|source| !source.contains('\n'));
            return self.escape(node, format!("`{}.{name}`", source.unwrap_or("...")));
        };
        Expr::Call(Box::new(Call {
            receiver: match is_mine {
                true => Expr::Local(0),
                false => self.optional(receiver, locals),
            },
            name: known,
            text: name.into(),
            args,
            keywords,
            given,
            safe: node.kind() == Kind::Csend,
            at,
        }))
    }

    /// `to_enum(:name, a).count`, for a method of the cop's own.
    fn count_yields(&mut self, node: Node<'l>, called: &str, locals: &mut Locals<'l>) -> Expr {
        let at = self.place(node);
        let Arguments {
            mut args,
            keywords,
            passed,
        } = match self.arguments(node, locals) {
            Ok(arguments) => arguments,
            Err(escape) => return escape,
        };
        let callee = match self.me {
            Me::Own(_) => self.callee(called),
            Me::Module(_) => None,
        };
        match callee {
            Some(Ok(callee)) if passed.is_none() => {
                args.remove(0);
                let given = Some(Box::new(Given::Tally));
                let call = Expr::Own(callee, args, keywords, given, at);
                Expr::CountYields(Box::new(call), at)
            }
            Some(Err(refusal)) => self.escape_as(refusal),
            _ => self.escape(node, "`to_enum`"),
        }
    }

    fn section(&mut self, section: Section) -> Expr {
        let sections = &mut self.program.sections;
        let known = sections.iter().position(|known| *known == section);
        Expr::Setting(known.unwrap_or_else(|| {
            sections.push(section);
            sections.len() - 1
        }))
    }

    /// A cop's name, which can be worked out before it runs.
    fn cop_named(&mut self, arg: Node<'l>) -> Option<String> {
        match arg.source() {
            "self.class.badge"
            | "self.class.cop_name"
            | "self.class"
            | "self"
            | "cop_name"
            | "name" => Some(cop_name(&self.modules[self.parts[0].chain[0]].path)),
            _ => match self.value(arg) {
                Ok(Const::Str(name)) => Some(name.into()),
                _ => None,
            },
        }
    }

    /// What is asked of `config`, as far as it is known beforehand.
    fn setting(
        &mut self,
        node: Node<'l>,
        receiver: Node<'l>,
        locals: &mut Locals<'l>,
    ) -> Option<Expr> {
        let is_default = receiver.is_method("default_configuration")
            && receiver
                .receiver()
                .and_then(constant_name)
                .is_some_and(|name| {
                    let path = format!("RuboCop::{}", name.trim_start_matches("RuboCop::"));
                    path == "RuboCop::ConfigLoader" && !matches!(self.find(&name), Named::Here(_))
                });
        if is_default && self.class == 0 && node.is_method("[]") {
            let arg = node.arguments().next()?;
            let name = self.cop_named(arg)?;
            return Some(self.section(Section::Default(name)));
        }
        let is_config = receiver.is_command("config") && !receiver.has_arguments()
            || receiver.kind() == Kind::Ivar && receiver.name() == Some("@config");
        if self.class != 0 || !is_config || !self.has_ivars(locals) {
            return None;
        }
        let mut args = node.arguments();
        let (arg, rest) = (args.next(), args.next());
        let name = arg.and_then(|arg| self.cop_named(arg));
        let section = match (node.method_name().unwrap_or_default(), name, rest) {
            ("for_badge", Some(_), None) if arg?.source() == "self.class.badge" => Section::Own,
            ("for_cop", Some(name), None) => Section::Cop(name),
            ("[]", Some(name), None) => Section::Raw(name),
            ("for_enabled_cop", Some(name), None) => Section::Enabled(name),
            ("for_all_cops", None, None) if arg.is_none() => Section::Raw("AllCops".into()),
            ("cop_enabled?", Some(name), None) => Section::IsEnabled(name),
            ("target_ruby_version", None, None) if arg.is_none() => Section::TargetRuby,
            ("target_rails_version", None, None) if arg.is_none() => Section::TargetRails,
            ("file_to_exclude?", _, None) if arg.is_some() => {
                let path = self.optional(arg, locals);
                let at = self.place(node);
                return Some(Expr::Static(Static::ExcludesFile, vec![path], at));
            }
            (name, ..) => return Some(self.escape(node, format!("`config.{name}`"))),
        };
        let is_all = section == Section::Raw("AllCops".into());
        let setting = self.section(section);
        // `for_all_cops` has an empty hash where there is nothing.
        let none = || Expr::Hash(Vec::new(), self.place(node));
        Some(match is_all {
            true => Expr::Or(Box::new((setting, none()))),
            false => setting,
        })
    }

    /// Calls of classes and modules, such as `Set.new([1])`.
    fn on_class(
        &mut self,
        node: Node<'l>,
        class: &str,
        mut args: Vec<Expr>,
        keywords: Vec<(String, Expr)>,
        given: Option<Given>,
        locals: &Locals<'l>,
    ) -> Expr {
        let at = self.place(node);
        let name = node.method_name().unwrap_or_default();
        let found = self.find(class);
        let path = match &found {
            Named::Here(module) => &*self.modules[*module].path,
            Named::Rubocop(path) => path,
            _ => "",
        };
        if let ("RuboCop::MagicComment", "parse", [_], None) = (path, name, &args[..], &given) {
            return Expr::Static(Static::ReadMagic, args, at);
        }
        let here = match &found {
            Named::Here(module) => std::slice::from_ref(module),
            Named::Several(modules) => modules,
            _ => &[],
        };
        let having: Vec<usize> = here
            .iter()
            .copied()
            .filter(|module| {
                let members = singletons(self.library, self.modules, *module);
                members.iter().any(|member| member.name == name)
            })
            .inspect(|module| self.modules.uses(*module))
            .collect();
        if let [module] = having[..] {
            return match self.function(module, name) {
                Some(Ok(callee)) => Expr::Own(callee, args, keywords, given.map(Box::new), at),
                Some(Err(refusal)) => self.escape_as(refusal),
                None => self.escape(node, format!("`{class}.{name}`")),
            };
        }
        if let Named::Here(module) = found {
            let is_new = name == "new" && self.modules[module].node.kind() == Kind::Class;
            return match is_new.then(|| self.class_at(module)) {
                Some(Ok(class)) => Expr::New(class, args, keywords, given.map(Box::new), at),
                Some(Err(refusal)) => self.escape_as(refusal),
                None => self.escape(node, format!("`{class}.{name}`")),
            };
        }
        let is_plain = matches!(found, Named::Unknown) && keywords.is_empty();
        if self.assignment(class).is_some()
            && let Err(why) = self.constant(class)
        {
            return self.escape(node, why);
        }
        let class = class.trim_start_matches("::");
        let has_splat = args.iter().any(|arg| matches!(arg, Expr::Splat(..)));
        let count = if has_splat { usize::MAX } else { args.len() };
        let to_set = |list| method_call(list, Method::ToSet, Vec::new(), at);
        match (class, name, count) {
            _ if !is_plain => self.escape(node, format!("`{class}.{name}`")),
            ("Hash", "new", 0) => Expr::NewHash(None, given.map(Box::new), at),
            ("Hash", "new", 1) if given.is_none() => {
                Expr::NewHash(Some(Box::new(args.remove(0))), None, at)
            }
            ("Set", "new", 1) if given.is_some() => {
                let mut all = method_call(args.remove(0), Method::Map, Vec::new(), at);
                if let Expr::Call(call) = &mut all {
                    call.given = given;
                }
                to_set(all)
            }
            _ if given.is_some() => self.escape(node, format!("`{class}.{name}`")),
            ("Regexp", "last_match", 0) if is_scanned(node) => {
                Expr::Static(Static::LastMatch, args, at)
            }
            ("Set", "[]", _) => {
                let item = |arg| match arg {
                    Expr::Splat(list, _) => Item::All(*list),
                    arg => Item::One(arg),
                };
                to_set(Expr::Array(args.into_iter().map(item).collect(), at))
            }
            ("Enumerable", "instance_methods", 0) => {
                Expr::Static(Static::EnumerableMethods, args, at)
            }
            ("Set", "new", 0) => to_set(Expr::Array(Vec::new(), at)),
            ("Set", "new", 1) => to_set(args.remove(0)),
            ("Parser::Source::Range", "new", 3) => Expr::Static(Static::NewRange, args, at),
            ("File", "basename", 1 | 2) => Expr::Static(Static::Basename, args, at),
            ("File", "dirname", 1) => Expr::Static(Static::Dirname, args, at),
            ("File", "extname", 1) => Expr::Static(Static::Extname, args, at),
            ("File", "join", _) => Expr::Static(Static::JoinPath, args, at),
            ("Module" | "Object", "new", 0) if !locals.in_method => Expr::Class(Class::Made(at)),
            ("Regexp", "new", 1) => Expr::Static(Static::NewRegexp, args, at),
            ("File", "expand_path", 1) => Expr::Static(Static::FullPath, args, at),
            ("Regexp", "escape", 1) => Expr::Static(Static::EscapeRegexp, args, at),
            _ => self.escape(node, format!("`{class}.{name}`")),
        }
    }

    /// Whether this calls RuboCop's own method, which every version has had.
    fn is_from(&self, module: &str, name: &str) -> bool {
        let parts = self.parts();
        self.member(name).is_some_and(|index| {
            let home = parts.members[index].home;
            self.modules[home].path == module
        })
    }

    /// A call without a receiver.
    fn own_call(
        &mut self,
        node: Node<'l>,
        name: &str,
        mut args: Vec<Expr>,
        mut keywords: Vec<(String, Expr)>,
        given: Option<Given>,
        locals: &mut Locals<'l>,
    ) -> Expr {
        let at = self.place(node);
        if !locals.in_method {
            if let ("lambda", Some(Given::Send(call))) = (name, &given)
                && let Name::HasKind(kinds) = call.name
            {
                self.program.constants.push(Const::OfKind(kinds));
                return Expr::Constant(self.program.constants.len() - 1);
            }
            return self.escape(node, format!("`{name}`"));
        }
        if name == "leading_comment_lines"
            && args.is_empty()
            && self.is_from("RuboCop::Cop::FrozenStringLiteral", name)
        {
            self.program.wants_tokens = true;
            return Expr::Static(Static::LeadingLines, args, at);
        }
        if name == "begins_its_line?" && args.len() == 1 && self.is_from("RuboCop::Cop::Util", name)
        {
            return Expr::Static(Static::BeginsLine, args, at);
        }
        let callee = match self.me {
            Me::Own(_) => self.callee(name),
            Me::Module(module) => self.function(module, name),
        };
        match callee {
            Some(Ok(callee)) => {
                let given = given.map(Box::new);
                if self.has_self(self.me) {
                    args.insert(0, Expr::Local(0));
                }
                return Expr::Own(callee, args, keywords, given, at);
            }
            Some(Err(refusal)) => return self.escape_as(refusal),
            None => {}
        }
        let is_cop = self.class == 0 && matches!(self.me, Me::Own(_));
        if !is_cop && !is_everywhere(name) {
            return self.escape(node, format!("`{name}`"));
        }
        let mut take = |key: &str| {
            let index = keywords.iter().position(|(known, _)| known == key)?;
            Some(keywords.remove(index).1)
        };
        match (name, args.len()) {
            ("add_offense", 1) => {
                let (message, severity) = (take("message"), take("severity"));
                if !keywords.is_empty() {
                    return self.escape(node, "the arguments of `add_offense`");
                }
                Expr::AddOffense(Box::new(AddOffense {
                    at: args.remove(0),
                    message,
                    severity,
                    fix: given,
                    place: at,
                }))
            }
            ("format" | "sprintf", 1..) if given.is_none() => {
                let text = Box::new(args.remove(0));
                Expr::Format(text, args, keywords, at)
            }
            ("processed_source", 0) => Expr::Source,
            ("cop_config", 0) => self.section(Section::Own),
            // With one, the whole project goes to RuboCop.
            ("project_index", 0) => Expr::Nil,
            ("target_ruby_version", 0) => self.section(Section::TargetRuby),
            ("target_rails_version", 0) => self.section(Section::TargetRails),
            ("cop_name" | "name", 0) => {
                let name = cop_name(&self.modules[self.parts[0].chain[0]].path);
                Expr::Str(name)
            }
            ("active_support_extensions_enabled?", 0) => {
                let all = self.section(Section::Raw("AllCops".into()));
                let option = vec![Expr::Str("ActiveSupportExtensionsEnabled".into())];
                method_call(all, Method::At, option, at)
            }
            ("s", 2) if matches!(&args[0], Expr::Sym(kind) if kind == "lvar") => {
                args.remove(0);
                Expr::Static(Static::NewLvar, args, at)
            }
            ("method", 1) => match &args[0] {
                Expr::Sym(called) => match self.callee(&called.clone()) {
                    Some(Ok(callee)) => Expr::Lambda(Box::new(Given::Own(callee))),
                    Some(Err(refusal)) => self.escape_as(refusal),
                    None => self.escape(node, "`method`"),
                },
                _ => self.escape(node, "`method`"),
            },
            ("string_literals_frozen_by_default?", 0) => {
                let all = self.section(Section::Raw("AllCops".into()));
                let option = vec![Expr::Str("StringLiteralsFrozenByDefault".into())];
                method_call(all, Method::At, option, at)
            }
            ("config_to_allow_offenses=", 1)
                if node.source().ends_with("= { 'Enabled' => false }") =>
            {
                Expr::NoStyle
            }
            ("block_given?", 0) => Expr::BlockGiven,
            ("Array", 1) => Expr::Static(Static::ToArray, args, at),
            ("Integer", 1) => Expr::Static(Static::ToInteger, args, at),
            ("begins_its_line?", 1) => Expr::Static(Static::BeginsLine, args, at),
            ("ignore_node", 1) => Expr::IgnoreNode(Box::new(args.remove(0)), at),
            ("ignored_node?", 1) => Expr::IsIgnored(Box::new(args.remove(0)), at),
            ("part_of_ignored_node?", 1) => Expr::PartOfIgnored(Box::new(args.remove(0)), at),
            _ => self.escape(node, format!("`{name}`")),
        }
    }

    /// `&:name`, `&method(:name)` and `&block`.
    fn passed(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Result<Given, Expr> {
        let arg = node.first_child();
        if let Some(name) = arg
            .filter(|arg| arg.kind() == Kind::Sym)
            .and_then(Node::name)
            && let Some(known) = self.name(name, true)
        {
            return Ok(Given::Send(Box::new(bare_call(
                known,
                name,
                self.place(node),
            ))));
        }
        if let Some(call) = arg.filter(|arg| arg.is_command("method"))
            && let Some(name) = call.first_argument().and_then(Node::name)
            && self.class == 0
            && let Some(Ok(callee)) = self.callee(name)
        {
            return Ok(Given::Own(callee));
        }
        if let Some(arg) = arg.filter(|arg| matches!(arg.kind(), Kind::Lvar | Kind::Nil)) {
            return Ok(Given::Value(Box::new(self.expr(arg, locals))));
        }
        Err(self.escape(node, format!("`{}`", node.source())))
    }

    /// One with at most one parameter, as more of them take an array apart in a
    /// block and not in a lambda.
    fn anything(&mut self) -> usize {
        self.program.constants.push(Const::Anything);
        self.program.constants.len() - 1
    }

    fn lambda(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let jumps = |node: Node<'_>| matches!(node.kind(), Kind::Return | Kind::Break);
        let body = node.body();
        if !locals.in_method
            && body.is_some_and(|body| body.kind() == Kind::True)
            && node.arguments().count() == 1
        {
            return Expr::Constant(self.anything());
        }
        if !locals.in_method || body.is_some_and(|body| body.each_node().any(jumps)) {
            return self.escape(node, "`lambda`");
        }
        match self.block(node, locals) {
            Ok(mut block) => {
                let is_plain = match &block.params {
                    Params::Whole(_) => true,
                    Params::Each(targets) => {
                        targets.rest.is_none() && targets.before.len() + targets.after.len() <= 1
                    }
                };
                if !is_plain {
                    return self.escape(node, "`lambda` with several parameters");
                }
                block.is_lambda = true;
                Expr::Lambda(Box::new(Given::Block(block)))
            }
            Err(escape) => escape,
        }
    }

    fn block(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Result<Block, Expr> {
        locals.scopes.push(Vec::new());
        let was_in_block = std::mem::replace(&mut locals.in_block, true);
        let was_in_loop = std::mem::replace(&mut locals.in_loop, false);
        let block = self.block_params(node, locals).map(|params| {
            let after = locals.slots;
            // `|a; b|`
            let own = node.args().into_iter().flat_map(Node::children);
            for own in own.filter(|param| param.kind() == Kind::Shadowarg) {
                locals.declare(own.name().unwrap_or_default());
            }
            let body = self.optional(node.body(), locals);
            Block {
                params,
                locals: (after..locals.slots).collect(),
                body,
                is_lambda: false,
            }
        });
        locals.in_block = was_in_block;
        locals.in_loop = was_in_loop;
        locals.scopes.pop();
        block
    }

    fn block_params(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Result<Params, Expr> {
        let count = match node.kind() {
            Kind::Itblock => return Ok(Params::Whole(locals.declare("it"))),
            Kind::Numblock => node.slots().nth(1),
            _ => None,
        };
        match count {
            Some(crate::tree::Slot::Value(Literal::Int(1))) => {
                return Ok(Params::Whole(locals.declare("_1")));
            }
            Some(crate::tree::Slot::Value(Literal::Int(count @ 2..=9))) => {
                const NAMES: [&str; 9] = ["_1", "_2", "_3", "_4", "_5", "_6", "_7", "_8", "_9"];
                let names = NAMES.iter().take(count as usize);
                return Ok(Params::Each(Targets {
                    before: names
                        .map(|name| Target::Local(locals.declare(name)))
                        .collect(),
                    ..Targets::default()
                }));
            }
            Some(_) => return Err(self.escape(node, "an unusual block")),
            None => {}
        }
        let args = node.args();
        let params = args.into_iter().flat_map(Node::children);
        let params = params.filter(|param| param.kind() != Kind::Shadowarg);
        let params: Vec<Node<'l>> = params.collect();
        // `|a,|` takes an array apart, and the tree doesn't tell.
        if let (Some(args), [param]) = (args, &params[..]) {
            let after = (param.span().end - args.span().start) as usize;
            if args.source()[after..].contains(',') {
                if param.kind() != Kind::Arg {
                    return Err(self.escape(args, "an unusual block parameter"));
                }
                let name = param.name().unwrap_or_default();
                return Ok(Params::Each(Targets {
                    before: vec![Target::Local(locals.declare(name))],
                    rest: Some(None),
                    after: Vec::new(),
                }));
            }
        }
        let signature = self.signature(params, locals)?;
        let only_targets = signature.optional.is_empty()
            && !signature.takes_keywords()
            && signature.block.is_none();
        if !only_targets {
            return Err(self.escape(node, "an unusual block parameter"));
        }
        Ok(Params::Each(signature.targets))
    }
}

#[derive(Default)]
struct Arguments<'l> {
    args: Vec<Expr>,
    keywords: Vec<(String, Expr)>,
    /// `&block`
    passed: Option<Node<'l>>,
}

/// A call of a method without arguments, on something still to be said.
fn bare_call(name: Name, text: &str, at: Place) -> Call {
    Call {
        receiver: Expr::Nil,
        name,
        text: text.into(),
        args: Vec::new(),
        keywords: Vec::new(),
        given: None,
        safe: false,
        at,
    }
}

fn method_call(receiver: Expr, method: Method, args: Vec<Expr>, at: Place) -> Expr {
    Expr::Call(Box::new(Call {
        receiver,
        name: Name::Method(method),
        text: method.name().into(),
        args,
        keywords: Vec::new(),
        given: None,
        safe: false,
        at,
    }))
}

/// Whether `Regexp.last_match` is what a `scan` has just found: it is in the block, and
/// nothing else there matches.
fn is_scanned(node: Node<'_>) -> bool {
    const MATCHING: [&str; 9] = [
        "=~", "match", "scan", "sub", "gsub", "split", "index", "===", "[]",
    ];
    let block = node.ancestors().find(|node| node.kind().is_any_block());
    let matches = |node: Node<'_>| {
        node.kind() == Kind::MatchWithLvasgn || MATCHING.iter().any(|name| node.is_method(name))
    };
    block.is_some_and(|block| {
        block.send_node().is_some_and(|call| call.is_method("scan"))
            && !block
                .body()
                .is_some_and(|body| body.each_node().any(matches))
    })
}

/// `return @x if defined?(@x)` at the start of a method.
fn is_remembered(node: Node<'_>) -> bool {
    let same = |a: Option<Node<'_>>, b: Option<Node<'_>>| match (a, b) {
        (Some(a), Some(b)) => a.kind() == Kind::Ivar && a.same_code(b),
        _ => false,
    };
    let condition = node.parent().filter(|parent| parent.kind() == Kind::If);
    condition.is_some_and(|condition| {
        let result = condition.place(1).filter(|yes| yes.kind() == Kind::Return);
        let first = condition.parent().and_then(Node::first_child);
        let body = condition.parent().filter(|body| body.kind() == Kind::Begin);
        same(result.and_then(Node::first_child), node.first_child())
            && first.is_some_and(|first| first.is(condition))
            && body
                .and_then(Node::parent)
                .is_some_and(|def| def.kind() == Kind::Def)
    })
}

/// Ruby's own, in every object.
fn is_everywhere(name: &str) -> bool {
    matches!(
        name,
        "block_given?" | "format" | "sprintf" | "Array" | "Integer"
    )
}

/// The place of a name in a list that grows.
fn place_of(names: &mut Vec<String>, name: &str) -> usize {
    let known = names.iter().position(|known| known == name);
    known.unwrap_or_else(|| {
        names.push(name.to_owned());
        names.len() - 1
    })
}

/// Whether `@known[key] ||= value` only saves time, as the value comes from
/// nothing but the key, and nothing else uses the hash.
fn is_memo(module: Node<'_>, target: Node<'_>, value: Option<Node<'_>>) -> bool {
    let (Some(hash), Some(key), Some(value)) = (target.receiver(), target.first_argument(), value)
    else {
        return false;
    };
    let is_empty_hash = |node: Node<'_>| {
        let value = node.rhs();
        value.is_some_and(|value| value.kind() == Kind::Hash && value.first_child().is_none())
    };
    let uses = module.each_node().filter(|node| {
        matches!(node.kind(), Kind::Ivar | Kind::Ivasgn) && node.name() == hash.name()
    });
    let mut others = uses.filter(|node| !node.is(hash));
    hash.kind() == Kind::Ivar
        && key.kind() == Kind::Lvar
        && others.all(|node| node.kind() == Kind::Ivasgn && is_empty_hash(node))
        && value.each_node().all(|node| match node.kind() {
            Kind::Lvar => node.name() == key.name(),
            Kind::Send => node.receiver().is_some(),
            Kind::Str | Kind::Sym | Kind::Regexp | Kind::Regopt => true,
            _ => false,
        })
}

/// What a method's name means, if it is one that we have.
pub(super) fn named(name: &str, is_bare: bool) -> Option<Name> {
    if let Some(kinds) = asked_type(name) {
        return is_bare.then_some(Name::HasKind(kinds));
    }
    if let Some(method) = Method::named(name) {
        return Some(Name::Method(method));
    }
    let kinds = nodes_with(name);
    let is_predicate = is_bare && name.ends_with('?') && is_predicate(name);
    if !is_predicate || kinds == super::facts::Kinds::default() {
        return None;
    }
    let pattern = Pattern::parse(name).ok()?;
    let knows = pattern.needs().is_empty();
    knows.then(|| Name::Asks(name.into(), Box::new(pattern), kinds))
}

/// Whether a pattern calls `#name`, rather than taking a `%name`.
fn calls(pattern: &str, name: &str) -> bool {
    let after = |rest: &str| {
        !rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '?' | '!' | '.'))
    };
    let mut found = pattern.match_indices('#');
    found.any(|(at, _)| pattern[at + 1..].strip_prefix(name).is_some_and(after))
}

/// The predicate that a pattern hands `%name` or the constant `name` to, as in
/// `equal?(%1)`. It is `equal?` only if the pattern does nothing else with it.
fn is_for_predicate<'t>(pattern: &'t str, name: &str) -> Option<&'t str> {
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | ':');
    let uses = pattern.match_indices(name).filter(|(at, _)| {
        let (before, after) = (&pattern[..*at], &pattern[at + name.len()..]);
        !before.ends_with(is_word) && !after.starts_with(is_word)
    });
    let mut found = Vec::new();
    for (at, _) in uses {
        let before = &pattern[..at];
        let call = before
            .rfind('(')
            .filter(|open| !before[*open..].contains(')'));
        found.push(call.and_then(|open| {
            let is_call = |c: char| is_word(c) || matches!(c, '?' | '#' | '.');
            let start = before[..open].trim_end_matches(is_call).len();
            let asked = &before[start..open];
            (asked.ends_with('?') && !asked.starts_with('#')).then_some(asked)
        }));
    }
    let asked = found.iter().copied().flatten().next()?;
    match asked == "equal?" && found.contains(&None) {
        true => Some("equal? and more"),
        false => found
            .into_iter()
            .flatten()
            .find(|asked| *asked != "equal?")
            .or(Some(asked)),
    }
}
