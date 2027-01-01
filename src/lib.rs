//! A very fast RuboCop replacement. See `docs/internal/DESIGN.md`.

// Until the foundation lands, most of the skeleton has no caller.
#![allow(dead_code)]

pub mod cli;
mod config;
mod cop;
mod cops;
mod directive;
mod engine;
mod source;
mod tree;

/// Everything a cop may use. Built-in cops import from here too.
///
/// Unstable until the first batch of built-in cops has been ported on it.
pub mod plugin {
    pub use crate::config::{ConfigError, CopConfig, Value};
    pub use crate::cop::{Cop, CopDef, CopMeta, Cx, Fixer, Interests, Offense, Plugin, Severity};
    pub use crate::source::{Comment, Source, Span, Token, TokenKind};
    pub use crate::tree::{
        Ast, Children, Descendants, Diagnostic, Kind, Literal, Node, NodeId, Part, Slot, Slots,
    };
}

/// For this repository's examples and scripts. Not part of the API.
#[doc(hidden)]
pub mod dev {
    pub use crate::source::Source;
    pub use crate::tree::{Ast, ParseError, RubyVersion, dump};
}
