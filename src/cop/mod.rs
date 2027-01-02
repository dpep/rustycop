//! The API cops are written on.

mod allowed;
mod cx;
mod fixer;

pub use allowed::{Allowed, Settings};
pub use cx::Cx;
pub(crate) use cx::{Found, Hook, Problem, Scratch, Suppresses};
pub use fixer::Fixer;

use crate::config::{ConfigError, CopConfig, CopInfo, PluginConfig};
use crate::source::Span;
use crate::tree::{Kind, Node};
use std::borrow::Cow;
use std::sync::Arc;

/// One rule. It is built once per config and shared by every file and thread, so
/// it holds options, and keeps what it learns about a file in `Cx::state`.
pub trait Cop: Send + Sync {
    /// Asked once.
    fn interests(&self) -> Interests;
    /// Before any node, as RuboCop's `on_new_investigation`.
    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        cx.not_overridden(Hook::Start);
    }
    fn on_node<'a>(&self, _node: Node<'a>, _cx: &mut Cx<'a>) {}
    /// After a node's children, for kinds named in `Interests::leave`.
    fn on_leave<'a>(&self, _node: Node<'a>, _cx: &mut Cx<'a>) {}
    /// After every node, as RuboCop's `on_investigation_end`.
    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        cx.not_overridden(Hook::End);
    }
}

pub(crate) type NewCop = dyn Fn(&CopConfig) -> Result<Box<dyn Cop>, ConfigError> + Send + Sync;

/// A cop's name, and how it is made.
#[derive(Clone)]
#[non_exhaustive]
pub struct CopDef {
    pub name: Cow<'static, str>,
    pub(crate) meta: CopMeta,
    pub(crate) new: Arc<NewCop>,
}

impl CopDef {
    /// `build` is called once per resolved config: parse options and regexes
    /// there.
    pub fn new<C: Cop + 'static>(
        name: impl Into<Cow<'static, str>>,
        build: impl Fn(&CopConfig) -> Result<C, ConfigError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            meta: CopMeta::default(),
            new: Arc::new(move |config| Ok(Box::new(build(config)?))),
        }
    }

    /// RuboCop's `minimum_target_ruby_version`.
    pub fn min_ruby(mut self, major: u8, minor: u8) -> Self {
        self.meta.min_ruby = Some((major, minor));
        self
    }

    /// RuboCop's `maximum_target_ruby_version`.
    pub fn max_ruby(mut self, major: u8, minor: u8) -> Self {
        self.meta.max_ruby = Some((major, minor));
        self
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CopMeta {
    pub(crate) min_ruby: Option<(u8, u8)>,
    pub(crate) max_ruby: Option<(u8, u8)>,
}

impl CopMeta {
    /// Whether the cop has anything to say to code for this Ruby.
    pub(crate) fn supports(&self, ruby: (u8, u8)) -> bool {
        self.min_ruby.is_none_or(|min| min <= ruby) && self.max_ruby.is_none_or(|max| ruby <= max)
    }
}

/// Cops and their `default.yml`, for `cli::main_with`.
pub struct Plugin {
    pub(crate) name: Cow<'static, str>,
    pub(crate) version: Cow<'static, str>,
    pub(crate) default_yml: Cow<'static, str>,
    pub(crate) cops: Vec<CopDef>,
}

impl Plugin {
    /// `name` is what config may list under `plugins`, such as `rubocop-discourse`.
    /// `default_yml` has a section for each cop, with the defaults of its options.
    pub fn new(
        name: impl Into<Cow<'static, str>>,
        version: impl Into<Cow<'static, str>>,
        default_yml: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            default_yml: default_yml.into(),
            cops: Vec::new(),
        }
    }

    #[must_use]
    pub fn cop(mut self, cop: CopDef) -> Self {
        self.cops.push(cop);
        self
    }

    pub(crate) fn config(&self) -> PluginConfig {
        let info = |cop: &CopDef| CopInfo {
            corrects: None,
            min_ruby: cop.meta.min_ruby,
            max_ruby: cop.meta.max_ruby,
            origin: Some(self.name.to_string()),
        };
        let cops = self
            .cops
            .iter()
            .map(|cop| (cop.name.to_string(), info(cop)));
        PluginConfig {
            name: self.name.to_string(),
            version: self.version.to_string(),
            default_yml: self.default_yml.to_string(),
            cops: cops.collect(),
        }
    }
}

