//! Matching.
//!
//! Follows the code that rubocop-ast's compiler generates (MIT, Copyright (c)
//! Bozhidar Batsov and contributors) step by step: terms are tried in order,
//! repetitions take all they can, and nothing is tried twice.

use super::compile::{Argument, Callee, Compiled, Item, Items, MAX_ARGUMENTS, MAX_NAMES};
use super::compile::{Linear, Sequence, Step, Test};
use super::layout::{Layout, Place as Where, Then};
use super::value::case_eq;
use super::{Arg, Capture, Nested};
use crate::tree::{Node, Slot, Slots};

/// What each `_name` stands for. Ruby's `nil` until it is set.
pub(super) type Names<'a> = [Slot<'a>; MAX_NAMES];

/// What the caller supplies, by name.
pub(super) type Supplied<'e, 'a> = &'e [(&'e str, Arg<'e, 'a>)];

pub(super) const NO_NAMES: Names<'static> = [Slot::Nil; MAX_NAMES];

pub(super) struct Run<'r, 'a> {
    pub(super) supplied: Supplied<'r, 'a>,
    pub(super) names: &'r mut [Slot<'a>],
    /// `None` while finding out whether there is a match at all.
    pub(super) captures: Option<&'r mut [Capture<'a>]>,
    pub(super) subject: Slot<'a>,
}

impl Compiled {
    /// Whether `subject` may match. Settles most that don't, at little cost.
    #[inline]
    pub(super) fn admits(&self, subject: Slot<'_>) -> bool {
        match (&self.gate, subject) {
            (Some(gate), Slot::Node(node)) => gate.admits(node),
            (gate, _) => gate.is_none(),
        }
    }

    /// Whether `subject` matches. Allocates nothing.
    pub(super) fn is_match<'a>(
        &self,
        subject: Slot<'a>,
        supplied: Supplied<'_, 'a>,
        names: &mut [Slot<'a>],
    ) -> bool {
        self.admits(subject) && self.is_match_past_gate(subject, supplied, names)
    }

    /// Whether a subject that `admits` has let through matches.
    pub(super) fn is_match_past_gate<'a>(
        &self,
        subject: Slot<'a>,
        supplied: Supplied<'_, 'a>,
        names: &mut [Slot<'a>],
    ) -> bool {
        let mut run = Run {
            supplied,
            names,
            captures: None,
            subject,
        };
        match (&self.root, subject) {
            (Test::Sequence(sequence), Slot::Node(node)) => match &sequence.layouts[..] {
                // Its gate is the pattern's.
                [layout] => run.by_layout(layout, sequence, node),
                _ => run.sequence(sequence, node),
            },
            _ => run.test(&self.root, subject),
        }
    }

    /// The captures of a match, or `None` if there is none.
    pub(super) fn capture<'a>(
        &self,
        subject: Slot<'a>,
        supplied: Supplied<'_, 'a>,
        names: &mut [Slot<'a>],
    ) -> Option<Vec<Capture<'a>>> {
        let admits = self.admits(subject);
        admits.then(|| self.capture_past_gate(subject, supplied, names))?
    }

    pub(super) fn capture_past_gate<'a>(
        &self,
        subject: Slot<'a>,
        supplied: Supplied<'_, 'a>,
        names: &mut [Slot<'a>],
    ) -> Option<Vec<Capture<'a>>> {
        let mut before = NO_NAMES;
        before[..names.len()].copy_from_slice(names);
        if !self.is_match_past_gate(subject, supplied, names) {
            return None;
        }
        let mut captures = vec![Capture::One(Slot::Nil); self.captures];
        if !captures.is_empty() {
            names.copy_from_slice(&before[..names.len()]);
            let mut run = Run {
                supplied,
                names,
                captures: Some(&mut captures),
                subject,
            };
            run.test(&self.root, subject);
        }
        Some(captures)
    }
}

/// Where a sequence has got to. The type is child -1.
#[derive(Clone, Copy)]
struct Place<'a> {
    node: Node<'a>,
    size: i64,
    index: i64,
}

impl<'a> Place<'a> {
    fn left(self) -> u32 {
        (self.size - self.index) as u32
    }

    /// The children from here up to another place.
    fn children(self, until: i64) -> impl Iterator<Item = Slot<'a>> {
        let (from, count) = (self.index.max(0), until - self.index);
        self.node.slots().skip(from as usize).take(count as usize)
    }
}

/// Reads children in order without starting over for each.
struct Reader<'a> {
    node: Node<'a>,
    slots: Slots<'a>,
    /// The index of what `slots` gives next.
    next: i64,
    last: Option<(i64, Slot<'a>)>,
}

