//! From syntax to something that matches. Names, captures and functions are
//! resolved here, and mistakes found.
//!
//! Which name is set where, and how many children each term may leave, follow
//! rubocop-ast's compiler (MIT, Copyright (c) Bozhidar Batsov and contributors).

use super::kinds::{KindSet, type_names, types_named};
use super::layout::{Gate, Layout};
use super::parse::{Arity, Literal, Syntax, Term, total_arity};
use super::predicates::{self, Predicate};
use super::roots::Roots;
use super::{Function, Pattern, PatternError, Warning};
use crate::config::{RubyRegex, similar};
use crate::tree::{Kind, Shape};
use std::ops::Range;
use std::sync::Arc;

/// How many `_name`s a pattern may have, so that they fit on the stack.
pub(super) const MAX_NAMES: usize = 16;
/// How many arguments a function or predicate takes.
pub(super) const MAX_ARGUMENTS: usize = 4;

/// Something that a child of a node does or doesn't match.
#[derive(Debug)]
pub(super) enum Test {
    Wildcard,
    Kinds(KindSet),
    Literal(Literal),
    /// Any of several literals.
    OneOf(Vec<Literal>),
    Regex(Arc<RubyRegex>),
    /// What the caller supplies under this name.
    Param(String),
    /// The node that matching started from.
    Subject,
    Set(usize),
    Same(usize),
    Capture(usize, Box<Test>),
    Not(Box<Test>),
    All(Vec<Test>),
    Any(Vec<Test>),
    Parent(Box<Test>),
    /// This or anything below it. `true` when only nodes can match.
    Descend(Box<Test>, bool),
    Nil,
    Node(fn(crate::tree::Node<'_>) -> bool),
    Predicate(AskSlot, Vec<Argument>),
    Call(Callee, Vec<Argument>),
    Sequence(Box<Sequence>),
}

pub(super) type AskSlot = for<'a> fn(crate::tree::Slot<'a>, &[super::Arg<'_, 'a>]) -> bool;

#[derive(Clone, Debug)]
pub(super) enum Callee {
    Rust(super::RustFunction),
    Pattern(&'static Pattern),
    Shared(Arc<Pattern>),
    /// Supplied by the caller.
    Param(String),
}

#[derive(Debug)]
pub(super) enum Argument {
    Literal(Literal),
    Regex(Arc<RubyRegex>),
    Name(usize),
    Param(String),
    Subject,
    Test(Test),
}

#[derive(Debug)]
pub(super) struct Sequence {
    /// What the type has to match. `None` when the first item covers it.
    pub(super) head: Option<Test>,
    pub(super) items: Items,
    /// Each item matches one child, and then, if so, anything may follow.
    pub(super) linear: Option<Linear>,
    /// By shape, if the head says which types it can be. Empty if it doesn't.
    pub(super) layouts: Vec<Layout>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Linear {
    pub(super) open_ended: bool,
    /// A name that a failed attempt sets can show in a later one, so then the
    /// children are counted before anything is tried, as Ruby does.
    pub(super) count_first: bool,
}

#[derive(Debug)]
pub(super) struct Items {
    /// How many children the items and all that follows them take.
    pub(super) arity: Arity,
    pub(super) items: Vec<Item>,
}

#[derive(Debug)]
pub(super) struct Item {
    pub(super) step: Step,
    /// What the items after this one take.
    pub(super) after: Arity,
}

#[derive(Debug)]
pub(super) enum Step {
    One(Test),
    /// `...`, captured or not.
    Rest(Option<usize>),
    Repeat {
        test: Test,
        arity: Arity,
        captures: Range<usize>,
    },
    AnyOrder {
        tests: Vec<Test>,
        rest: Option<Option<usize>>,
        /// Names first set in here: each run starts without them.
        names: Vec<usize>,
        capture: Option<usize>,
    },
    Union(Vec<Items>),
}

#[derive(Debug)]
pub(crate) struct Compiled {
    pub(super) root: Test,
    /// What any match gets past. `None` if that can't be said.
    pub(super) gate: Option<Gate>,
    /// The `_name`s, by number.
    pub(super) names: Vec<String>,
    scope: Vec<State>,
    /// Whether it refers to a name that was set before it.
    pub(super) uses_known: bool,
    pub(super) captures: usize,
    /// What the caller has to supply.
    pub(super) needs: Vec<String>,
    pub(super) roots: Roots,
    pub(super) warnings: Vec<Warning>,
}

impl Compiled {
    /// The number of a name that every match sets.
    pub(super) fn name(&self, name: &str) -> Option<usize> {
        let number = self.names.iter().position(|known| known == name)?;
        (self.scope[number] == State::Set).then_some(number)
    }
}

/// Finds the functions a pattern may call.
pub(super) type Resolve<'r> = &'r dyn Fn(&str) -> Option<Function>;

/// Compiles a pattern. Its matches start with the names that one of `earlier`
/// set, if there is one.
pub(super) fn compile(
    text: &str,
    term: &Term,
    earlier: Option<&Compiled>,
    resolve: Resolve<'_>,
) -> Result<Compiled, PatternError> {
    let known = earlier.map_or(&[][..], |earlier| &earlier.names);
    let mut compiler = Compiler {
        text,
        resolve,
        names: known.to_vec(),
        scope: earlier.map_or_else(Vec::new, |earlier| earlier.scope.clone()),
        known: known.len(),
        uses_known: false,
        captures: 0,
        in_arguments: false,
        in_attempt: false,
        needs: Vec::new(),
        warnings: Vec::new(),
    };
    let root = compiler.test(term)?;
    Ok(Compiled {
        roots: Roots::of(&root),
        gate: root.gate(),
        root,
        captures: compiler.captures,
        needs: compiler.needs,
        warnings: compiler.warnings,
        names: compiler.names,
        scope: compiler.scope,
        uses_known: compiler.uses_known,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Unset,
    Set,
    /// Set in some branches of a union only.
    Unreliable,
}

struct Compiler<'c> {
    text: &'c str,
    resolve: Resolve<'c>,
    names: Vec<String>,
    /// By name, as far as compiling has got.
    scope: Vec<State>,
    /// How many names were set before this pattern.
    known: usize,
    uses_known: bool,
    captures: usize,
    in_arguments: bool,
    /// Inside something that goes on after a failed attempt. A name which that
    /// has set shows in what follows, so attempts have to go in Ruby's order.
    in_attempt: bool,
    needs: Vec<String>,
    warnings: Vec<Warning>,
}

type Compiles<T> = Result<T, PatternError>;

impl Compiler<'_> {
    fn error(&self, at: &Range<usize>, message: impl Into<String>) -> PatternError {
        PatternError::new(self.text, at.clone(), message)
    }

    fn warn(&mut self, at: &Range<usize>, message: impl Into<String>) {
        self.warnings.push(Warning {
            at: at.clone(),
            message: message.into(),
        });
    }

    fn need(&mut self, name: &str) -> String {
        if !self.needs.iter().any(|known| known == name) {
            self.needs.push(name.to_owned());
        }
        name.to_owned()
    }

    fn capture(&mut self, at: &Range<usize>) -> Compiles<usize> {
        if self.in_arguments {
            return Err(self.error(at, "nothing can be captured inside an argument"));
        }
        self.captures += 1;
        Ok(self.captures - 1)
    }

    /// A name's number.
    fn number(&mut self, name: &str, at: &Range<usize>) -> Compiles<usize> {
        if let Some(number) = self.names.iter().position(|known| known == name) {
            self.uses_known |= number < self.known;
            return Ok(number);
        }
        if self.names.len() == MAX_NAMES {
            let message = format!("a pattern can have {MAX_NAMES} different `_name`s");
            return Err(self.error(at, message));
        }
        self.names.push(name.to_owned());
        self.scope.push(State::Unset);
        Ok(self.names.len() - 1)
    }

    fn unreliable(&self, name: &str, at: &Range<usize>) -> PatternError {
        let message = format!(
            "`_{name}` is only set in some branches of an earlier union, so nothing after it can use it"
        );
        self.error(at, message)
    }

    fn test(&mut self, term: &Term) -> Compiles<Test> {
        let at = &term.at;
        Ok(match &term.syntax {
            Syntax::Wildcard => Test::Wildcard,
            Syntax::Literal(literal) => Test::Literal(literal.clone()),
            Syntax::Regex(regex) => Test::Regex(regex.clone()),
            Syntax::Type(name) => self.types(name, at)?,
            Syntax::Predicate(name, arguments) => self.predicate(name, arguments, at)?,
            Syntax::Call(name, arguments) => self.call(name, arguments, at)?,
            Syntax::Param(name) if name == "0" => Test::Subject,
            Syntax::Param(name) => Test::Param(self.need(name)),
            Syntax::Unify(name) => {
                let number = self.number(name, at)?;
                match self.scope[number] {
                    State::Set => Test::Same(number),
                    State::Unreliable => return Err(self.unreliable(name, at)),
                    State::Unset if self.in_arguments => {
                        let message = format!("`_{name}` has to be set before an argument uses it");
                        return Err(self.error(at, message));
                    }
                    State::Unset => {
                        self.scope[number] = State::Set;
                        Test::Set(number)
                    }
                }
            }
            Syntax::Sequence(terms) => self.sequence(terms, at)?,
            Syntax::Intersection(terms) => Test::All(self.tests(terms)?),
            Syntax::Union(branches) => self.union(branches, at)?,
            Syntax::Negation(child) => Test::Not(self.attempt(|c| c.boxed(child))?),
            Syntax::Parent(child) => Test::Parent(self.boxed(child)?),
            Syntax::Descend(child) => {
                let test = self.attempt(|compiler| compiler.boxed(child))?;
                let only_nodes = test.needs_node();
                Test::Descend(test, only_nodes)
            }
            Syntax::Capture(child) => {
                let number = self.capture(at)?;
                Test::Capture(number, self.boxed(child)?)
            }
            Syntax::Rest | Syntax::Repeat(..) | Syntax::AnyOrder(..) => {
                unreachable!("the parser only puts these in sequences")
            }
        })
    }

    fn attempt<T>(&mut self, compile: impl FnOnce(&mut Self) -> Compiles<T>) -> Compiles<T> {
        let outer = std::mem::replace(&mut self.in_attempt, true);
        let compiled = compile(self);
        self.in_attempt = outer;
        compiled
    }

    fn boxed(&mut self, term: &Term) -> Compiles<Box<Test>> {
        self.test(term).map(Box::new)
    }

    fn tests(&mut self, terms: &[Term]) -> Compiles<Vec<Test>> {
        terms.iter().map(|term| self.test(term)).collect()
    }

    fn types(&mut self, name: &str, at: &Range<usize>) -> Compiles<Test> {
        let Some(kinds) = types_named(name) else {
            let hint = match name {
                "method" | "call_node" => {
                    "; a method call is `call`, and a definition `def`".into()
                }
                "string" => "; did you mean `str`?".into(),
                "symbol" => "; did you mean `sym`?".into(),
                "integer" => "; did you mean `int`?".into(),
                "lambda" | "proc" => "; try the predicate `lambda?` or `proc?`".into(),
                _ if self.text[..at.start].ends_with('(') => did_you_mean(name, type_names()),
                _ => match similar(name, type_names()).first() {
                    Some(known) => format!("; did you mean `{known}`, or the symbol `:{name}`?"),
                    None => format!("; did you mean the symbol `:{name}`?"),
                },
            };
            return Err(self.error(at, format!("there is no node type `{name}`{hint}")));
        };
        if kinds.is_empty() {
            self.warn(at, format!("RuboCop's trees never contain `{name}` nodes"));
        }
        Ok(Test::Kinds(kinds))
    }

    fn predicate(&mut self, name: &str, arguments: &[Term], at: &Range<usize>) -> Compiles<Test> {
        let Some(predicate) = predicates::named(name) else {
            let bare = name.trim_end_matches('?');
            let hint = if types_named(bare).is_some() {
                format!(
                    "; for an optional `{bare}`, put a space before the `?`, and for the type, leave it out"
                )
            } else {
                did_you_mean(name, predicates::names())
            };
            return Err(self.error(at, format!("nodes here don't answer `{name}`{hint}")));
        };
        let (min, max) = match predicate {
            Predicate::Any { arguments, .. } => arguments,
            _ => (0, 0),
        };
        if !(min..=max).contains(&arguments.len()) {
            let wants = match (min, max) {
                (0, 0) => "no argument".to_owned(),
                (1, 1) => "one argument".to_owned(),
                _ => format!("{min} to {max} arguments"),
            };
            let message = format!("`{name}` takes {wants}, not {}", arguments.len());
            return Err(self.error(at, message));
        }
        Ok(match predicate {
            Predicate::Kinds(kinds) => Test::Kinds(kinds),
            Predicate::Nil => Test::Nil,
            Predicate::Node(test) => Test::Node(test),
            Predicate::Any { test, .. } => Test::Predicate(test, self.arguments(arguments)?),
        })
    }

    fn call(&mut self, name: &str, arguments: &[Term], at: &Range<usize>) -> Compiles<Test> {
        if arguments.len() > MAX_ARGUMENTS {
            let message = format!("a function takes at most {MAX_ARGUMENTS} arguments");
            return Err(self.error(at, message));
        }
        let callee = match (self.resolve)(name) {
            Some(Function::Rust(function)) => Callee::Rust(function),
            Some(Function::Pattern(pattern)) => Callee::Pattern(pattern),
            Some(Function::Shared(pattern)) => {
                let is_missing = |need: &&String| {
                    need.parse::<usize>()
                        .is_ok_and(|number| number > arguments.len())
                };
                if let Some(need) = pattern.needs().iter().find(is_missing) {
                    let message = format!("`#{name}` needs an argument for its `%{need}`");
                    return Err(self.error(at, message));
                }
                Callee::Shared(pattern)
            }
            None => Callee::Param(self.need(name)),
        };
        Ok(Test::Call(callee, self.arguments(arguments)?))
    }

    fn arguments(&mut self, terms: &[Term]) -> Compiles<Vec<Argument>> {
        let outer = std::mem::replace(&mut self.in_arguments, true);
        let arguments = terms.iter().map(|term| {
            Ok(match &term.syntax {
                Syntax::Literal(literal) => Argument::Literal(literal.clone()),
                Syntax::Regex(regex) => Argument::Regex(regex.clone()),
                _ => match self.test(term)? {
                    Test::Same(number) => Argument::Name(number),
                    Test::Param(name) => Argument::Param(name),
                    Test::Subject => Argument::Subject,
                    test => Argument::Test(test),
                },
            })
        });
        let arguments = arguments.collect();
        self.in_arguments = outer;
        arguments
    }

    fn union(&mut self, branches: &[Vec<Term>], at: &Range<usize>) -> Compiles<Test> {
        let single: Vec<&Term> = branches.iter().flatten().collect();
        if let Some(literals) = literals(&single) {
            return Ok(Test::OneOf(literals));
        }
        let tests = self.each_branch(&single, at, |compiler, term| compiler.test(term))?;
        // Types are so common here that it pays to look them up at once.
        let mut kinds = KindSet::EMPTY;
        for test in &tests {
            match test {
                Test::Kinds(more) => kinds = kinds.or(*more),
                _ => return Ok(Test::Any(tests)),
            }
        }
        Ok(Test::Kinds(kinds))
    }

    /// Compiles the branches of a union. Each starts from the names set before
    /// it, and after it only those count that every branch sets.
    fn each_branch<B, T>(
        &mut self,
        branches: &[B],
        at: &Range<usize>,
        mut compile: impl FnMut(&mut Self, &B) -> Compiles<T>,
    ) -> Compiles<Vec<T>> {
        let (before, first_capture) = (self.scope.clone(), self.captures);
        let mut after: Option<(Vec<State>, usize)> = None;
        let mut compiled = Vec::new();
        for branch in branches {
            self.scope = before.clone();
            self.scope.resize(self.names.len(), State::Unset);
            self.captures = first_capture;
            compiled.push(compile(self, branch)?);
            let (scope, captures) = match after.take() {
                None => (self.scope.clone(), self.captures),
                Some((scope, captures)) => (merge(&scope, &self.scope), captures),
            };
            if captures != self.captures {
                let message = "every branch of a union must capture equally often";
                return Err(self.error(at, message));
            }
            after = Some((scope, captures));
        }
        if let Some((scope, _)) = after {
            self.scope = scope;
        }
        Ok(compiled)
    }

    fn sequence(&mut self, terms: &[Term], at: &Range<usize>) -> Compiles<Test> {
        let (first, others) = terms.split_first().expect("the parser wants one");
        let wildcard = Term {
            syntax: Syntax::Wildcard,
            at: first.at.clone(),
        };
        let sequence = match &first.syntax {
            Syntax::Sequence(_) | Syntax::Repeat(..) | Syntax::AnyOrder(..) => {
                return Err(self.bad_head(first));
            }
            // `(...)` is `(_ ...)`
            Syntax::Rest => self.headed(&wildcard, terms)?,
            Syntax::Capture(child) => match &child.syntax {
                Syntax::Rest => self.headed(&wildcard, terms)?,
                Syntax::Sequence(_) | Syntax::Repeat(..) | Syntax::AnyOrder(..) => {
                    return Err(self.bad_head(child));
                }
                _ => self.headed(first, others)?,
            },
            Syntax::Union(branches) => {
                for branch in branches {
                    match branch.first() {
                        None => {
                            let message = "a sequence can't start with something that may be empty";
                            return Err(self.error(&first.at, message));
                        }
                        Some(term) => match term.syntax {
                            Syntax::Sequence(_) | Syntax::Repeat(..) | Syntax::AnyOrder(..) => {
                                return Err(self.bad_head(term));
                            }
                            _ if term.arity() != Arity::ONE => {
                                let message = "a sequence starts with a node type: put `_` here";
                                return Err(self.error(&term.at, message));
                            }
                            _ => {}
                        },
                    }
                }
                if first.arity() == Arity::ONE {
                    self.headed(first, others)?
                } else {
                    self.headless(terms)?
                }
            }
            _ => self.headed(first, others)?,
        };
        self.check_children(&sequence, others, first, at);
        Ok(Test::Sequence(Box::new(sequence)))
    }

    fn bad_head(&self, term: &Term) -> PatternError {
        let message = format!(
            "a sequence starts with a node type, and {} is none",
            term.describe()
        );
        self.error(&term.at, message)
    }

    fn headed(&mut self, head: &Term, terms: &[Term]) -> Compiles<Sequence> {
        let head = self.test(head)?;
        let items = self.items(terms, Arity::exactly(0))?;
        let (last, ones) = match items.items.split_last() {
            Some((last, ones)) if matches!(last.step, Step::Rest(None)) => (true, ones),
            _ => (false, &items.items[..]),
        };
        let one = |item: &Item| matches!(item.step, Step::One(_));
        let sets_name = head.sets_name() || items.set_name();
        let linear = ones.iter().all(one).then_some(Linear {
            open_ended: last,
            count_first: sets_name,
        });
        let layouts = match head {
            Test::Kinds(kinds) if !(sets_name && self.in_attempt) => {
                Layout::of(kinds, &items.items, linear.is_some())
            }
            _ => Vec::new(),
        };
        Ok(Sequence {
            head: Some(head),
            items,
            linear,
            layouts,
        })
    }

    /// A sequence whose first union covers the type and some of the children.
    fn headless(&mut self, terms: &[Term]) -> Compiles<Sequence> {
        Ok(Sequence {
            head: None,
            items: self.items(terms, Arity::exactly(0))?,
            linear: None,
            layouts: Vec::new(),
        })
    }

    fn items(&mut self, terms: &[Term], after: Arity) -> Compiles<Items> {
        let mut items = Vec::new();
        for (i, term) in terms.iter().enumerate() {
            let after = total_arity(&terms[i + 1..]).plus(after);
            let step = self.step(term, after)?;
            items.push(Item { step, after });
        }
        Ok(Items {
            arity: total_arity(terms).plus(after),
            items,
        })
    }

    fn step(&mut self, term: &Term, after: Arity) -> Compiles<Step> {
        Ok(match &term.syntax {
            Syntax::Rest => Step::Rest(None),
            Syntax::Repeat(child, arity) => {
                let first = self.captures;
                let test = self.attempt(|compiler| compiler.test(child))?;
                Step::Repeat {
                    test,
                    arity: *arity,
                    captures: first..self.captures,
                }
            }
            Syntax::AnyOrder(terms, rest) => self.any_order(terms, rest.as_deref(), None)?,
            Syntax::Capture(child) => match &child.syntax {
                Syntax::Rest => Step::Rest(Some(self.capture(&term.at)?)),
                Syntax::AnyOrder(terms, rest) => {
                    let capture = self.capture(&term.at)?;
                    self.any_order(terms, rest.as_deref(), Some(capture))?
                }
                _ => Step::One(self.test(term)?),
            },
            Syntax::Union(branches) if term.arity() != Arity::ONE => {
                let compile = |compiler: &mut Self, terms: &Vec<Term>| compiler.items(terms, after);
                Step::Union(self.each_branch(branches, &term.at, compile)?)
            }
            _ => Step::One(self.test(term)?),
        })
    }

    fn any_order(
        &mut self,
        terms: &[Term],
        rest: Option<&Term>,
        capture: Option<usize>,
    ) -> Compiles<Step> {
        let before = self.scope.clone();
        let tests = self.attempt(|compiler| compiler.tests(terms))?;
        let is_new = |&i: &usize| before.get(i) != Some(&self.scope[i]);
        let names = (0..self.scope.len()).filter(is_new).collect();
        let rest = match rest.map(|term| (&term.syntax, &term.at)) {
            None => None,
            Some((Syntax::Capture(_), at)) => Some(Some(self.capture(at)?)),
            Some(_) => Some(None),
        };
        Ok(Step::AnyOrder {
            tests,
            rest,
            names,
            capture,
        })
    }

    /// Warns of children that no node of the type has.
    fn check_children(
        &mut self,
        sequence: &Sequence,
        terms: &[Term],
        head: &Term,
        at: &Range<usize>,
    ) {
        let Some(Test::Kinds(kinds)) = &sequence.head else {
            return;
        };
        let fits = |kind: &Kind| {
            let has = children_of(*kind);
            let wants = total_arity(terms);
            has.max.is_none_or(|max| wants.min <= max) && wants.max.is_none_or(|max| has.min <= max)
        };
        let fitting: Vec<Kind> = kinds.iter().filter(fits).collect();
        let Some(&first) = fitting.first() else {
            if let Some(kind) = kinds.iter().next() {
                let name = &self.text[head.at.clone()];
                let has = count(children_of(kind));
                let wants = count(total_arity(terms));
                let noun = if has == "1" { "child" } else { "children" };
                let message =
                    format!("never matches: `{name}` nodes have {has} {noun}, not {wants}");
                self.warn(at, message);
            }
            return;
        };
        for (i, term) in terms.iter().enumerate() {
            if term.arity() != Arity::ONE {
                break;
            }
            let Some(Step::One(test)) = sequence.items.items.get(i).map(|item| &item.step) else {
                break;
            };
            let places: Option<Vec<Shape>> = fitting.iter().map(|kind| place(*kind, i)).collect();
            let Some(places) = places else { break };
            if !places.iter().any(|shape| test.can_be(*shape)) {
                let what = match place(first, i) {
                    Some(Shape::One | Shape::Rest) => "a node",
                    Some(Shape::Opt) => "a node or nil",
                    Some(Shape::Name | Shape::Letters) => "a symbol",
                    Some(Shape::NameOrNil | Shape::NameIfAny) => "a symbol or nil",
                    _ => "a value",
                };
                let name = &self.text[head.at.clone()];
                let message = format!("never matches: child {} of `{name}` is {what}", i + 1);
                self.warn(&term.at, message);
            }
        }
    }
}

fn merge(a: &[State], b: &[State]) -> Vec<State> {
    let longest = a.len().max(b.len());
    let at = |states: &[State], i: usize| states.get(i).copied().unwrap_or(State::Unset);
    (0..longest)
        .map(|i| match (at(a, i), at(b, i)) {
            (one, other) if one == other => one,
            _ => State::Unreliable,
        })
        .collect()
}

fn literals(terms: &[&Term]) -> Option<Vec<Literal>> {
    let literal = |term: &&Term| match &term.syntax {
        Syntax::Literal(literal) => Some(literal.clone()),
        _ => None,
    };
    terms.iter().map(literal).collect()
}

fn children_of(kind: Kind) -> Arity {
    let arities = kind.shape().iter().map(|shape| match shape {
        Shape::Rest | Shape::Letters => Arity::ANY,
        Shape::NameIfAny => Arity {
            min: 0,
            max: Some(1),
        },
        _ => Arity::ONE,
    });
    arities.fold(Arity::exactly(0), Arity::plus)
}

/// What is in the `n`th place of a kind, if the kind alone says.
fn place(kind: Kind, n: usize) -> Option<Shape> {
    for (i, &shape) in kind.shape().iter().enumerate() {
        if matches!(shape, Shape::Rest | Shape::NameIfAny | Shape::Letters) {
            // Something may follow it, and then this could be either.
            return (i + 1 == kind.shape().len()).then_some(shape);
        }
        if i == n {
            return Some(shape);
        }
    }
    None
}

fn count(arity: Arity) -> String {
    match arity {
        Arity { min, max: None } => format!("{min} or more"),
        Arity {
            min,
            max: Some(max),
        } if min == max => min.to_string(),
        Arity {
            min,
            max: Some(max),
        } => format!("{min} to {max}"),
    }
}

/// `; did you mean …?` with the closest name, if one is close.
pub(super) fn did_you_mean<'n>(name: &str, known: impl Iterator<Item = &'n str>) -> String {
    match similar(name, known).first() {
        Some(known) => format!("; did you mean `{known}`?"),
        None => String::new(),
    }
}

impl Test {
    /// Whether only nodes can match.
    pub(super) fn needs_node(&self) -> bool {
        match self {
            Test::Kinds(_) | Test::Node(_) | Test::Parent(_) | Test::Sequence(_) => true,
            Test::Capture(_, test) => test.needs_node(),
            Test::All(tests) => tests.iter().any(Test::needs_node),
            Test::Any(tests) => tests.iter().all(Test::needs_node),
            _ => false,
        }
    }

