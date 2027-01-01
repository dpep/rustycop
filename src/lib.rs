//! A very fast RuboCop replacement. See `docs/internal/DESIGN.md`.

// Until the foundation lands, most of the skeleton has no caller.
#![allow(dead_code)]

pub mod cli;
mod config;
mod cop;
#[warn(clippy::disallowed_methods)]
mod cops;
#[doc(hidden)]
pub mod dev;
mod directive;
mod engine;
mod fallback;
mod pattern;
#[doc(hidden)]
pub mod rubycop;
mod scopes;
mod source;
pub mod testing;
mod tree;
mod versions;

/// Compiles the cop in the guide.
#[cfg(doctest)]
#[doc = include_str!("../docs/porting-cops.md")]
struct PortingCops;

/// Everything a cop may use. Built-in cops import from here too.
///
/// Unstable until the first batch of built-in cops has been ported on it.
pub mod plugin {
    pub use crate::config::{ConfigError, CopConfig, Map, RubyRegex, Value};
    pub use crate::cop::{Cop, CopDef, CopMeta, Cx, Fixer, Interests, Offense, Plugin, Severity};
    pub use crate::cops::support;
    pub use crate::directive::{Directive, DisabledLines, FileDirectives, Mode, WrittenDirective};
    pub use crate::pattern::{
        Arg, Capture, FromCapture, FromCaptures, Function, Pattern, PatternError, RuleDef,
        RuleFailure, RuleFile, RuleProblem, RustFunction, Supplying, Warning,
    };
    pub use crate::scopes::{Assignment, Reference, Scope, Variable};
    pub use crate::source::{Comment, LineTally, Source, Span, Token, TokenKind};
    pub use crate::tree::{
        Ast, Children, Descendants, Diagnostic, Kind, Literal, Node, NodeId, Part, Slot, Slots,
    };
}
