//! NodePattern, the language RuboCop's cops describe code in.
//!
//! [`Pattern`] is for cops written in Rust, and `rules` is for cops written in
//! YAML. `docs/custom-cops.md` explains the language.

mod captures;
mod compile;
mod kinds;
mod layout;
mod parse;
mod predicates;
mod roots;
mod rules;
mod run;
mod value;

pub use captures::{Capture, FromCapture, FromCaptures};
pub use rules::{RuleDef, RuleFailure, RuleFile, RuleProblem};

/// Whether a pattern may ask nodes this, as in `send_type?`.
pub(crate) fn is_predicate(name: &str) -> bool {
    predicates::named(name).is_some()
}

use crate::config::RubyRegex;
use crate::tree::{Node, Slot};
use compile::{Compiled, MAX_NAMES, Resolve, Test};
use run::{NO_NAMES, Run, Supplied};
use std::borrow::Cow;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

/// A NodePattern. Keep it in a `static`, as Ruby cops have `def_node_matcher`:
///
/// ```
/// use rustycop::plugin::{Cop, Cx, Interests, Node, Pattern};
///
/// static PARSE: Pattern = Pattern::new("(send (const {nil? cbase} :JSON) :parse $_)");
///
/// struct JsonParse;
///
/// impl Cop for JsonParse {
///     fn interests(&self) -> Interests {
///         Interests::patterns(&[&PARSE])
///     }
///
///     fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
///         if let Some(argument) = PARSE.captures::<Node>(node) {
///             cx.offense(argument, "Use `response.parsed_body`.");
///         }
///     }
/// }
/// ```
///
/// It is compiled on first use, which `Interests::patterns` is.
pub struct Pattern {
    text: Cow<'static, str>,
    functions: &'static [(&'static str, Function)],
    compiled: OnceLock<Compiled>,
}

/// What `#name` in a pattern calls.
#[derive(Clone, Debug)]
pub enum Function {
    Rust(RustFunction),
    /// Another pattern, whose `%1` is the first argument.
    Pattern(&'static Pattern),
    Shared(Arc<Pattern>),
}

/// Gets what stands in the function's place, and its arguments. It may be called
/// twice for one node.
pub type RustFunction = for<'a> fn(Slot<'a>, &[Arg<'_, 'a>]) -> bool;

/// What a pattern compares with that is not written in it: a `%param`, or an
/// argument of a function.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Arg<'e, 'a> {
    /// A symbol.
    Name(&'e str),
    /// A string.
    Str(&'e str),
    /// Any of these symbols.
    Names(&'e [&'e str]),
    Regex(&'e RubyRegex),
    /// Something from the tree. Nodes match by their code.
    Slot(Slot<'a>),
    /// Whatever the function accepts.
    Test(&'e dyn Fn(Slot<'a>) -> bool),
    /// For a `#function?(...)` that depends on more than its arguments.
    Call(&'e dyn Fn(Slot<'a>, &[Arg<'_, 'a>]) -> bool),
    /// A pattern that is an argument.
    #[doc(hidden)]
    Nested(Nested<'e, 'a>),
}

#[derive(Clone, Copy)]
pub struct Nested<'e, 'a> {
    test: &'e Test,
    names: &'e [Slot<'a>],
    supplied: Supplied<'e, 'a>,
    subject: Slot<'a>,
}

impl<'a> Arg<'_, 'a> {
    /// Ruby's `arg === slot`.
    pub fn accepts(self, slot: Slot<'a>) -> bool {
        match self {
            Arg::Name(name) => matches!(slot, Slot::Name(other) if other == name),
            Arg::Str(text) => {
                matches!(slot, Slot::Value(crate::tree::Literal::Str(other)) if other == text)
            }
            Arg::Names(names) => matches!(slot, Slot::Name(name) if names.contains(&name)),
            Arg::Regex(regex) => match slot {
                Slot::Name(text) | Slot::Value(crate::tree::Literal::Str(text)) => {
                    regex.is_match(text)
                }
                _ => false,
            },
            Arg::Slot(known) => value::case_eq(known, slot),
            Arg::Test(test) => test(slot),
            Arg::Call(function) => function(slot, &[]),
            Arg::Nested(nested) => nested.accepts(slot),
        }
    }

    /// The symbol or string it is, if it is one.
    pub fn text(&self) -> Option<&str> {
        match self {
            Arg::Name(text) | Arg::Str(text) => Some(text),
            Arg::Slot(Slot::Name(text) | Slot::Value(crate::tree::Literal::Str(text))) => {
                Some(text)
            }
            _ => None,
        }
    }
}

