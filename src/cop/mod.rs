//! The API cops are written on.

use crate::config::{ConfigError, CopConfig};
use crate::source::Span;
use crate::tree::{Ast, Kind, Node, NodeId};
use std::borrow::Cow;
use std::sync::Arc;

pub trait Cop: Send + Sync {
    fn interests(&self) -> Interests;
    /// Before any node, as RuboCop's `on_new_investigation`.
    fn on_start<'a>(&self, _cx: &mut Cx<'a>) {}
    fn on_node<'a>(&self, _node: Node<'a>, _cx: &mut Cx<'a>) {}
    /// After a node's children, for kinds named in `Interests::leave`.
    fn on_leave<'a>(&self, _node: Node<'a>, _cx: &mut Cx<'a>) {}
    /// After every node, as RuboCop's `on_investigation_end`.
    fn on_end<'a>(&self, _cx: &mut Cx<'a>) {}
}

pub(crate) type NewCop = dyn Fn(&CopConfig) -> Result<Box<dyn Cop>, ConfigError> + Send + Sync;

#[derive(Clone)]
pub struct CopDef {
    pub name: Cow<'static, str>,
    pub meta: CopMeta,
    /// Called once per resolved config: parse options and regexes here.
    pub new: Arc<NewCop>,
}

#[derive(Clone, Debug, Default)]
pub struct CopMeta {
    pub min_ruby: Option<(u8, u8)>,
    pub max_ruby: Option<(u8, u8)>,
}

/// A department of cops and its `default.yml`.
pub struct Plugin {
    pub name: Cow<'static, str>,
    pub version: Cow<'static, str>,
    pub default_yml: Cow<'static, str>,
    pub cops: Vec<CopDef>,
}

/// Which nodes a cop is called for. Narrow is fast.
#[derive(Clone, Debug, Default)]
pub struct Interests {
    pub(crate) kinds: Vec<Kind>,
    pub(crate) leave: Vec<Kind>,
    pub(crate) sends: Vec<String>,
    pub(crate) calls: Vec<String>,
    pub(crate) blocks_of: Vec<String>,
    pub(crate) every_call: bool,
}

impl Interests {
    pub fn new() -> Self {
        Self::default()
    }

    /// # Panics
    /// On `Send` or `Csend`: name the methods, or say `every_call`.
    pub fn kinds(mut self, kinds: &[Kind]) -> Self {
        assert!(
            !kinds
                .iter()
                .any(|kind| matches!(kind, Kind::Send | Kind::Csend)),
            "use sends() or calls() with method names, or every_call() if the cop needs them all"
        );
        self.kinds.extend(kinds);
        self
    }

    pub fn leave(mut self, kinds: &[Kind]) -> Self {
        self.leave.extend(kinds);
        self
    }

    /// `foo` and `a.foo`, but not `a&.foo`, as RuboCop's `on_send`.
    pub fn sends<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        self.sends.extend(names.iter().map(|n| n.as_ref().into()));
        self
    }

    /// `foo`, `a.foo` and `a&.foo`.
    pub fn calls<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        self.calls.extend(names.iter().map(|n| n.as_ref().into()));
        self
    }

    /// Blocks whose call has one of these names.
    pub fn blocks_of<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        self.blocks_of
            .extend(names.iter().map(|n| n.as_ref().into()));
        self
    }

    /// Every method call. Calls are most of a tree, so this is the slow choice.
    pub fn every_call(mut self) -> Self {
        self.every_call = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Refactor,
    Convention,
    Warning,
    Error,
    Fatal,
}

#[derive(Clone, Debug)]
pub struct Offense {
    pub at: Span,
    pub message: Cow<'static, str>,
    /// `None` uses the configured or default severity.
    pub severity: Option<Severity>,
}

/// The edits that fix one offense.
#[derive(Clone, Debug, Default)]
pub struct Fixer {
    edits: Vec<(Span, String)>,
}

impl Fixer {
    pub fn replace(&mut self, at: impl Into<Span>, text: impl Into<String>) {
        self.edits.push((at.into(), text.into()));
    }

    pub fn remove(&mut self, at: impl Into<Span>) {
        self.replace(at, "");
    }

    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
}

/// A cop's view of the file being linted.
pub struct Cx<'a> {
    ast: &'a Ast<'a>,
}

impl<'a> Cx<'a> {
    pub fn node(&self, _id: NodeId) -> Node<'a> {
        unimplemented!()
    }

    /// This cop's state for this file.
    pub fn state<T: Default + 'static>(&mut self) -> &mut T {
        unimplemented!()
    }

    pub fn offense(&mut self, at: impl Into<Span>, message: impl Into<Cow<'static, str>>) {
        let offense = Offense {
            at: at.into(),
            message: message.into(),
            severity: None,
        };
        self.report(offense, |_, _| {});
    }

    pub fn offense_with_fix(
        &mut self,
        at: impl Into<Span>,
        message: impl Into<Cow<'static, str>>,
        fix: impl FnOnce(&mut Fixer, &mut Self),
    ) {
        let offense = Offense {
            at: at.into(),
            message: message.into(),
            severity: None,
        };
        self.report(offense, fix);
    }

    /// Runs `fix` at once, in every mode, unless this cop already reported the
    /// range or a directive covers it: whether an offense is correctable is
    /// part of a plain lint run's output.
    pub fn report(&mut self, _offense: Offense, _fix: impl FnOnce(&mut Fixer, &mut Self)) {
        unimplemented!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "every_call()")]
    fn subscribing_to_all_calls_must_be_spelled_out() {
        let _ = Interests::new().kinds(&[Kind::Send]);
    }

    /// A helper taking both must compile: separate lifetimes would not.
    #[test]
    fn node_and_cx_can_be_passed_to_a_helper() {
        fn check<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
            cx.offense_with_fix(node, "msg", |fixer, cx| {
                let _: &mut Vec<NodeId> = cx.state();
                fixer.remove(node);
            });
        }
        struct Sample;
        impl Cop for Sample {
            fn interests(&self) -> Interests {
                Interests::new().sends(&["sleep"])
            }
            fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
                check(node, cx);
            }
        }
        let cop: Box<dyn Cop> = Box::new(Sample);
        assert_eq!(cop.interests().sends, ["sleep"]);
    }
}