impl<'a> Reader<'a> {
    fn new(node: Node<'a>) -> Self {
        Self {
            node,
            slots: node.slots(),
            next: 0,
            last: None,
        }
    }

    fn get(&mut self, index: i64) -> Slot<'a> {
        if let Some((known, slot)) = self.last
            && known == index
        {
            return slot;
        }
        if index < self.next {
            self.slots = self.node.slots();
            self.next = 0;
        }
        let slot = self.slots.nth((index - self.next) as usize);
        let slot = slot.unwrap_or(Slot::Nil);
        self.next = index + 1;
        self.last = Some((index, slot));
        slot
    }
}

impl<'r, 'a> Run<'r, 'a> {
    pub(super) fn test(&mut self, test: &Test, slot: Slot<'a>) -> bool {
        match test {
            Test::Wildcard => true,
            Test::Kinds(kinds) => matches!(slot, Slot::Node(node) if kinds.contains(node.kind())),
            Test::Nil => matches!(slot, Slot::Nil),
            Test::Literal(literal) => literal.accepts(slot),
            Test::OneOf(literals) => literals.iter().any(|literal| literal.is_member(slot)),
            Test::Sequence(sequence) => {
                matches!(slot, Slot::Node(node) if self.sequence(sequence, node))
            }
            _ => self.rarer_test(test, slot),
        }
    }

    /// Apart from `test`, which is small so that it is quick to enter.
    #[inline(never)]
    fn rarer_test(&mut self, test: &Test, slot: Slot<'a>) -> bool {
        match test {
            Test::Any(tests) => tests.iter().any(|test| self.test(test, slot)),
            Test::All(tests) => tests.iter().all(|test| self.test(test, slot)),
            Test::Not(test) => !self.test(test, slot),
            Test::Capture(number, test) => {
                self.keep(*number, || Capture::One(slot));
                self.test(test, slot)
            }
            Test::Set(name) => {
                self.names[*name] = slot;
                true
            }
            Test::Same(name) => case_eq(self.names[*name], slot),
            Test::Node(test) => matches!(slot, Slot::Node(node) if test(node)),
            Test::Parent(test) => match slot {
                Slot::Node(node) => self.parent(test, node),
                _ => false,
            },
            Test::Descend(test, only_nodes) => self.descend(test, *only_nodes, slot),
            Test::Regex(regex) => Arg::Regex(regex).accepts(slot),
            Test::Param(name) => self.supplied(name).accepts(slot),
            Test::Subject => case_eq(self.subject, slot),
            Test::Predicate(ask, arguments) => {
                self.with_arguments(arguments, |args, _| ask(slot, args))
            }
            Test::Call(callee, arguments) => self.with_arguments(arguments, |args, supplied| {
                call(callee, slot, args, supplied)
            }),
            _ => unreachable!("one of `test`'s own"),
        }
    }

    /// The first term of a sequence sees the node's type as a symbol, while
    /// terms that need a node get the node itself.
    fn head(&mut self, test: &Test, node: Node<'a>) -> bool {
        let name = || Slot::Name(node.kind().name());
        match test {
            Test::Kinds(kinds) => kinds.contains(node.kind()),
            Test::Wildcard => true,
            Test::Any(tests) => tests.iter().any(|test| self.head(test, node)),
            Test::All(tests) => tests.iter().all(|test| self.head(test, node)),
            Test::Not(test) => !self.head(test, node),
            Test::Capture(number, test) => {
                self.keep(*number, || Capture::One(name()));
                self.head(test, node)
            }
            Test::Parent(test) => self.parent(test, node),
            Test::Sequence(_) | Test::Descend(..) => self.test(test, Slot::Node(node)),
            _ => self.test(test, name()),
        }
    }

    fn keep(&mut self, number: usize, capture: impl FnOnce() -> Capture<'a>) {
        if let Some(captures) = &mut self.captures {
            captures[number] = capture();
        }
    }

    fn parent(&mut self, test: &Test, node: Node<'a>) -> bool {
        let parent = node.parent();
        parent.is_some_and(|parent| self.test(test, Slot::Node(parent)))
    }

    fn descend(&mut self, test: &Test, only_nodes: bool, slot: Slot<'a>) -> bool {
        match slot {
            Slot::Node(node) if only_nodes => node
                .each_node()
                .any(|node| self.test(test, Slot::Node(node))),
            Slot::Node(node) => {
                self.test(test, slot) || node.slots().any(|child| self.descend(test, false, child))
            }
            _ => self.test(test, slot),
        }
    }

