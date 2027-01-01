//! Runs a cop's code.
//!
//! What it does is what Ruby does, or it stops: every case that isn't handled is
//! an `Escape`, never a guess.

use super::comments::Associated;
use super::ir::{
    AddOffense, Block, Call, Callee, Class, Expr, Given, Item, Matcher, Method, Name, Params,
    Place, Program, Refusal, Signature, Supply, Target, Targets,
};
use super::nodes::has_no_loc;
use super::offsets::Offsets;
use super::regex::Match;
use super::settings::Settings;
use super::state::FileState;
use super::tokens::Pieces;
use super::value::{ADDED, BlockRef, Const, Dict, Fallback, List, Object, RegexRef, Text, Value};
use crate::config::take_gave_up;
use crate::cop::{Cx, Fixer, Offense, Severity};
use crate::pattern::{Arg, Capture};
use crate::source::{Comment, Source, Span};
use crate::tree::{Ast, Kind, Literal, Node, Slot};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

/// How much of the stack a callback may use. The engine's threads have 16 MB,
/// and those of `cargo test` 2.
const MAX_STACK: usize = 1 << 20;
/// How many steps one cop may take on one file.
pub(super) const MAX_STEPS: u64 = 20_000_000;
/// The longest string or list that may be made.
const MAX_SIZE: usize = 16 << 20;