impl<'a> Nested<'_, 'a> {
    fn accepts(self, slot: Slot<'a>) -> bool {
        // An argument sets no names, so what it does to the copy is lost on nobody.
        let mut names = NO_NAMES;
        names[..self.names.len()].copy_from_slice(self.names);
        let mut run = Run {
            supplied: self.supplied,
            names: &mut names,
            captures: None,
            subject: self.subject,
        };
        run.test(self.test, slot)
    }
}

/// A mistake in a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternError {
    pub message: String,
    /// The bytes of the pattern it is about.
    pub at: Range<usize>,
    /// The line of the pattern that has them, and the column there.
    line: String,
    column: usize,
}

impl PatternError {
    fn new(text: &str, at: Range<usize>, message: impl Into<String>) -> Self {
        let start = text[..at.start]
            .rfind('\n')
            .map_or(0, |newline| newline + 1);
        let line = text[start..].lines().next().unwrap_or_default();
        Self {
            message: message.into(),
            line: line.to_owned(),
            column: text[start..at.start].chars().count(),
            at,
        }
    }
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let room = self.line.chars().count().saturating_sub(self.column);
        let carets = "^".repeat(self.at.len().clamp(1, room.max(1)));
        let column = self.column;
        write!(
            f,
            "{}\n  {}\n  {:column$}{carets}",
            self.message, self.line, ""
        )
    }
}

impl std::error::Error for PatternError {}

/// Something in a pattern that is valid but can't be meant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub message: String,
    /// The bytes of the pattern it is about.
    pub at: Range<usize>,
}

impl Pattern {
    /// # Panics
    /// On first use, if the pattern is invalid.
    pub const fn new(text: &'static str) -> Self {
        Self::with_functions(text, &[])
    }