    fn supplied(&self, name: &str) -> Arg<'r, 'a> {
        let found = self.supplied.iter().find(|(known, _)| *known == name);
        found.expect("checked before matching").1
    }

    fn with_arguments<R>(
        &self,
        arguments: &[Argument],
        then: impl FnOnce(&[Arg<'_, 'a>], Supplied<'_, 'a>) -> R,
    ) -> R {
        let nested = |test| {
            Arg::Nested(Nested {
                test,
                names: self.names,
                supplied: self.supplied,
                subject: self.subject,
            })
        };
        let mut args = [Arg::Slot(Slot::Nil); MAX_ARGUMENTS];
        for (arg, argument) in args.iter_mut().zip(arguments) {
            *arg = match argument {
                Argument::Literal(literal) => literal.as_arg(),
                Argument::Regex(regex) => Arg::Regex(regex),
                Argument::Name(name) => Arg::Slot(self.names[*name]),
                Argument::Param(name) => self.supplied(name),
                Argument::Subject => Arg::Slot(self.subject),
                Argument::Test(test) => nested(test),
            };
        }
        then(&args[..arguments.len()], self.supplied)
    }

    fn sequence(&mut self, sequence: &Sequence, node: Node<'a>) -> bool {
        if sequence.layouts.is_empty() {
            return self.walk(sequence, node);
        }
        match Layout::admitting(&sequence.layouts, node) {
            Some(layout) => self.by_layout(layout, sequence, node),
            None => false,
        }
    }

    fn by_layout(&mut self, layout: &Layout, sequence: &Sequence, node: Node<'a>) -> bool {
        let test = |item: usize| match &sequence.items.items[item].step {
            Step::One(test) => test,
            _ => unreachable!("a place has one test"),
        };
        let Then::Places { places, open } = &layout.then else {
            return self.walk(sequence, node);
        };
        if let Some(item) = layout.name
            && self.captures.is_some()
        {
            self.test(test(item), node.data());
        }
        let mut children = node.children();
        for &(place, item) in places {
            let child = match place {
                Where::Child => children.next(),
                Where::Optional(bit) if node.optionals() & bit == 0 => None,
                Where::Optional(_) => children.next(),
                Where::Data => {
                    if !self.test(test(item), node.data()) {
                        return false;
                    }
                    continue;
                }
            };
            let matches = match (child, test(item)) {
                (None, _) if matches!(place, Where::Child) => false,
                (_, Test::Wildcard) => true,
                (Some(child), Test::Kinds(kinds)) => kinds.contains(child.kind()),
                (Some(child), Test::Sequence(sequence)) => self.sequence(sequence, child),
                (child, test) => self.test(test, child.map_or(Slot::Nil, Slot::Node)),
            };
            if !matches {
                return false;
            }
        }
        *open || children.is_empty()
    }

    /// Goes through the children by position. Kept out of the way of matching by
    /// layout, which needs none of its variables.
    #[inline(never)]
    fn walk(&mut self, sequence: &Sequence, node: Node<'a>) -> bool {
        match (&sequence.linear, &sequence.head) {
            (Some(linear), Some(head)) => self.linear(*linear, head, &sequence.items, node),
            (_, head) => {
                // Cheap, and sets no name.
                if matches!(head, Some(Test::Kinds(kinds)) if !kinds.contains(node.kind())) {
                    return false;
                }
                let size = node.slots().count() as i64;
                let index = if head.is_some() { 0 } else { -1 };
                let mut place = Place { node, size, index };
                if !sequence.items.arity.contains(place.left()) {
                    return false;
                }
                head.as_ref().is_none_or(|head| self.head(head, node))
                    && self.items(&sequence.items, &mut place, &mut Reader::new(node))
            }
        }
    }

    fn linear(&mut self, linear: Linear, head: &Test, items: &Items, node: Node<'a>) -> bool {
        if linear.count_first && !items.arity.contains(node.slots().count() as u32) {
            return false;
        }
        if !self.head(head, node) {
            return false;
        }
        let mut slots = node.slots();
        for item in &items.items {
            let Step::One(test) = &item.step else {
                // The `...` at the end.
                return true;
            };
            let Some(slot) = slots.next() else {
                return false;
            };
            if !self.test(test, slot) {
                return false;
            }
        }
        linear.open_ended || slots.next().is_none()
    }

    fn items(&mut self, items: &Items, place: &mut Place<'a>, reader: &mut Reader<'a>) -> bool {
        items.arity.contains(place.left())
            && items
                .items
                .iter()
                .all(|item| self.item(item, place, reader))
    }