/// Why an expression has no value.
pub(super) enum Stop<'r> {
    /// With the `base` of the method that it leaves.
    Return(Value<'r>, usize),
    Next(Value<'r>),
    /// With the block that it leaves, once that is known. Without, a loop takes it.
    Break(Value<'r>, Option<Jump>),
    Escape(Box<Refusal>),
}

/// A block by its address, and the `base` of its method.
type Jump = (usize, usize);

/// For `--auto-gen-config`. The engine gets these after the callback, as an
/// offense's block can't reach it.
enum Note<'r> {
    /// An option of `exclude_limit` and what it would have to be.
    Limit(&'r str, i64),
    Styles(&'static str, Vec<&'static str>),
    NoStyle,
}

/// An open method.
struct Frame<'r> {
    base: usize,
    serial: u64,
    given: Option<BlockRef<'r>>,
}

pub(super) type Flow<'r, T = Value<'r>> = Result<T, Stop<'r>>;

/// One cop on one file.
pub(super) struct Run<'r, 'c, 'a> {
    pub(super) program: &'r Program,
    /// The file, or `None` while the cop's constants are worked out.
    pub(super) source: Option<&'r Source>,
    pub(super) ast: Option<&'r Ast>,
    pub(super) root: Option<Node<'r>>,
    /// Empty unless the cop asks for them.
    pub(super) comments: &'r [Comment],
    pub(super) settings: &'r Settings,
    pub(super) offsets: OnceCell<Offsets<'r>>,
    /// `None` for a file whose tokens we can't tell.
    pub(super) pieces: OnceCell<Option<Pieces>>,
    /// RuboCop's `tokens` and `sorted_tokens`.
    pub(super) tokens: [OnceCell<List<'r>>; 2],
    pub(super) associated: OnceCell<Associated<'r>>,
    cx: Option<RefCell<&'c mut Cx<'a>>>,
    pub(super) state: RefCell<FileState<'r>>,
    /// What would allow the offenses.
    notes: RefCell<Vec<Note<'r>>>,
    /// The offense's edits, while its block runs.
    pub(super) fixer: RefCell<Option<Fixer>>,
    /// The local variables of every open method.
    stack: RefCell<Vec<Value<'r>>>,
    frames: RefCell<Vec<Frame<'r>>>,
    /// `$~`, while the block of a `scan` runs.
    pub(super) last_match: RefCell<Option<Rc<Match<'r>>>>,
    /// Ruby may not call the cop for this node, so that it must not matter.
    pub(super) is_unsure: Cell<bool>,
    /// How often `Given::Tally` has run, while there is one.
    yields: Cell<Option<i64>>,
    /// How many methods have been called.
    serial: Cell<u64>,
    /// Blocks that methods of the cop are running.
    active: RefCell<Vec<Jump>>,
    /// What stopped a method that a pattern called.
    stopped: RefCell<Option<Stop<'r>>>,
    steps: Cell<u64>,
    /// Where the machine's stack was at the start.
    bottom: usize,
}

impl<'r, 'c, 'a> Run<'r, 'c, 'a> {
    pub(super) fn new(
        program: &'r Program,
        settings: &'r Settings,
        ast: Option<&'r Ast>,
        cx: Option<&'c mut Cx<'a>>,
    ) -> Self {
        let comments = match ast {
            Some(ast) if program.wants_comments => ast.comments(),
            _ => &[],
        };
        Self {
            program,
            source: ast.map(Ast::source),
            ast,
            root: ast.and_then(Ast::root),
            comments,
            settings,
            offsets: OnceCell::new(),
            pieces: OnceCell::new(),
            tokens: [OnceCell::new(), OnceCell::new()],
            associated: OnceCell::new(),
            cx: cx.map(RefCell::new),
            steps: Cell::new(0),
            state: RefCell::new(FileState::new(&program.ivars)),
            notes: RefCell::new(Vec::new()),
            fixer: RefCell::new(None),
            stack: RefCell::new(Vec::with_capacity(16)),
            frames: RefCell::new(Vec::with_capacity(4)),
            last_match: RefCell::new(None),
            is_unsure: Cell::new(false),
            yields: Cell::new(None),
            serial: Cell::new(0),
            active: RefCell::new(Vec::new()),
            stopped: RefCell::new(None),
            bottom: here(),
        }
    }

    /// Runs a method of the cop from outside. `Err` is what only Ruby can do.
    pub(super) fn callback(&self, method: usize, args: Vec<Value<'r>>) -> Result<(), Refusal> {
        match self.method(method, args, &[], None, self.program.methods[method].at) {
            Ok(_) => {
                self.stack.borrow_mut().clear();
                Ok(())
            }
            Err(Stop::Escape(refusal)) => Err(*refusal),
            Err(_) => unreachable!("a method catches its `return`, a block the rest"),
        }
    }

    pub(super) fn finish(self) {
        if let Some(cx) = self.cx {
            let cx = cx.into_inner();
            for note in self.notes.into_inner() {
                match note {
                    Note::Limit(option, value) => cx.exclude_limit(option.to_owned(), value),
                    Note::Styles(option, styles) => cx.style_detected(option, &styles),
                    Note::NoStyle => cx.no_acceptable_style(),
                }
            }
        }
    }

    #[cold]
    pub(super) fn escape<T>(&self, at: Place, what: impl Into<String>) -> Flow<'r, T> {
        Err(Stop::Escape(Box::new(self.program.refusal(at, what))))
    }

    /// Accounts for work, so that no cop can hang.
    pub(super) fn charge(&self, steps: usize, at: Place) -> Flow<'r, ()> {
        let spent = self.steps.get() + steps as u64;
        self.steps.set(spent);
        if spent > MAX_STEPS {
            return self.escape(at, "more work than a file is worth");
        }
        Ok(())
    }

    /// Accounts for the memory of something new.
    pub(super) fn allow_size(&self, size: usize, at: Place) -> Flow<'r, ()> {
        if size > MAX_SIZE {
            return self.escape(at, "a very large string or array");
        }
        self.charge(size / 16, at)
    }

    pub(super) fn truthy(&self, value: &Value<'r>, at: Place) -> Flow<'r, bool> {
        match value {
            Value::Nil | Value::Bool(false) | Value::Truth(false) => Ok(false),
            Value::Opaque(what) => self.escape(at, format!("a question about {what}")),
            _ => Ok(true),
        }
    }

    fn test(&self, expr: &'r Expr, base: usize) -> Flow<'r, bool> {
        let value = self.eval(expr, base)?;
        self.truthy(&value, self.place(expr))
    }

    /// A line for an expression that can hold an opaque value.
    fn place(&self, expr: &'r Expr) -> Place {
        match expr {
            Expr::Call(call) => call.at,
            Expr::Own(_, _, _, _, at) | Expr::Yield(_, at) | Expr::Global(_, at) => *at,
            Expr::AddOffense(offense) => offense.place,
            Expr::Seq(all) => all
                .last()
                .map_or(Place { file: 0, line: 1 }, |e| self.place(e)),
            _ => Place { file: 0, line: 1 },
        }
    }

    fn local(&self, slot: usize) -> Value<'r> {
        self.stack.borrow()[slot].clone()
    }

    fn set_local(&self, slot: usize, value: Value<'r>) {
        self.stack.borrow_mut()[slot] = value;
    }

    pub(super) fn eval(&self, expr: &'r Expr, base: usize) -> Flow<'r> {
        self.steps.set(self.steps.get() + 1);
        Ok(match expr {
            Expr::Nil => Value::Nil,
            Expr::True => Value::Bool(true),
            Expr::False => Value::Bool(false),
            Expr::Int(value) => Value::Int(*value),
            Expr::Float(value) => Value::Float(*value),
            Expr::Sym(name) => Value::sym(name),
            Expr::Str(text) => Value::str(text),
            Expr::Regex(regex) => Value::Regex(RegexRef::Ref(regex)),
            Expr::Class(class) => Value::Class(*class),
            Expr::Source => Value::Source,
            Expr::Setting(index) => Value::of(&self.settings.values[*index]),
            Expr::Constant(index) => Value::of(&self.program.constants[*index]),
            Expr::Local(slot) => self.local(base + slot),
            Expr::SetLocal(slot, value) => {
                let value = self.eval(value, base)?;
                self.set_local(base + slot, value.clone());
                value
            }
            Expr::Ivar(index) => self.state.borrow().ivars[*index].clone(),
            Expr::SetIvar(index, value) => {
                let value = self.eval(value, base)?;
                if let Value::Block(_) = value {
                    let at = Place { file: 0, line: 1 };
                    return self.escape(at, "a block in an instance variable");
                }
                self.state.borrow_mut().set_ivar(*index, value.clone());
                value
            }
            Expr::Seq(all) => {
                let mut last = Value::Nil;
                for expr in all {
                    last = self.eval(expr, base)?;
                }
                last
            }
            Expr::If(parts) => {
                let (condition, yes, no) = &**parts;
                let branch = if self.test(condition, base)? { yes } else { no };
                self.eval(branch, base)?
            }
            Expr::And(sides) => {
                let left = self.eval(&sides.0, base)?;
                if self.truthy(&left, self.place(&sides.0))? {
                    self.eval(&sides.1, base)?
                } else {
                    left
                }
            }
            Expr::Or(sides) => {
                let left = self.eval(&sides.0, base)?;
                if self.truthy(&left, self.place(&sides.0))? {
                    left
                } else {
                    self.eval(&sides.1, base)?
                }
            }
            Expr::Return(value) => return Err(Stop::Return(self.eval(value, base)?, base)),
            Expr::Next(value) => return Err(Stop::Next(self.eval(value, base)?)),
            Expr::Break(value) => return Err(Stop::Break(self.eval(value, base)?, None)),
            Expr::Call(call) => self.call(call, base)?,
            Expr::Own(callee, args, keywords, given, at) => {
                self.own(*callee, args, keywords, given.as_deref(), *at, base)?
            }
            Expr::Escape(refusal) => return Err(Stop::Escape(refusal.clone())),
            Expr::Field(of, index) => match self.eval(of, base)? {
                Value::Object(object) => object.fields.borrow()[*index].clone(),
                _ => unreachable!("only objects have fields"),
            },
            _ => self.eval_rare(expr, base)?,
        })
    }

    /// Apart, because `eval` recurses, and each of these needs room.
    #[inline(never)]
    fn eval_rare(&self, expr: &'r Expr, base: usize) -> Flow<'r> {
        Ok(match expr {
            Expr::Join(parts, at) => {
                let mut text = String::new();
                for part in parts {
                    let value = self.eval(part, base)?;
                    text.push_str(&self.to_s(&value, *at)?);
                }
                self.allow_size(text.len(), *at)?;
                Value::string(text)
            }
            Expr::Array(items, at) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        Item::One(expr) => values.push(self.eval(expr, base)?),
                        Item::All(expr) => {
                            let list = self.eval(expr, base)?;
                            values.extend(self.splat(list, *at)?);
                        }
                    }
                }
                Value::array(values)
            }
            Expr::Ints(ends, exclusive, at) => {
                let end = |expr| match self.eval(expr, base)? {
                    Value::Int(value) => Ok(Some(value)),
                    Value::Nil => Ok(None),
                    other => self.escape(*at, format!("a Range of {}", other.class_name())),
                };
                Value::Ints(end(&ends.0)?, end(&ends.1)?, *exclusive)
            }
            Expr::Hash(pairs, at) => {
                let hash = Dict::new(Vec::with_capacity(pairs.len()));
                for (key, value) in pairs {
                    let key = self.eval(key, base)?;
                    match (value, key) {
                        (Some(value), key) => {
                            let value = self.eval(value, base)?;
                            self.store(&hash, key, value, *at)?;
                        }
                        (None, Value::Hash(other)) => {
                            for (key, value) in other.to_vec() {
                                self.store(&hash, key, value, *at)?;
                            }
                        }
                        (None, other) => {
                            return self.escape(*at, format!("`**` of {}", other.class_name()));
                        }
                    }
                }
                Value::Hash(hash)
            }
            Expr::NewHash(default, given, at) => {
                let fallback = match (default, given.as_deref()) {
                    (Some(default), _) => Fallback::Value(self.eval(default, base)?),
                    (None, Some(given)) => match self.given(given, *at, base)? {
                        Some(block) => Fallback::Block(block),
                        None => Fallback::Value(Value::Nil),
                    },
                    (None, None) => Fallback::Value(Value::Nil),
                };
                Value::Hash(Dict::with(Vec::new(), fallback))
            }
            Expr::Splat(_, at) => return self.escape(*at, "an unusual `*`"),
            Expr::Unpack(targets, value, at) => {
                let value = self.eval(value, base)?;
                let values = self.apart(&value, *at)?;
                self.assign(targets, &values, *at, base)?;
                value
            }
            Expr::Global(index, at) => {
                let value = self.state.borrow().ivars[*index].clone();
                if let Value::Opaque(_) = value {
                    let name = &self.program.ivars[*index];
                    return self.escape(*at, format!("`{name}`, which another file may have set"));
                }
                value
            }
            Expr::Limit(option, at) => {
                // Anything else is rounded, in its own way.
                let Value::Int(value) = self.local(base) else {
                    return self.escape(*at, format!("an unusual value for `{option}`"));
                };
                self.notes.borrow_mut().push(Note::Limit(option, value));
                Value::Int(value)
            }
            Expr::CountYields(call, at) => {
                if self.yields.get().is_some() {
                    return self.escape(*at, "`to_enum` inside another");
                }
                self.yields.set(Some(0));
                let result = self.eval(call, base);
                let count = self.yields.take().unwrap_or_default();
                result?;
                Value::Int(count)
            }
            Expr::Yield(args, at) => {
                let args = self.eval_all(args, base)?;
                match self.given_to(base) {
                    Some(block) => self.run_ref(block, &args, *at)?,
                    None => return self.escape(*at, "`yield` without a block"),
                }
            }
            Expr::BlockGiven => Value::Bool(self.given_to(base).is_some()),
            Expr::AnyCase(parts, at) => {
                let list = self.eval(&parts.0, base)?;
                let value = self.eval(&parts.1, base)?;
                let mut is_any = false;
                for item in self.splat(list, *at)? {
                    is_any = is_any || self.case_eq(&item, &value, *at)?;
                }
                Value::Bool(is_any)
            }
            Expr::Static(what, args, at) => {
                let args = self.eval_all(args, base)?;
                self.on_class(*what, &args, *at)?
            }
            Expr::While(parts) => {
                while self.test(&parts.0, base)? {
                    self.charge(1, Place { file: 0, line: 1 })?;
                    match self.eval(&parts.1, base) {
                        Ok(_) | Err(Stop::Next(_)) => {}
                        Err(Stop::Break(value, None)) => return Ok(value),
                        Err(stop) => return Err(stop),
                    }
                }
                Value::Nil
            }
            Expr::Format(text, args, keywords, at) => {
                let text = self.eval(text, base)?;
                let args = self.eval_all(args, base)?;
                let keywords = self.eval_keywords(keywords, base)?;
                let Value::Str(text) = text else {
                    return self.escape(*at, format!("`format` of {}", text.class_name()));
                };
                let text = self.format(&text, &args, &keywords, *at)?;
                self.allow_size(text.len(), *at)?;
                Value::string(text)
            }
            Expr::AddOffense(offense) => {
                self.expect_sure(offense.place)?;
                self.add_offense(offense, base)?
            }
            Expr::SetField(of, index, value) => {
                let value = self.eval(value, base)?;
                let of = self.eval(of, base)?;
                self.set_field(&of, *index, value.clone())?;
                value
            }
            Expr::New(class, args, keywords, given, at) => {
                let args = self.eval_all(args, base)?;
                let keywords = self.eval_keywords(keywords, base)?;
                let block = match given.as_deref() {
                    Some(given) => self.given(given, *at, base)?,
                    None => None,
                };
                self.make(*class, args, &keywords, block, *at)?
            }
            Expr::Send(of, args, at) => self.send_named(of.as_deref(), args, *at, base)?,
            Expr::NoStyle => {
                self.expect_sure(Place { file: 0, line: 1 })?;
                self.notes.borrow_mut().push(Note::NoStyle);
                Value::Nil
            }
            Expr::StyleDetected(sides, at) => {
                self.expect_sure(*at)?;
                let option = self.eval(&sides.0, base)?;
                let Value::Str(option) = option else {
                    return self.escape(*at, "an unusual style parameter");
                };
                let detected = self.eval(&sides.1, base)?;
                // RuboCop notes `nil` for what isn't a symbol.
                let name = |style: &Value<'r>| match style {
                    Value::Sym(name) => interned(name),
                    _ => "",
                };
                let styles: Vec<&str> = self.splat(detected, *at)?.iter().map(name).collect();
                let note = Note::Styles(interned(&option), styles);
                self.notes.borrow_mut().push(note);
                Value::Nil
            }
            Expr::IgnoreNode(node, at) => {
                self.expect_sure(*at)?;
                let node = self.expect_node(node, *at, base)?;
                self.state.borrow_mut().ignore(node);
                Value::Opaque("the ignored nodes")
            }
            Expr::IsIgnored(node, at) => {
                let node = self.expect_node(node, *at, base)?;
                Value::Bool(self.state.borrow().is_ignored(node))
            }
            Expr::Lambda(given) => {
                let frame = self.frames.borrow().last().map_or(0, |frame| frame.serial);
                Value::Block(BlockRef { given, base, frame })
            }
            Expr::PartOfIgnored(node, at) => {
                let node = self.expect_node(node, *at, base)?;
                Value::Bool(self.state.borrow().is_part_of_ignored(node))
            }
            _ => unreachable!("`eval` has the rest"),
        })
    }

    fn set_field(&self, of: &Value<'r>, index: usize, value: Value<'r>) -> Flow<'r, ()> {
        let Value::Object(object) = of else {
            unreachable!("only objects have fields");
        };
        if let Value::Block(_) = value {
            let at = Place { file: 0, line: 1 };
            return self.escape(at, "a block in an instance variable");
        }
        object.fields.borrow_mut()[index] = value;
        Ok(())
    }

    /// `Foo.new`
    fn make(
        &self,
        class: usize,
        mut args: Vec<Value<'r>>,
        keywords: &[(&'r str, Value<'r>)],
        given: Option<BlockRef<'r>>,
        at: Place,
    ) -> Flow<'r> {
        let of = &self.program.types[class];
        let object = Value::Object(Rc::new(Object {
            class,
            fields: RefCell::new(vec![Value::Nil; of.fields.len()]),
        }));
        match of.initializer {
            Some(initializer) => {
                args.insert(0, object.clone());
                self.run_own(initializer, args, keywords, given, at)?;
            }
            None if args.is_empty() && keywords.is_empty() => {}
            None => return self.escape(at, "`new` with arguments"),
        }
        Ok(object)
    }

    /// `public_send` of a name that isn't written there.
    fn send_named(
        &self,
        of: Option<&'r Expr>,
        args: &'r [Expr],
        at: Place,
        base: usize,
    ) -> Flow<'r> {
        let receiver = of.map(|of| self.eval(of, base)).transpose()?;
        let mut args = self.eval_all(args, base)?;
        let name = match args.is_empty() {
            true => Value::Nil,
            false => args.remove(0),
        };
        let (Value::Sym(name) | Value::Str(name)) = name else {
            return self.escape(at, "`public_send` of an unusual name");
        };
        match (receiver, self.program.named.get(&*name)) {
            (None, _) => match self.program.types[0].methods.get(&*name) {
                Some(Ok(callee)) => self.run_own(*callee, args, &[], None, at),
                Some(Err(refusal)) => Err(Stop::Escape(Box::new(refusal.clone()))),
                None => self.escape(at, format!("`public_send(:{})`", &*name)),
            },
            (Some(receiver), Some(call)) => self.invoke(receiver, call, &args, &[], base),
            _ => self.escape(at, format!("`public_send(:{})`", &*name)),
        }
    }

    fn expect_node(&self, expr: &'r Expr, at: Place, base: usize) -> Flow<'r, Node<'r>> {
        match self.eval(expr, base)? {
            Value::Node(node) if node.has_span() => Ok(node),
            other => self.escape(at, format!("ignoring {}", other.class_name())),
        }
    }

    fn expect_sure(&self, at: Place) -> Flow<'r, ()> {
        match self.is_unsure.get() {
            true => self.escape(at, "whether `RESTRICT_ON_SEND` has the method"),
            false => Ok(()),
        }
    }

    fn eval_all(&self, exprs: &'r [Expr], base: usize) -> Flow<'r, Vec<Value<'r>>> {
        let mut values = Vec::with_capacity(exprs.len());
        for expr in exprs {
            match expr {
                Expr::Splat(list, at) => {
                    let list = self.eval(list, base)?;
                    values.extend(self.splat(list, *at)?);
                }
                _ => values.push(self.eval(expr, base)?),
            }
        }
        Ok(values)
    }

    /// What `*value` puts among the arguments.
    fn splat(&self, value: Value<'r>, at: Place) -> Flow<'r, Vec<Value<'r>>> {
        Ok(match value {
            Value::Array(list) | Value::Set(list) => list.to_vec(),
            Value::Each(list) | Value::Groups(list) => list.to_vec(),
            Value::Nil => Vec::new(),
            Value::Node(node) => node.slots().map(Value::from).collect(),
            Value::Sym(_) | Value::Str(_) | Value::Int(_) => vec![value],
            Value::Hash(pairs) => pairs.to_vec().into_iter().map(pair).collect(),
            other => return self.escape(at, format!("`*` of {}", other.class_name())),
        })
    }

    /// What `a, b = value` gives to each, which is when Ruby asks for `to_ary`.
    fn apart(&self, value: &Value<'r>, at: Place) -> Flow<'r, Vec<Value<'r>>> {
        match value {
            Value::Array(list) => Ok(list.to_vec()),
            Value::Node(node) if node.kind() == Kind::Args => {
                self.escape(at, "taking an `args` node apart")
            }
            Value::Opaque(_) | Value::Truth(_) => {
                self.escape(at, format!("taking {} apart", value.class_name()))
            }
            _ => Ok(vec![value.clone()]),
        }
    }

    /// Gives each target its value. Those without one get `nil`.
    fn assign(
        &self,
        targets: &'r Targets,
        values: &[Value<'r>],
        at: Place,
        base: usize,
    ) -> Flow<'r, ()> {
        let Targets {
            before,
            rest,
            after,
        } = targets;
        let one = |n: usize| values.get(n).cloned().unwrap_or(Value::Nil);
        for (n, target) in before.iter().enumerate() {
            self.give(target, one(n), at, base)?;
        }
        // Without enough values, those after the rest get theirs first.
        let from = values.len().saturating_sub(after.len()).max(before.len());
        if let Some(Some(slot)) = rest {
            let rest = values.get(before.len()..from).unwrap_or_default();
            self.set_local(base + slot, Value::array(rest.iter().cloned()));
        }
        for (n, target) in after.iter().enumerate() {
            self.give(target, one(from + n), at, base)?;
        }
        Ok(())
    }

    fn give(&self, target: &'r Target, value: Value<'r>, at: Place, base: usize) -> Flow<'r, ()> {
        match target {
            Target::Local(slot) => self.set_local(base + slot, value),
            Target::Ivar(_) if matches!(value, Value::Block(_)) => {
                return self.escape(at, "a block in an instance variable");
            }
            Target::Ivar(index) => self.state.borrow_mut().set_ivar(*index, value),
            Target::Field(index) => self.set_field(&self.local(base), *index, value)?,
            Target::Apart(targets) => {
                let values = self.apart(&value, at)?;
                self.assign(targets, &values, at, base)?;
            }
        }
        Ok(())
    }

    fn eval_keywords(
        &self,
        keywords: &'r [(String, Expr)],
        base: usize,
    ) -> Flow<'r, Vec<(&'r str, Value<'r>)>> {
        if keywords.is_empty() {
            return Ok(Vec::new());
        }
        let one = |(name, expr): &'r (String, Expr)| Ok((&**name, self.eval(expr, base)?));
        keywords.iter().map(one).collect()
    }

    fn call(&self, call: &'r Call, base: usize) -> Flow<'r> {
        if self.bottom.abs_diff(here()) > MAX_STACK {
            return self.escape(call.at, "very deep recursion");
        }
        self.charge(1, call.at)?;
        let receiver = self.eval(&call.receiver, base)?;
        if call.safe && matches!(receiver, Value::Nil) {
            return Ok(Value::Nil);
        }
        let args = self.eval_all(&call.args, base)?;
        let keywords = self.eval_keywords(&call.keywords, base)?;
        if let Some(given @ Given::Value(_)) = &call.given
            && self.given(given, call.at, base)?.is_none()
        {
            return self.escape(call.at, "passing a block on that isn't there");
        }
        self.invoke(receiver, call, &args, &keywords, base)
    }

    /// Calls a method with its arguments at hand, and catches the `break` of its
    /// block.
    pub(super) fn invoke(
        &self,
        receiver: Value<'r>,
        call: &'r Call,
        args: &[Value<'r>],
        keywords: &[(&'r str, Value<'r>)],
        base: usize,
    ) -> Flow<'r> {
        let result = match &call.name {
            Name::Method(_) => self.send(receiver, call, args, keywords, base),
            Name::HasKind(kinds) => match receiver {
                Value::Node(node) if args.is_empty() => {
                    Ok(Value::Bool(kinds.contains(node.kind())))
                }
                other => self.no_method(&other, call),
            },
            Name::Asks(name, pattern, kinds) => match receiver {
                Value::Part(part) if args.is_empty() => match part.ask(name) {
                    Some(answer) => Ok(Value::Bool(answer)),
                    None => self.no_method(&Value::Part(part), call),
                },
                Value::Node(node)
                    if args.is_empty() && kinds.contains(node.kind()) && !has_no_loc(node) =>
                {
                    Ok(Value::Truth(pattern.matches(node)))
                }
                other => self.no_method(&other, call),
            },
            Name::Library => match &receiver {
                Value::Class(Class::Type(class)) if &*call.text == "new" => {
                    let block = match &call.given {
                        Some(given) => self.given(given, call.at, base)?,
                        None => None,
                    };
                    self.make(*class, args.to_vec(), keywords, block, call.at)
                }
                _ => match self.dispatch(&receiver, call, args, keywords, base) {
                    Ok(Some(value)) => Ok(value),
                    Ok(None) => self.no_method(&receiver, call),
                    Err(stop) => Err(stop),
                },
            },
        };
        catch_break(result, call.given.as_ref(), base)
    }

    #[cold]
    pub(super) fn no_method<T>(&self, receiver: &Value<'r>, call: &Call) -> Flow<'r, T> {
        let name = match &call.name {
            Name::HasKind(_) => "a question about its type",
            Name::Asks(name, ..) => &**name,
            Name::Method(method) => method.name(),
            Name::Library => &*call.text,
        };
        let of = match receiver {
            Value::Node(node) => format!("a `{}` node", node.kind().name()),
            other => other.class_name().to_owned(),
        };
        self.escape(call.at, format!("`{name}` of {of}"))
    }

    /// Runs the block, `&:name` or `&method(:name)` of a call.
    pub(super) fn run_given(
        &self,
        given: &'r Given,
        args: &[Value<'r>],
        at: Place,
        base: usize,
    ) -> Flow<'r> {
        self.charge(1, at)?;
        match given {
            Given::Block(block) => self.run_block(given, block, args, at, base),
            Given::Send(call) => match args {
                [receiver, rest @ ..] => self.invoke(receiver.clone(), call, rest, &[], base),
                [] => self.escape(at, "`&:name` without an argument"),
            },
            Given::Own(callee) => self.run_own(*callee, args.to_vec(), &[], None, at),
            Given::Tally => {
                self.yields.set(self.yields.get().map(|count| count + 1));
                Ok(Value::Opaque("what `count` makes of a value"))
            }
            Given::Value(_) => match self.given(given, at, base)? {
                Some(block) => self.run_ref(block, args, at),
                None => self.escape(at, "a block that isn't there"),
            },
        }
    }

    /// A block as something to hand on. `None` for `&nil`.
    pub(super) fn given(
        &self,
        given: &'r Given,
        at: Place,
        base: usize,
    ) -> Flow<'r, Option<BlockRef<'r>>> {
        if let Given::Value(value) = given {
            return match self.eval(value, base)? {
                Value::Nil => Ok(None),
                Value::Block(block) => Ok(Some(block)),
                other => self.escape(at, format!("{} as a block", other.class_name())),
            };
        }
        let frame = self.frames.borrow().last().map_or(0, |frame| frame.serial);
        Ok(Some(BlockRef { given, base, frame }))
    }

    /// The block that the method with these local variables was called with.
    fn given_to(&self, base: usize) -> Option<BlockRef<'r>> {
        let frames = self.frames.borrow();
        let frame = frames.iter().rev().find(|frame| frame.base == base);
        frame.and_then(|frame| frame.given)
    }

    /// Runs a block that was handed on.
    pub(super) fn run_ref(&self, block: BlockRef<'r>, args: &[Value<'r>], at: Place) -> Flow<'r> {
        if self.bottom.abs_diff(here()) > MAX_STACK {
            return self.escape(at, "very deep recursion");
        }
        let BlockRef { given, base, frame } = block;
        let is_open = |open: &Frame<'r>| open.base == base && open.serial == frame;
        // A constant's block has no method around it.
        let is_closed = frame != 0 && !self.frames.borrow().iter().any(is_open);
        if is_closed {
            return self.escape(at, "a block whose method has returned");
        }
        let jump = jump(given, base);
        // Each run has its own variables in Ruby.
        if self.active.borrow().contains(&jump) {
            return self.escape(at, "a block that runs inside itself");
        }
        self.active.borrow_mut().push(jump);
        let result = self.run_given(given, args, at, base);
        self.active.borrow_mut().pop();
        result
    }

    /// `block.call`, for as long as the call that it was given to is running.
    pub(super) fn call_block(
        &self,
        block: BlockRef<'r>,
        args: &[Value<'r>],
        at: Place,
    ) -> Flow<'r> {
        let wanted = jump(block.given, block.base);
        let is_it = |frame: &Frame<'r>| {
            let given = frame.given;
            given.is_some_and(|given| jump(given.given, given.base) == wanted)
        };
        let is_lambda = matches!(block.given, Given::Block(block) if block.is_lambda);
        if !is_lambda && !self.frames.borrow().iter().any(is_it) {
            return self.escape(at, "a block that outlives its call");
        }
        self.run_ref(block, args, at)
    }

    fn run_block(
        &self,
        given: &'r Given,
        block: &'r Block,
        args: &[Value<'r>],
        at: Place,
        base: usize,
    ) -> Flow<'r> {
        for slot in &block.locals {
            self.set_local(base + slot, Value::Nil);
        }
        match &block.params {
            Params::Whole(slot) => {
                self.set_local(base + slot, args.first().cloned().unwrap_or(Value::Nil));
            }
            Params::Each(targets) => match args {
                [list @ (Value::Array(_) | Value::Node(_))] if targets.takes_apart() => {
                    let args = self.apart(list, at)?;
                    self.assign(targets, &args, at, base)?;
                }
                args => self.assign(targets, args, at, base)?,
            },
        }
        match self.eval(&block.body, base) {
            Err(Stop::Next(value)) => Ok(value),
            Err(Stop::Break(value, None)) => Err(Stop::Break(value, Some(jump(given, base)))),
            result => result,
        }
    }

    // --- the cop's own methods ---

    fn own(
        &self,
        callee: Callee,
        args: &'r [Expr],
        keywords: &'r [(String, Expr)],
        given: Option<&'r Given>,
        at: Place,
        base: usize,
    ) -> Flow<'r> {
        let args = self.eval_all(args, base)?;
        let keywords = self.eval_keywords(keywords, base)?;
        let block = match given {
            Some(given) => self.given(given, at, base)?,
            None => None,
        };
        let result = self.run_own(callee, args, &keywords, block, at);
        catch_break(result, given, base)
    }

    pub(super) fn run_own(
        &self,
        callee: Callee,
        args: Vec<Value<'r>>,
        keywords: &[(&'r str, Value<'r>)],
        given: Option<BlockRef<'r>>,
        at: Place,
    ) -> Flow<'r> {
        match callee {
            Callee::Method(method) => self.method(method, args, keywords, given, at),
            Callee::Matcher(matcher) => {
                let matcher = &self.program.matchers[matcher];
                self.matcher(matcher, &args, keywords, given, at)
            }
        }
    }

    fn method(
        &self,
        index: usize,
        mut args: Vec<Value<'r>>,
        keywords: &[(&'r str, Value<'r>)],
        given: Option<BlockRef<'r>>,
        at: Place,
    ) -> Flow<'r> {
        if self.bottom.abs_diff(here()) > MAX_STACK {
            return self.escape(at, "very deep recursion");
        }
        self.charge(1, at)?;
        let method = &self.program.methods[index];
        let params = &method.params;
        if !keywords.is_empty() && !params.takes_keywords() {
            // Without any, they are one more hash.
            let pairs = keywords.iter();
            let pairs = pairs.map(|(name, value)| (Value::sym(name), value.clone()));
            args.push(Value::Hash(Dict::new(pairs.collect())));
        }
        let plain = params.plain();
        let required = params.targets.before.len() + params.targets.after.len();
        let most = match params.targets.rest {
            Some(_) => usize::MAX,
            None => required + params.optional.len(),
        };
        if args.len() < required || args.len() > most {
            let what = format!("`{}` with {} arguments", method.name, args.len());
            return self.escape(at, what);
        }
        let serial = self.serial.get() + 1;
        self.serial.set(serial);
        let base = {
            let mut stack = self.stack.borrow_mut();
            let base = stack.len();
            if plain.is_some() {
                stack.append(&mut args);
            }
            stack.resize_with(base + method.slots, || Value::Nil);
            base
        };
        self.frames.borrow_mut().push(Frame {
            base,
            serial,
            given,
        });
        let result = match plain {
            Some(_) => Ok(()),
            None => self.take(method, params, &args, keywords, at, base),
        };
        let result = result.and_then(|()| self.eval(&method.body, base));
        self.frames.borrow_mut().pop();
        self.stack.borrow_mut().truncate(base);
        match result {
            Err(Stop::Return(value, of)) if of == base => Ok(value),
            result => result,
        }
    }

    /// Gives the parameters their values, in the order that Ruby does it.
    #[inline(never)]
    fn take(
        &self,
        method: &'r Method,
        params: &'r Signature,
        args: &[Value<'r>],
        keywords: &[(&'r str, Value<'r>)],
        at: Place,
        base: usize,
    ) -> Flow<'r, ()> {
        let Targets { before, after, .. } = &params.targets;
        let spare = args.len() - before.len() - after.len();
        let filled = spare.min(params.optional.len());
        let (first, others) = args.split_at(before.len());
        let (optional, others) = others.split_at(filled);
        for ((slot, _), value) in params.optional.iter().zip(optional) {
            self.set_local(base + slot, value.clone());
        }
        self.assign(&params.targets, &[first, others].concat(), at, base)?;
        if let (Some(slot), Some(block)) = (params.block, self.given_to(base)) {
            self.set_local(base + slot, Value::Block(block));
        }
        for (slot, default) in &params.optional[filled..] {
            let value = self.eval(default, base)?;
            self.set_local(base + slot, value);
        }
        if !params.takes_keywords() {
            return Ok(());
        }
        for (name, slot, default) in &params.keywords {
            let given = keywords.iter().rev().find(|(known, _)| known == name);
            let value = match (given, default) {
                (Some((_, value)), _) => value.clone(),
                (None, Some(default)) => self.eval(default, base)?,
                (None, None) => {
                    return self.escape(at, format!("`{}` without `{name}`", method.name));
                }
            };
            self.set_local(base + slot, value);
        }
        let is_known = |name: &str| params.keywords.iter().any(|(known, ..)| known == name);
        let others = keywords.iter().filter(|(name, _)| !is_known(name));
        let others: Vec<_> = others
            .map(|(name, value)| (Value::sym(name), value.clone()))
            .collect();
        match params.others {
            Some(slot) => self.set_local(base + slot, Value::Hash(Dict::new(others))),
            None if others.is_empty() => {}
            None => return self.escape(at, format!("an unknown keyword for `{}`", method.name)),
        }
        Ok(())
    }

    fn matcher(
        &self,
        matcher: &'r Matcher,
        args: &[Value<'r>],
        keywords: &[(&'r str, Value<'r>)],
        given: Option<BlockRef<'r>>,
        at: Place,
    ) -> Flow<'r> {
        // `def_node_matcher` has `param0 = self` for its first parameter.
        let (me, args) = match args {
            [me, rest @ ..] if matcher.has_self => match rest.len() > matcher.positional {
                true => (Some(me), rest),
                false => (Some(me), args),
            },
            _ => (None, args),
        };
        let [subject, positional @ ..] = args else {
            return self.escape(at, format!("`{}` of the cop itself", matcher.name));
        };
        if positional.len() != matcher.positional {
            let what = format!("`{}` with {} arguments", matcher.name, args.len());
            return self.escape(at, what);
        }
        if !matcher.search {
            let Some(captures) = self.match_one(matcher, me, subject, positional, keywords, at)?
            else {
                return Ok(Value::Nil);
            };
            return match given {
                Some(given) => self.run_ref(given, &captures, at),
                None => Ok(match <[Value; 1]>::try_from(captures) {
                    Ok([one]) => one,
                    Err(none) if none.is_empty() => Value::Bool(true),
                    Err(several) => Value::array(several),
                }),
            };
        }
        let Value::Node(root) = subject else {
            return self.escape(at, format!("a search in {}", subject.class_name()));
        };
        let asks = matcher.name.ends_with('?');
        if asks && given.is_some() {
            return self.escape(at, "a search for a yes or no with a block");
        }
        let mut found = Vec::new();
        for node in root.each_node() {
            self.charge(1, at)?;
            let node = Value::Node(node);
            let Some(mut captures) =
                self.match_one(matcher, me, &node, positional, keywords, at)?
            else {
                continue;
            };
            if asks {
                return Ok(Value::Bool(true));
            }
            if captures.is_empty() {
                captures.push(node);
            }
            match given {
                Some(given) => {
                    self.run_ref(given, &captures, at)?;
                }
                None if captures.len() == 1 => found.extend(captures),
                None => found.push(Value::array(captures)),
            }
        }
        Ok(if asks || given.is_some() {
            Value::Nil
        } else {
            Value::Each(found.into())
        })
    }

    fn match_one(
        &self,
        matcher: &'r Matcher,
        me: Option<&Value<'r>>,
        subject: &Value<'r>,
        positional: &[Value<'r>],
        keywords: &[(&'r str, Value<'r>)],
        at: Place,
    ) -> Flow<'r, Option<Vec<Value<'r>>>> {
        let subject = self.slot(subject, at)?;
        if matcher.supplies.is_empty() {
            take_gave_up();
            let captures = matcher.pattern.with(&[]).capture_list(subject);
            self.check_regexes(at)?;
            return Ok(captures.map(|all| all.into_iter().map(value_of).collect()));
        }
        let asks = |supply: &Supply| !matches!(supply, Supply::Named(_));
        if matcher.supplies.iter().all(|(_, supply)| asks(supply))
            && !matcher.pattern.with(&[]).may_match(subject)
        {
            return Ok(None);
        }
        // Each is compared as Ruby does it: `param === child`.
        let values: Vec<Option<Value<'r>>> = matcher
            .supplies
            .iter()
            .map(|(name, supply)| match supply {
                Supply::Positional(index) | Supply::Identical(index) => {
                    Ok(Some(positional[*index].clone()))
                }
                Supply::Constant(index) => Ok(Some(Value::of(&self.program.constants[*index]))),
                Supply::Method(_) | Supply::Own(_) => Ok(None),
                Supply::Named(_) => match keywords.iter().find(|(known, _)| known == name) {
                    Some((_, value)) => Ok(Some(value.clone())),
                    None => self.escape(at, format!("`{}` without `{name}`", matcher.name)),
                },
            })
            .collect::<Flow<'r, _>>()?;
        let supplies = matcher.supplies.iter().zip(&values);
        let tests: Vec<_> = supplies
            .map(|((_, supply), value)| {
                move |slot: Slot<'r>, args: &[Arg<'_, 'r>]| match (supply, value) {
                    (Supply::Method(callee), _) => self.ask_own(*callee, None, slot, args, at),
                    (Supply::Own(callee), _) => self.ask_own(*callee, me, slot, args, at),
                    (_, Some(value)) => {
                        let is_it = || self.case_eq(value, &Value::from(slot), at);
                        self.catch(|| is_it().map(Value::Bool), at)
                    }
                    (_, None) => unreachable!("only methods have no value"),
                }
            })
            .collect();
        let supplied: Vec<(&str, Arg<'_, 'r>)> = matcher
            .supplies
            .iter()
            .zip(values.iter().zip(&tests))
            .map(|((name, supply), (value, test))| {
                let known = match (supply, value) {
                    (Supply::Identical(_), Some(Value::Node(node))) => Arg::Slot(Slot::Node(*node)),
                    (Supply::Identical(_), Some(Value::Nil)) => Arg::Slot(Slot::Nil),
                    (Supply::Identical(_), _) => return self.escape(at, "`equal?` of a value"),
                    _ => Arg::Call(test),
                };
                Ok((&**name, known))
            })
            .collect::<Flow<'r, _>>()?;
        take_gave_up();
        let captures = matcher.pattern.with(&supplied).capture_list(subject);
        self.check_regexes(at)?;
        if let Some(stop) = self.stopped.take() {
            return Err(stop);
        }
        Ok(captures.map(|all| all.into_iter().map(value_of).collect()))
    }

    /// What a method of the cop, or another pattern, says to a pattern.
    fn ask_own(
        &self,
        callee: Callee,
        me: Option<&Value<'r>>,
        slot: Slot<'r>,
        args: &[Arg<'_, 'r>],
        at: Place,
    ) -> bool {
        let known = match (callee, slot, me, args) {
            (Callee::Method(method), Slot::Name(name), None, []) => {
                let is_pure = self.program.methods[method].is_pure;
                is_pure.then_some((method, name))
            }
            _ => None,
        };
        if let Some((method, name)) = known
            && let Some(answer) = self.state.borrow().answer(method, name)
        {
            return answer;
        }
        let run = || {
            let mut values = Vec::with_capacity(args.len() + 2);
            values.extend(me.cloned());
            values.push(Value::from(slot));
            for arg in args {
                values.push(self.value_of_arg(arg, at)?);
            }
            self.run_own(callee, values, &[], None, at)
        };
        let answer = self.catch(run, at);
        if let Some((method, name)) = known
            && self.stopped.borrow().is_none()
        {
            self.state.borrow_mut().keep(method, name, answer);
        }
        answer
    }

    /// A pattern takes a regexp that gave up for one that doesn't match.
    fn check_regexes(&self, at: Place) -> Flow<'r, ()> {
        match take_gave_up() {
            true => self.escape(at, "a regexp that backtracks too much"),
            false => Ok(()),
        }
    }

    /// Runs something in the middle of a match, which can't be stopped: what it
    /// would stop for is kept, and then nothing else runs.
    fn catch(&self, run: impl FnOnce() -> Flow<'r>, at: Place) -> bool {
        if self.stopped.borrow().is_some() {
            return false;
        }
        match run().and_then(|value| self.truthy(&value, at)) {
            Ok(answer) => answer,
            Err(stop) => {
                self.stopped.replace(Some(stop));
                false
            }
        }
    }

    /// What a pattern can look at. Text that was made on the way can't be lent
    /// for as long as the tree lives.
    fn slot(&self, value: &Value<'r>, at: Place) -> Flow<'r, Slot<'r>> {
        Ok(match value {
            Value::Nil => Slot::Nil,
            Value::Node(node) => Slot::Node(*node),
            Value::Sym(Text::Ref(name)) => Slot::Name(name),
            Value::Str(Text::Ref(text)) => Slot::Value(Literal::Str(text)),
            Value::Int(value) => Slot::Value(Literal::Int(*value)),
            Value::Float(value) => Slot::Value(Literal::Float(*value)),
            other => {
                return self.escape(at, format!("a pattern matched with {}", other.class_name()));
            }
        })
    }

    fn value_of_arg(&self, arg: &Arg<'_, 'r>, at: Place) -> Flow<'r> {
        Ok(match arg {
            Arg::Name(name) => Value::Sym(Text::Own(Rc::from(*name))),
            Arg::Str(text) => Value::string(*text),
            Arg::Slot(slot) => Value::from(*slot),
            _ => return self.escape(at, "a pattern as an argument of a method"),
        })
    }

    // --- offenses ---

    fn add_offense(&self, offense: &'r AddOffense, base: usize) -> Flow<'r> {
        let at = offense.place;
        let range = match self.eval(&offense.at, base)? {
            Value::Node(node) if node.has_span() => node.span(),
            Value::Range(span) => span,
            Value::Comment(comment) => comment.span,
            other => return self.escape(at, format!("an offense at {}", other.class_name())),
        };
        let message = match &offense.message {
            Some(message) => self.eval(message, base)?,
            None => Value::Nil,
        };
        let severity = match &offense.severity {
            Some(severity) => self.eval(severity, base)?,
            None => Value::Nil,
        };
        let severity = match &severity {
            Value::Nil => self.program.severity,
            Value::Sym(name) => match Severity::from_name(name) {
                Some(severity) => Some(severity),
                None => return self.escape(at, format!("the severity `{}`", &**name)),
            },
            other => return self.escape(at, format!("{} as a severity", other.class_name())),
        };
        // RuboCop asks for the message only when the range is new, but what a
        // `message` method does can't be seen otherwise.
        let message = match message {
            Value::Nil => match (self.program.message_method, self.program.message_constant) {
                (Some(method), _) => {
                    self.method(method, vec![Value::Range(range)], &[], None, at)?
                }
                (None, Some(constant)) => Value::of(&self.program.constants[constant]),
                (None, None) => return self.escape(at, "an offense without a message"),
            },
            message => message,
        };
        let Value::Str(message) = message else {
            return self.escape(at, format!("{} as a message", message.class_name()));
        };
        let Some(cx) = &self.cx else {
            return self.escape(at, "an offense outside of a file");
        };
        let Ok(mut cx) = cx.try_borrow_mut() else {
            return self.escape(at, "an offense reported while fixing another");
        };
        let found = Offense {
            at: range,
            message: message.to_string().into(),
            severity,
        };
        let mut result = Ok(());
        match &offense.fix {
            None => cx.report(found, |_, _| {}),
            Some(fix) => cx.report(found, |fixer, _| {
                let mut own = Fixer::new(self.source().text().len() as u32);
                std::mem::swap(fixer, &mut own);
                self.fixer.replace(Some(own));
                result = match self.run_given(fix, &[Value::Corrector], at, base) {
                    Ok(_) => Ok(()),
                    Err(Stop::Escape(refusal)) => Err(Stop::Escape(refusal)),
                    // It skips the rest of `add_offense`, the offense included.
                    Err(_) => self.escape(at, "a jump out of an offense's block"),
                };
                *fixer = self.fixer.take().expect("only this takes it");
                if result.is_ok() && !fixer.is_empty() && !self.program.corrects {
                    result = self.escape(at, "a fix by a cop that doesn't extend `AutoCorrector`");
                }
            }),
        }
        result.map(|()| Value::Opaque(ADDED))
    }

    pub(super) fn source(&self) -> &'r Source {
        self.source.expect("constants are refused before this")
    }
}