    /// A pattern that calls functions: `#foo?` calls the one named `foo?`.
    ///
    /// # Panics
    /// On first use, if the pattern is invalid.
    pub const fn with_functions(
        text: &'static str,
        functions: &'static [(&'static str, Function)],
    ) -> Self {
        Self {
            text: Cow::Borrowed(text),
            functions,
            compiled: OnceLock::new(),
        }
    }

    /// A pattern that isn't known to be valid.
    ///
    /// # Errors
    /// When it is not.
    pub fn parse(text: impl Into<String>) -> Result<Self, PatternError> {
        let text = text.into();
        let compiled = compile(&text, None, &|_| None)?;
        Ok(Self::of(text, compiled))
    }

    fn of(text: String, compiled: Compiled) -> Self {
        Self {
            text: text.into(),
            functions: &[],
            compiled: compiled.into(),
        }
    }

    fn compiled(&self) -> &Compiled {
        self.compiled.get_or_init(|| {
            let find = |name: &str| {
                let function = self.functions.iter().find(|(known, _)| *known == name);
                function.map(|(_, function)| function.clone())
            };
            compile(&self.text, None, &find).unwrap_or_else(|err| panic!("{err}"))
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The names that [`Pattern::with`] has to supply.
    pub fn needs(&self) -> &[String] {
        &self.compiled().needs
    }

    /// What is probably wrong with it, though it is valid.
    pub fn warnings(&self) -> &[Warning] {
        &self.compiled().warnings
    }

    /// Why every cop that uses it is slow, if so.
    pub fn is_broad(&self) -> Option<&'static str> {
        self.compiled().roots.complaint()
    }

    /// # Panics
    /// When the pattern has a `%param` or an unknown `#function`: see `with`.
    pub fn matches(&self, node: Node<'_>) -> bool {
        self.with(&[]).matches(node)
    }

    /// What a match captured, or `None` if there is no match:
    ///
    /// ```
    /// # use rustycop::plugin::{Node, Pattern};
    /// # fn check(node: Node) -> Option<()> {
    /// static ASSIGN: Pattern = Pattern::new("(send $_ :[]= $_ ${str sym} ...)");
    /// let (receiver, key, value) = ASSIGN.captures::<(Option<Node>, Node, Node)>(node)?;
    /// # Some(()) }
    /// ```
    ///
    /// A single capture comes without a tuple, and `$...` as a `Vec`.
    ///
    /// # Panics
    /// When the type asks for another number of captures than the pattern has, or
    /// for another kind than was found: ask for an `Option` where the pattern
    /// lets `nil` through. Also when `matches` panics.
    pub fn captures<'a, T: FromCaptures<'a>>(&self, node: Node<'a>) -> Option<T> {
        self.with(&[]).captures(node)
    }

    /// Supplies what the pattern leaves open: `%1` under the name `1`, `%name`
    /// and `NAME` under `name` and `NAME`, and `#foo?` under `foo?`.
    ///
    /// ```
    /// # use rustycop::plugin::{Arg, Node, Pattern};
    /// # fn check(node: Node, allowed: &[&str]) {
    /// static CALL: Pattern = Pattern::new("(send nil? %allowed ...)");
    /// CALL.with(&[("allowed", Arg::Names(allowed))]).matches(node);
    /// # }
    /// ```
    pub fn with<'p, 'a>(&'p self, supplied: Supplied<'p, 'a>) -> Supplying<'p, 'a> {
        Supplying {
            pattern: self,
            supplied,
        }
    }
}

impl std::fmt::Debug for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

fn compile(
    text: &str,
    earlier: Option<&Compiled>,
    resolve: Resolve<'_>,
) -> Result<Compiled, PatternError> {
    compile::compile(text, &parse::parse(text)?, earlier, resolve)
}

/// A pattern with what it leaves open. See [`Pattern::with`].
#[derive(Clone, Copy)]
pub struct Supplying<'p, 'a> {
    pattern: &'p Pattern,
    supplied: Supplied<'p, 'a>,
}

impl<'a> Supplying<'_, 'a> {
    /// # Panics
    /// When something the pattern needs is not supplied.
    pub fn matches(self, node: Node<'a>) -> bool {
        self.matches_slot(Slot::Node(node))
    }

    /// See [`Pattern::captures`].
    ///
    /// # Panics
    /// As `Pattern::captures`, or when something is not supplied.
    pub fn captures<T: FromCaptures<'a>>(self, node: Node<'a>) -> Option<T> {
        let compiled = self.pattern.compiled();
        assert!(
            compiled.captures == T::COUNT,
            "{:?} captures {} things, not {}",
            self.pattern,
            compiled.captures,
            T::COUNT
        );
        let found = self.capture_list(Slot::Node(node))?;
        T::from_captures(found).map_or_else(|err| panic!("{err}, in {:?}", self.pattern), Some)
    }

    /// Whether the pattern may match, without asking for what it needs.
    pub(crate) fn may_match(self, slot: Slot<'a>) -> bool {
        self.pattern.compiled().admits(slot)
    }

    pub(crate) fn matches_slot(self, slot: Slot<'a>) -> bool {
        let compiled = self.pattern.compiled();
        compiled.check_supplied(self.supplied);
        compiled.admits(slot) && self.matches_past_gate(compiled, slot)
    }

    /// Apart from `matches_slot`, so that a refusal doesn't pay for its variables.
    #[inline(never)]
    fn matches_past_gate(self, compiled: &Compiled, slot: Slot<'a>) -> bool {
        if compiled.names.is_empty() {
            return compiled.is_match_past_gate(slot, self.supplied, &mut []);
        }
        let mut names = NO_NAMES;
        compiled.is_match_past_gate(slot, self.supplied, &mut names)
    }

    /// The captures of a pattern that isn't known until it is read.
    ///
    /// # Panics
    /// When something is not supplied.
    pub fn capture_list(self, slot: Slot<'a>) -> Option<Vec<Capture<'a>>> {
        let compiled = self.pattern.compiled();
        compiled.check_supplied(self.supplied);
        if !compiled.admits(slot) {
            return None;
        }
        compiled.capture(slot, self.supplied, &mut { NO_NAMES })
    }
}

impl Compiled {
    fn check_supplied(&self, supplied: Supplied<'_, '_>) {
        for need in &self.needs {
            assert!(
                supplied.iter().any(|(name, _)| name == need),
                "the pattern needs `{need}`, which was not supplied"
            );
        }
    }
}

const _: () = assert!(MAX_NAMES <= 16);

/// So that the Rust in it is compiled.
#[cfg(doctest)]
#[doc = include_str!("../../docs/custom-cops.md")]
struct CustomCops;
