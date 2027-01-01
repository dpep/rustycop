//! From a cop's syntax tree to what `run` can run. What it can't is an
//! `Escape` at that place, so that only the files that get there need Ruby.

use super::facts::{asked_type, nodes_with};
use super::ir::{
    AddOffense, Block, Call, Callee, Class, Expr, Given, Item, Matcher, Method as Compiled, Name,
    Params, Place, Program, Refusal, Supply,
};
use super::methods::Method;
use super::read::{Library, Member, MemberKind, Module, Parts, statements};
use super::regex::Regex;
use super::value::Const;
use crate::pattern::Pattern;
use crate::tree::{Kind, Literal, Node};
use rustc_hash::FxHashMap;

/// A constant found: its index, or why it has no value.
type Constant = Result<usize, String>;

pub(super) struct Lowerer<'x, 'l> {
    library: &'l Library,
    modules: &'x [Module<'l>],
    cop: &'x Module<'l>,
    parts: &'x Parts<'l>,
    pub(super) program: Program,
    /// By the place of their definition.
    callees: FxHashMap<usize, Callee>,
    constants: FxHashMap<String, Constant>,
    /// Methods whose body is still to be read, by their index in the program.
    waiting: Vec<(usize, Node<'l>)>,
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

impl<'x, 'l> Lowerer<'x, 'l> {
    pub(super) fn new(
        library: &'l Library,
        modules: &'x [Module<'l>],
        cop: &'x Module<'l>,
        parts: &'x Parts<'l>,
    ) -> Self {
        let program = Program {
            files: library.files.iter().map(|file| file.path.clone()).collect(),
            corrects: parts.corrects,
            ..Program::default()
        };
        Self {
            library,
            modules,
            cop,
            parts,
            program,
            callees: FxHashMap::default(),
            constants: FxHashMap::default(),
            waiting: Vec::new(),
        }
    }

    fn place(&self, node: Node<'_>) -> Place {
        self.library.place(self.cop.file, node)
    }

    fn escape(&mut self, node: Node<'_>, what: impl Into<String>) -> Expr {
        let refusal = self.program.refusal(self.place(node), what);
        if !self.program.escapes.contains(&refusal) {
            self.program.escapes.push(refusal.clone());
        }
        Expr::Escape(Box::new(refusal))
    }

    // --- members ---

    fn member(&self, name: &str) -> Option<(usize, &'x Member<'l>)> {
        let parts: &'x Parts<'l> = self.parts;
        parts
            .members
            .iter()
            .enumerate()
            .find(|(_, member)| member.name == name)
    }

    /// The method or matcher of this name, read if it wasn't yet.
    ///
    /// # Errors
    /// For a pattern that we can't use.
    pub(super) fn callee(&mut self, name: &str) -> Option<Result<Callee, Refusal>> {
        let (index, member) = self.member(name)?;
        if let Some(callee) = self.callees.get(&index) {
            return Some(Ok(*callee));
        }
        let callee = match member.kind {
            MemberKind::Method(node) => {
                let index = self.program.methods.len();
                let params = node.args().map_or(0, |args| args.children().count());
                self.program.methods.push(Compiled {
                    name: member.name.clone(),
                    params,
                    slots: 0,
                    body: Expr::Nil,
                    at: member.at,
                });
                self.waiting.push((index, node));
                Callee::Method(index)
            }
            MemberKind::Matcher(pattern, search) => {
                let index = self.program.matchers.len();
                match self.matcher(member, pattern, search) {
                    Ok(matcher) => self.program.matchers.push(matcher),
                    Err(what) => return Some(Err(self.program.refusal(member.at, what))),
                }
                Callee::Matcher(index)
            }
        };
        self.callees.insert(index, callee);
        // After it is known, because a helper may call the matcher again.
        if let Callee::Matcher(index) = callee
            && let Err(refusal) = self.supply(index)
        {
            return Some(Err(refusal));
        }
        Some(Ok(callee))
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
        for need in needs {
            let is_call = calls(&text, &need);
            let supply = if is_call {
                match self.callee(&need) {
                    Some(callee) => Supply::Method(callee?),
                    None => {
                        let what = format!("`#{need}` in the pattern of `{name}`");
                        return Err(self.program.refusal(at, what));
                    }
                }
            } else if let Ok(number) = need.parse::<usize>() {
                let positional = &mut self.program.matchers[index].positional;
                *positional = number.max(*positional);
                Supply::Positional(number - 1)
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
        while let Some((index, node)) = self.waiting.pop() {
            let mut locals = Locals {
                in_method: true,
                scopes: vec![Vec::new()],
                ..Locals::default()
            };
            let params: Vec<Node<'l>> = node.args().into_iter().flat_map(Node::children).collect();
            let unusual = params.iter().find(|param| param.kind() != Kind::Arg);
            let body = if let Some(param) = unusual
                && !node.is_method("initialize")
            {
                let what = format!("the parameter `{}`", param.source());
                self.escape(*param, what)
            } else {
                for param in &params {
                    locals.declare(param.name().unwrap_or_default());
                }
                self.optional(node.body(), &mut locals)
            };
            let method = &mut self.program.methods[index];
            method.slots = locals.slots;
            method.body = body;
        }
    }

    /// The `initialize` of a cop, without its `super`. `Err` for one that does
    /// something with its arguments.
    pub(super) fn initializer(&mut self) -> Result<Option<usize>, Refusal> {
        let Some((_, member)) = self.member("initialize") else {
            return Ok(None);
        };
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
            params: 0,
            slots: locals.slots,
            body,
            at: member.at,
        });
        Ok(Some(self.program.methods.len() - 1))
    }

    // --- constants ---

    /// What a constant holds, looked up from inside the cop.
    pub(super) fn constant(&mut self, name: &str) -> Constant {
        if let Some(known) = self.constants.get(name) {
            return known.clone();
        }
        let missing = Err(format!("the constant `{name}`"));
        self.constants.insert(name.to_owned(), missing.clone());
        let found = match self.assignment(name) {
            Some(value) => match self.value(value) {
                Ok(value) => {
                    self.program.constants.push(value);
                    Ok(self.program.constants.len() - 1)
                }
                Err(what) => Err(format!("`{name}`, made with {what}")),
            },
            None => missing,
        };
        self.constants.insert(name.to_owned(), found.clone());
        found
    }

    pub(super) fn has_constant(&self, name: &str) -> bool {
        self.assignment(name).is_some()
    }

    /// Where the value of a constant is written.
    fn assignment(&self, name: &str) -> Option<Node<'l>> {
        if name.contains("::") {
            return None;
        }
        for outer in &self.cop.nesting {
            let modules = self.modules.iter().filter(|module| module.path == *outer);
            let mut values = Vec::new();
            for module in modules.filter(|module| module.file == self.cop.file) {
                let written = statements(module.node.body()).into_iter().filter(|node| {
                    node.kind() == Kind::Casgn
                        && node.name() == Some(name)
                        && node.namespace().is_none()
                });
                values.extend(written.map(Node::rhs));
            }
            match values[..] {
                [] => {}
                [value] => return value,
                _ => return None,
            }
            // RuboCop's own modules have constants that we don't see.
            if outer.starts_with("RuboCop") && *outer != self.cop.path {
                return None;
            }
        }
        None
    }

    /// Works out a constant expression.
    fn value(&mut self, node: Node<'l>) -> Result<Const, String> {
        let mut locals = Locals {
            scopes: vec![Vec::new()],
            ..Locals::default()
        };
        // What can't be read here is no escape of the cop, until it is used.
        let escapes = self.program.escapes.len();
        let expr = self.expr(node, &mut locals);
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
                Some(Literal::Str(text)) => Expr::Str(text.into()),
                _ => self.escape(node, "an unusual literal"),
            },
            Kind::Sym => match node.name() {
                Some(name) => Expr::Sym(name.into()),
                None => self.escape(node, "an unusual literal"),
            },
            Kind::Dstr => Expr::Join(self.all(node.children(), locals), at),
            Kind::Dsym => {
                let text = Expr::Join(self.all(node.children(), locals), at);
                method_call(text, Method::ToSym, Vec::new(), at)
            }
            Kind::Regexp => self.regexp(node),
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
            Kind::Const => {
                let name = node.const_name().unwrap_or_default();
                if let Some(class) = Class::named(&name)
                    && self.assignment(&name).is_none()
                {
                    return Expr::Class(class);
                }
                match self.constant(&name) {
                    Ok(index) => Expr::Constant(index),
                    Err(what) => self.escape(node, what),
                }
            }
            Kind::Lvar => match node.name().and_then(|name| locals.find(name)) {
                Some(slot) => Expr::Local(slot),
                None => self.escape(node, "a variable that isn't set"),
            },
            Kind::Ivar if locals.in_method => Expr::Ivar(self.ivar(node)),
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
            Kind::Begin => {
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
                let body = self.optional(node.body(), locals);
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
                    Kind::Next if locals.in_block => Expr::Next(value),
                    Kind::Break if locals.in_block => Expr::Break(value),
                    _ => self.escape(node, "a jump out of nowhere"),
                }
            }
            Kind::Send | Kind::Csend => self.call(node, None, locals),
            Kind::Block | Kind::Numblock | Kind::Itblock => match node.send_node() {
                Some(send) if send.kind().is_call() => self.call(send, Some(node), locals),
                _ => self.escape(node, "a block of `super`"),
            },
            Kind::Zsuper | Kind::Super => self.escape(node, "`super`"),
            kind => self.escape(node, format!("`{}`", kind.name())),
        }
    }

    fn regexp(&mut self, node: Node<'l>) -> Expr {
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
                        _ => return self.escape(node, "a regexp with a part that is worked out"),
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

    fn ivar(&mut self, node: Node<'l>) -> usize {
        let name = node.name().unwrap_or_default();
        let ivars = &mut self.program.ivars;
        if let Some(index) = ivars.iter().position(|known| known == name) {
            return index;
        }
        ivars.push(name.to_owned());
        ivars.len() - 1
    }

    fn assign(&mut self, target: Node<'l>, value: Expr, locals: &mut Locals<'l>) -> Expr {
        let name = target.name().unwrap_or_default();
        match target.kind() {
            Kind::Lvasgn => Expr::SetLocal(locals.assign(name), Box::new(value)),
            Kind::Ivasgn if locals.in_method => Expr::SetIvar(self.ivar(target), Box::new(value)),
            kind => self.escape(target, format!("an assignment to `{}`", kind.name())),
        }
    }

    /// `a ||= b`, `a &&= b` and `a += b`.
    fn op_assign(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let Some(target) = node.lhs() else {
            return Expr::Nil;
        };
        let name = target.name().unwrap_or_default();
        let old = match target.kind() {
            Kind::Lvasgn => Expr::Local(locals.assign(name)),
            Kind::Ivasgn if locals.in_method => Expr::Ivar(self.ivar(target)),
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

    fn unpack(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Expr {
        let mut slots = Vec::new();
        for target in node.lhs().into_iter().flat_map(Node::children) {
            if target.kind() != Kind::Lvasgn {
                return self.escape(node, "an assignment to several unusual targets");
            }
            slots.push(locals.assign(target.name().unwrap_or_default()));
        }
        let value = self.optional(node.rhs(), locals);
        Expr::Unpack(slots, Box::new(value), self.place(node))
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
                    self.escape(condition, "`when` with a splat")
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

    fn call(&mut self, node: Node<'l>, block: Option<Node<'l>>, locals: &mut Locals<'l>) -> Expr {
        let name = node.method_name().unwrap_or_default();
        let receiver = node.receiver();
        let is_own = receiver.is_none_or(|receiver| receiver.kind() == Kind::SelfRef);
        // `!` and `&.` aside, arguments are plain, a block, or keywords.
        let mut args = Vec::new();
        let mut keywords = Vec::new();
        let mut passed = None;
        for arg in node.arguments() {
            match arg.kind() {
                Kind::Hash if !arg.has_braces() || name == "%" => {
                    for pair in arg.children() {
                        let key = pair.key().filter(|key| key.kind() == Kind::Sym);
                        let (Some(key), Kind::Pair) = (key.and_then(Node::name), pair.kind())
                        else {
                            return self.escape(node, format!("the arguments of `{name}`"));
                        };
                        let value = self.optional(pair.pair_value(), locals);
                        keywords.push((key.to_owned(), value));
                    }
                }
                Kind::BlockPass => passed = Some(arg),
                Kind::Splat | Kind::Kwsplat | Kind::ForwardedArgs => {
                    return self.escape(node, format!("`{}` given to `{name}`", arg.source()));
                }
                _ => args.push(self.expr(arg, locals)),
            }
        }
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
            (None, Some(passed)) => match self.passed(passed) {
                Ok(given) => Some(given),
                Err(escape) => return escape,
            },
            (None, None) => None,
        };
        if is_own {
            return self.own_call(node, name, args, keywords, given, locals);
        }
        if let Some(receiver) = receiver
            && let Some(known) = self.on_constant(node, receiver, name, &mut args)
        {
            return known;
        }
        let Some(known) = named(name, args.is_empty()) else {
            // With what it is called on, when that is short enough to help.
            let source = receiver
                .map(Node::source)
                .filter(|source| source.len() < 40);
            let source = source.filter(|source| !source.contains('\n'));
            return self.escape(node, format!("`{}.{name}`", source.unwrap_or("...")));
        };
        Expr::Call(Box::new(Call {
            receiver: self.optional(receiver, locals),
            name: known,
            args,
            keywords,
            given,
            safe: node.kind() == Kind::Csend,
            at,
        }))
    }

    /// Calls of classes, such as `Set.new([1])`.
    fn on_constant(
        &mut self,
        node: Node<'l>,
        receiver: Node<'l>,
        name: &str,
        args: &mut Vec<Expr>,
    ) -> Option<Expr> {
        if receiver.kind() != Kind::Const {
            return None;
        }
        let class = receiver.const_name()?;
        let at = self.place(node);
        let set = class.trim_start_matches("::") == "Set" && self.assignment("Set").is_none();
        let list = match (set, name, args.len()) {
            (true, "[]", _) => {
                let items = args.drain(..).map(Item::One).collect();
                Expr::Array(items, at)
            }
            (true, "new", 0) => Expr::Array(Vec::new(), at),
            (true, "new", 1) => args.remove(0),
            _ => {
                if self.constant(&class).is_ok() {
                    return None;
                }
                return Some(self.escape(node, format!("`{}.{name}`", receiver.source())));
            }
        };
        Some(method_call(list, Method::ToSet, Vec::new(), at))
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
            return self.escape(node, format!("`{name}`"));
        }
        match self.callee(name) {
            Some(Ok(callee)) => {
                if let Callee::Method(index) = callee {
                    let method = &self.program.methods[index];
                    if given.is_some() || !keywords.is_empty() || method.params != args.len() {
                        return self.escape(node, format!("the arguments of `{name}`"));
                    }
                }
                let given = given.map(Box::new);
                return Expr::Own(callee, args, keywords, given, at);
            }
            Some(Err(refusal)) => {
                if !self.program.escapes.contains(&refusal) {
                    self.program.escapes.push(refusal.clone());
                }
                return Expr::Escape(Box::new(refusal));
            }
            None => {}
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
            ("ignore_node", 1) => Expr::IgnoreNode(Box::new(args.remove(0)), at),
            ("part_of_ignored_node?", 1) => Expr::PartOfIgnored(Box::new(args.remove(0)), at),
            _ => self.escape(node, format!("`{name}`")),
        }
    }

    /// `&:name` and `&method(:name)`.
    fn passed(&mut self, node: Node<'l>) -> Result<Given, Expr> {
        let arg = node.first_child();
        if let Some(name) = arg
            .filter(|arg| arg.kind() == Kind::Sym)
            .and_then(Node::name)
            && let Some(known) = named(name, true)
        {
            return Ok(Given::Send(Box::new(Call {
                receiver: Expr::Nil,
                name: known,
                args: Vec::new(),
                keywords: Vec::new(),
                given: None,
                safe: false,
                at: self.place(node),
            })));
        }
        if let Some(call) = arg.filter(|arg| arg.is_command("method"))
            && let Some(name) = call.first_argument().and_then(Node::name)
            && let Some(Ok(callee)) = self.callee(name)
        {
            return Ok(Given::Own(callee));
        }
        Err(self.escape(node, format!("`{}`", node.source())))
    }

    fn block(&mut self, node: Node<'l>, locals: &mut Locals<'l>) -> Result<Block, Expr> {
        let first = locals.slots;
        locals.scopes.push(Vec::new());
        let was_in_block = std::mem::replace(&mut locals.in_block, true);
        let params = match node.kind() {
            Kind::Itblock => Params::Whole(locals.declare("it")),
            Kind::Numblock => match node.slots().nth(1) {
                Some(crate::tree::Slot::Value(Literal::Int(1))) => {
                    Params::Whole(locals.declare("_1"))
                }
                Some(crate::tree::Slot::Value(Literal::Int(count @ 2..=9))) => {
                    const NAMES: [&str; 9] = ["_1", "_2", "_3", "_4", "_5", "_6", "_7", "_8", "_9"];
                    let names = NAMES.iter().take(count as usize);
                    Params::Each(names.map(|name| locals.declare(name)).collect())
                }
                _ => return Err(self.escape(node, "an unusual block")),
            },
            _ => {
                let args = node.args();
                let params: Vec<Node<'l>> = args.into_iter().flat_map(Node::children).collect();
                let unusual = params.iter().find(|param| param.kind() != Kind::Arg);
                if let Some(param) = unusual {
                    let what = format!("the block parameter `{}`", param.source());
                    return Err(self.escape(*param, what));
                }
                // `|a,|` takes an array apart, and the tree doesn't tell.
                if let (Some(args), [_]) = (args, &params[..])
                    && args.source().contains(',')
                {
                    return Err(self.escape(args, "an unusual block parameter"));
                }
                let names = params.iter().map(|param| param.name().unwrap_or_default());
                Params::Each(names.map(|name| locals.declare(name)).collect())
            }
        };
        let given = match &params {
            Params::Whole(_) => 1,
            Params::Each(slots) => slots.len(),
        };
        let body = self.optional(node.body(), locals);
        locals.in_block = was_in_block;
        locals.scopes.pop();
        Ok(Block {
            params,
            locals: (first + given..locals.slots).collect(),
            body,
        })
    }
}

fn method_call(receiver: Expr, method: Method, args: Vec<Expr>, at: Place) -> Expr {
    Expr::Call(Box::new(Call {
        receiver,
        name: Name::Method(method),
        args,
        keywords: Vec::new(),
        given: None,
        safe: false,
        at,
    }))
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
    if !is_bare || !name.ends_with('?') || kinds == super::facts::Kinds::default() {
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