/// Which nodes a cop is called for. Narrow is fast.
#[derive(Clone, Debug, Default)]
pub struct Interests {
    pub(crate) kinds: Vec<Kind>,
    pub(crate) leave: Vec<Kind>,
    pub(crate) sends: Vec<String>,
    pub(crate) calls: Vec<String>,
    pub(crate) call_prefixes: Vec<String>,
    pub(crate) blocks_of: Vec<String>,
    pub(crate) plain_blocks_of: Vec<String>,
    pub(crate) consts: Vec<String>,
    pub(crate) setters: bool,
    pub(crate) every_call: bool,
    pub(crate) multiline: bool,
    pub(crate) tokens: bool,
    pub(crate) directives: bool,
}

impl Interests {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Csend` is every `a&.b`, which are few.
    ///
    /// # Panics
    /// On `Send`: name the methods, or say `every_call`.
    pub fn kinds(mut self, kinds: &[Kind]) -> Self {
        assert!(
            !kinds.contains(&Kind::Send),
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

    /// The `calls` of all methods whose name starts so, as `find_by_`.
    pub fn calls_starting_with(mut self, prefix: &str) -> Self {
        self.call_prefixes.push(prefix.into());
        self
    }

    /// The `sends` of all methods that are named like a setter: `a.foo = 1`, `a[0] = 1`
    /// and `a.foo=(1)`, which `is_setter_method` tells apart.
    pub fn setters(mut self) -> Self {
        self.setters = true;
        self
    }

    /// Blocks whose call has one of these names.
    pub fn blocks_of<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        self.blocks_of
            .extend(names.iter().map(|n| n.as_ref().into()));
        self
    }

    /// The same without blocks that use `_1` or `it`, as RuboCop's `on_block` when it has no
    /// `on_numblock` beside it.
    pub fn plain_blocks_of<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        self.plain_blocks_of
            .extend(names.iter().map(|n| n.as_ref().into()));
        self
    }

    /// Constants of these names, wherever they are looked up: `Foo`, `a::Foo`.
    pub fn consts<S: AsRef<str>>(mut self, names: &[S]) -> Self {
        self.consts.extend(names.iter().map(|n| n.as_ref().into()));
        self
    }

    /// Of all these nodes, only those with a line break in them: a cop about how code is
    /// laid out over lines asks for this first. One call in twenty has any. It says
    /// nothing of `leave`.
    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }

    /// Every method call. Calls are most of a tree, so this is the slow choice, unless
    /// `multiline` goes with it.
    pub fn every_call(mut self) -> Self {
        self.every_call = true;
        self
    }

    /// The cop calls `Cx::tokens`. Collecting them costs a fifth of a parse, so a
    /// run without such a cop leaves them out.
    pub fn tokens(mut self) -> Self {
        self.tokens = true;
        self
    }

    /// The cop calls `Cx::directives`, so what it says depends on which cops there are
    /// and which of them config switches on.
    pub fn directives(mut self) -> Self {
        self.directives = true;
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

impl Severity {
    const ALL: [(&'static str, Severity); 6] = [
        ("info", Severity::Info),
        ("refactor", Severity::Refactor),
        ("convention", Severity::Convention),
        ("warning", Severity::Warning),
        ("error", Severity::Error),
        ("fatal", Severity::Fatal),
    ];

    /// RuboCop's name for it.
    pub fn name(self) -> &'static str {
        Self::ALL[self as usize].0
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let named = Self::ALL.iter().find(|(known, _)| *known == name);
        named.map(|(_, severity)| *severity)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Offense {
    pub(crate) at: Span,
    pub(crate) message: Cow<'static, str>,
    /// `None` uses the configured or default severity.
    pub(crate) severity: Option<Severity>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::NodeId;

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
