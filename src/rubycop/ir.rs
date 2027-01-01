//! A cop, ready to run: what `lower` makes of its source.

use super::facts::Kinds;
use super::value::Const;
use crate::pattern::Pattern;
use std::sync::Arc;

/// Something that only Ruby can do, and where the cop does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub path: Arc<str>,
    /// From 1.
    pub line: u32,
    /// Such as `` `File.exist?` ``.
    pub what: String,
}

/// `lib/cops/no_sleep.rb:12: File.exist?`
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.path, self.line, self.what)
    }
}

/// A line of the cop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) file: u16,
    pub(super) line: u32,
}

#[derive(Debug, Default)]
pub(super) struct Program {
    /// The files that places refer to.
    pub(super) files: Vec<Arc<str>>,
    pub(super) methods: Vec<Method>,
    pub(super) matchers: Vec<Matcher>,
    pub(super) constants: Vec<Const>,
    /// The instance variables' names.
    pub(super) ivars: Vec<String>,
    /// Whether the cop extends `AutoCorrector`. RuboCop raises when one that
    /// doesn't makes an edit.
    pub(super) corrects: bool,
    /// The cop's own `message` method.
    pub(super) message_method: Option<usize>,
    pub(super) message_constant: Option<usize>,
    /// What the cop may turn out to need Ruby for.
    pub(super) escapes: Vec<Refusal>,
}

impl Program {
    pub(super) fn refusal(&self, at: Place, what: impl Into<String>) -> Refusal {
        Refusal {
            path: self.files[usize::from(at.file)].clone(),
            line: at.line,
            what: what.into(),
        }
    }
}

#[derive(Debug)]
pub(super) struct Method {
    pub(super) name: String,
    pub(super) params: usize,
    /// Local variables, its parameters first.
    pub(super) slots: usize,
    pub(super) body: Expr,
    pub(super) at: Place,
}

/// What `def_node_matcher` or `def_node_search` defines.
#[derive(Debug)]
pub(super) struct Matcher {
    pub(super) name: String,
    pub(super) pattern: Pattern,
    /// `%1`, `%2` ...
    pub(super) positional: usize,
    /// What the pattern needs, under the name it knows it by.
    pub(super) supplies: Vec<(String, Supply)>,
    pub(super) search: bool,
    pub(super) at: Place,
}

#[derive(Debug)]
pub(super) enum Supply {
    /// An argument of the matcher, from 0.
    Positional(usize),
    Named(String),
    Constant(usize),
    /// A method of the cop that `#name` calls.
    Method(Callee),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Callee {
    Method(usize),
    Matcher(usize),
}

#[derive(Debug)]
pub(super) struct Block {
    pub(super) params: Params,
    /// The variables that are new in each run of it.
    pub(super) locals: Vec<usize>,
    pub(super) body: Expr,
}

#[derive(Debug)]
pub(super) enum Params {
    /// `|a, b|` and `_1, _2`, by slot.
    Each(Vec<usize>),
    /// `it`, and `_1` on its own, which don't take an array apart.
    Whole(usize),
}

/// What a method is given after its arguments.
#[derive(Debug)]
pub(super) enum Given {
    Block(Block),
    /// `&:name`
    Send(Box<Call>),
    /// `&method(:name)`
    Own(Callee),
}

#[derive(Debug)]
pub(super) struct Call {
    pub(super) receiver: Expr,
    pub(super) name: Name,
    pub(super) args: Vec<Expr>,
    pub(super) keywords: Vec<(String, Expr)>,
    pub(super) given: Option<Given>,
    /// `&.`
    pub(super) safe: bool,
    pub(super) at: Place,
}

/// What is called.
#[derive(Debug)]
pub(super) enum Name {
    /// `foo_type?` of a node.
    HasKind(Kinds),
    /// A question that `src/pattern` knows the answer to.
    Asks(Box<str>, Box<Pattern>, Kinds),
    Method(super::methods::Method),
}

#[derive(Debug)]
pub(super) struct AddOffense {
    pub(super) at: Expr,
    pub(super) message: Option<Expr>,
    pub(super) severity: Option<Expr>,
    pub(super) fix: Option<Given>,
    pub(super) place: Place,
}

#[derive(Debug)]
pub(super) enum Expr {
    Nil,
    True,
    False,
    Int(i64),
    Float(f64),
    Sym(String),
    Str(String),
    /// `"a#{b}"`
    Join(Vec<Expr>, Place),
    Regex(Box<super::regex::Regex>),
    Array(Vec<Item>, Place),
    /// From, to, and whether it leaves the last out.
    Ints(Box<(Expr, Expr)>, bool, Place),
    Constant(usize),
    Class(Class),
    Local(usize),
    SetLocal(usize, Box<Expr>),
    /// `a, b = c`
    Unpack(Vec<usize>, Box<Expr>, Place),
    Ivar(usize),
    SetIvar(usize, Box<Expr>),
    Seq(Vec<Expr>),
    If(Box<(Expr, Expr, Expr)>),
    And(Box<(Expr, Expr)>),
    Or(Box<(Expr, Expr)>),
    /// Condition and body.
    While(Box<(Expr, Expr)>),
    Return(Box<Expr>),
    Next(Box<Expr>),
    Break(Box<Expr>),
    Call(Box<Call>),
    /// A method or matcher of the cop's own.
    Own(
        Callee,
        Vec<Expr>,
        Vec<(String, Expr)>,
        Option<Box<Given>>,
        Place,
    ),
    /// `format(text, name: value)`
    Format(Box<Expr>, Vec<Expr>, Vec<(String, Expr)>, Place),
    AddOffense(Box<AddOffense>),
    IgnoreNode(Box<Expr>, Place),
    PartOfIgnored(Box<Expr>, Place),
    Source,
    /// Ruby has to do this.
    Escape(Box<Refusal>),
}

#[derive(Debug)]
pub(super) enum Item {
    One(Expr),
    /// `*list`
    All(Expr),
}

/// The classes that a cop can ask about with `is_a?`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Symbol,
    String,
    Integer,
    Array,
    Node,
}

impl Class {
    pub(super) fn named(path: &str) -> Option<Self> {
        Some(match path.trim_start_matches("::") {
            "Symbol" => Class::Symbol,
            "String" => Class::String,
            "Integer" => Class::Integer,
            "Array" => Class::Array,
            "RuboCop::AST::Node" | "AST::Node" | "Parser::AST::Node" => Class::Node,
            _ => return None,
        })
    }
}