    fn item(&mut self, item: &Item, place: &mut Place<'a>, reader: &mut Reader<'a>) -> bool {
        let start = *place;
        // As many as what follows can spare.
        let spare = place.left().saturating_sub(item.after.min);
        // Whether what follows can take all that is left.
        let can_stop = |place: &Place<'a>| item.after.max.is_none_or(|max| place.left() <= max);
        match &item.step {
            Step::One(test) => {
                let found = if place.index < 0 {
                    self.head(test, place.node)
                } else {
                    let slot = reader.get(place.index);
                    self.test(test, slot)
                };
                place.index += 1;
                found
            }
            Step::Rest(capture) => {
                place.index += i64::from(spare);
                if let Some(number) = capture {
                    self.keep(*number, || range(start, place.index));
                }
                true
            }
            Step::Repeat {
                test,
                arity,
                captures,
            } => {
                let most = arity.max.map_or(spare, |max| max.min(spare));
                let mut rows: Vec<Vec<Capture<'a>>> = Vec::new();
                for count in 0..most {
                    let slot = reader.get(place.index);
                    if !self.test(test, slot) {
                        if count < arity.min || !can_stop(place) {
                            return false;
                        }
                        break;
                    }
                    if let Some(all) = self.captures.as_ref().filter(|_| !captures.is_empty()) {
                        rows.push(all[captures.clone()].to_vec());
                    }
                    place.index += 1;
                }
                // One list for each capture, rather than one for each child.
                for (column, number) in captures.clone().enumerate() {
                    let column = || rows.iter().map(|row| row[column].clone()).collect();
                    self.keep(number, || Capture::Many(column()));
                }
                true
            }
            Step::AnyOrder {
                tests,
                rest,
                names,
                capture,
            } => {
                for &name in names {
                    self.names[name] = Slot::Nil;
                }
                let most = if rest.is_some() {
                    spare
                } else {
                    tests.len() as u32
                };
                let all = u64::MAX >> (64 - tests.len());
                let mut matched: u64 = 0;
                let mut others = Vec::new();
                for _ in 0..most {
                    let slot = reader.get(place.index);
                    let open = |i: &usize| matched & (1 << i) == 0;
                    let found = (0..tests.len())
                        .filter(open)
                        .find(|&i| self.test(&tests[i], slot));
                    match (found, rest) {
                        (Some(i), _) => matched |= 1 << i,
                        (None, None) => return false,
                        (None, Some(None)) => {}
                        (None, Some(Some(_))) => {
                            if self.captures.is_some() {
                                others.push(Capture::One(slot));
                            }
                        }
                    }
                    place.index += 1;
                }
                if matched != all {
                    return false;
                }
                if let Some(Some(number)) = rest {
                    self.keep(*number, || Capture::Many(others));
                }
                if let Some(number) = capture {
                    self.keep(*number, || range(start, place.index));
                }
                true
            }
            Step::Union(branches) => branches.iter().any(|branch| {
                *place = start;
                self.items(branch, place, reader)
            }),
        }
    }
}

/// The children between two places, as a capture.
fn range<'a>(from: Place<'a>, until: i64) -> Capture<'a> {
    Capture::Many(from.children(until).map(Capture::One).collect())
}

/// Calls a function with what a pattern gives it.
fn call<'a>(
    callee: &Callee,
    slot: Slot<'a>,
    args: &[Arg<'_, 'a>],
    supplied: Supplied<'_, 'a>,
) -> bool {
    let pattern = match callee {
        Callee::Rust(function) => return function(slot, args),
        Callee::Param(name) => {
            let found = supplied.iter().find(|(known, _)| known == name);
            return match found.expect("checked before matching").1 {
                Arg::Call(function) => function(slot, args),
                arg => arg.accepts(slot),
            };
        }
        Callee::Pattern(pattern) => pattern,
        Callee::Shared(pattern) => &**pattern,
    };
    const NUMBERS: [&str; MAX_ARGUMENTS] = ["1", "2", "3", "4"];
    let mut given = [("", Arg::Slot(Slot::Nil)); MAX_ARGUMENTS];
    for (given, (number, arg)) in given.iter_mut().zip(NUMBERS.into_iter().zip(args)) {
        *given = (number, *arg);
    }
    let compiled = pattern.compiled();
    let given = &given[..args.len()];
    compiled.check_supplied(given);
    let mut names = NO_NAMES;
    if compiled.captures != 1 {
        return compiled.is_match(slot, given, &mut names);
    }
    // In Ruby the matcher returns its one capture, and `nil` is no match.
    let captures = compiled.capture(slot, given, &mut names);
    captures.is_some_and(|found| !matches!(found[0], Capture::One(Slot::Nil)))
}