/// The name of a style or its option, for as long as the program runs. There are
/// only so many.
fn interned(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = names.get(name) {
        return known;
    }
    let new: &'static str = Box::leak(name.into());
    names.insert(new);
    new
}

/// A block's `break` ends the call that the block was given to.
fn catch_break<'r>(result: Flow<'r>, given: Option<&'r Given>, base: usize) -> Flow<'r> {
    match (result, given) {
        (Err(Stop::Break(value, Some(of))), Some(given)) if of == jump(given, base) => Ok(value),
        (result, _) => result,
    }
}

fn jump(given: &Given, base: usize) -> Jump {
    (std::ptr::from_ref(given).addr(), base)
}

pub(super) fn pair<'r>((key, value): (Value<'r>, Value<'r>)) -> Value<'r> {
    Value::array([key, value])
}

fn value_of(capture: Capture<'_>) -> Value<'_> {
    match capture {
        Capture::One(slot) => slot.into(),
        Capture::Many(all) => Value::Array(List::new(all.into_iter().map(value_of).collect())),
    }
}

/// Roughly where the machine's stack is.
fn here() -> usize {
    let mark = 0u8;
    std::hint::black_box(&raw const mark).addr()
}

/// A range that a cop worked out, as the fixer takes it.
pub(super) fn in_order(start: u32, end: u32) -> Option<Span> {
    (start <= end).then(|| Span::new(start, end))
}

/// Works out the value of a constant.
pub(super) fn constant(program: &Program, expr: &Expr, slots: usize) -> Result<Const, Refusal> {
    let at = Place { file: 0, line: 1 };
    let settings = Settings::default();
    let run = Run::new(program, &settings, None, None);
    run.stack.borrow_mut().resize_with(slots, || Value::Nil);
    match run.eval(expr, 0) {
        Ok(value) => match value.to_const() {
            Some(value) => Ok(value),
            None => Err(program.refusal(at, value.class_name())),
        },
        Err(Stop::Escape(refusal)) => Err(*refusal),
        Err(_) => unreachable!("lowering leaves no jumps here"),
    }
}
