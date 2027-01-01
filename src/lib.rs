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

pub mod plugin {
    //! Everything a cop may use, and all that the built-in cops use.
    //!
    //! A [`Cop`] says in its [`Interests`] which nodes it is called for, and reports to [`Cx`].
    //! [`Pattern`] and the methods of [`Node`] tell nodes apart. [`CopDef`] names a cop and reads
    //! its options from [`CopConfig`], and a [`Plugin`] has the cops for
    //! [`cli::main_with`](crate::cli::main_with). [`testing::check`](crate::testing::check) runs
    //! one in a test.
    //!
    //! The guide is `docs/custom-cops.md`.

    pub use crate::config::{ConfigError, CopConfig, Map, RubyRegex, Value};
    pub use crate::cop::{Cop, CopDef, Cx, Fixer, Interests, Plugin};
    /// What built-in cops share, in files named after RuboCop's mixins.
    ///
    /// **Unstable:** it follows the built-in cops, so any release may change it. The rest of
    /// `plugin` only breaks with the version number.
    pub use crate::cops::support;
    pub use crate::directive::{Directive, DisabledLines, FileDirectives, Mode, WrittenDirective};
    pub use crate::pattern::{
        Arg, Capture, FromCapture, FromCaptures, Function, Pattern, PatternError, RustFunction,
        Supplying,
    };
    pub use crate::scopes::{Assignment, Reference, Scope, Variable};
    pub use crate::source::{Comment, LineTally, Source, Span, Token, TokenKind};
    pub use crate::tree::{
        Ast, Children, Descendants, Diagnostic, Kind, Literal, Node, NodeId, Part, Slot, Slots,
    };
}