    /// Whether matching can set a `_name`.
    fn sets_name(&self) -> bool {
        match self {
            Test::Set(_) => true,
            Test::Capture(_, test)
            | Test::Not(test)
            | Test::Parent(test)
            | Test::Descend(test, _) => test.sets_name(),
            Test::All(tests) | Test::Any(tests) => tests.iter().any(Test::sets_name),
            Test::Sequence(sequence) => {
                sequence.head.as_ref().is_some_and(Test::sets_name) || sequence.items.set_name()
            }
            _ => false,
        }
    }

    /// Whether something in a place of this shape can match.
    fn can_be(&self, shape: Shape) -> bool {
        let is_name = matches!(
            shape,
            Shape::Name | Shape::NameOrNil | Shape::NameIfAny | Shape::Letters
        );
        let is_node = matches!(shape, Shape::One | Shape::Opt | Shape::Rest);
        match self {
            Test::Kinds(_) | Test::Node(_) | Test::Sequence(_) | Test::Parent(_) => is_node,
            // A string's contents have the same shape as a number.
            Test::Literal(literal) => literal_can_be(literal, is_name, is_node),
            Test::OneOf(literals) => {
                let fits = |literal| literal_can_be(literal, is_name, is_node);
                literals.iter().any(fits)
            }
            Test::Nil => matches!(shape, Shape::Opt | Shape::NameOrNil | Shape::Rest),
            Test::Capture(_, test) => test.can_be(shape),
            Test::Any(tests) => tests.iter().any(|test| test.can_be(shape)),
            Test::All(tests) => tests.iter().all(|test| test.can_be(shape)),
            _ => true,
        }
    }
}

fn literal_can_be(literal: &Literal, is_name: bool, is_node: bool) -> bool {
    match literal {
        Literal::Symbol(_) => is_name,
        _ => !is_name && !is_node,
    }
}

impl Items {
    fn set_name(&self) -> bool {
        self.items.iter().any(|item| match &item.step {
            Step::One(test) | Step::Repeat { test, .. } => test.sets_name(),
            Step::Rest(_) => false,
            Step::AnyOrder { tests, .. } => tests.iter().any(Test::sets_name),
            Step::Union(branches) => branches.iter().any(Items::set_name),
        })
    }
}
