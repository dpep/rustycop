//! A cop, ready to run: what `lower` makes of its source.

use super::facts::{Kinds, nodes_of_class};
use super::loaded::Lacks;
use super::value::Const;
use crate::cop::Severity;
use crate::pattern::Pattern;
use crate::tree::Kind;
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// Something that only Ruby can do, and where the cop does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// Empty for what isn't about any code.
    pub path: Arc<str>,
    /// From 1.
    pub line: u32,
    /// Such as `` `File.exist?` ``.
    pub what: String,
}

/// `lib/cops/no_sleep.rb:12: File.exist?`
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.path.is_empty() {
            true => f.write_str(&self.what),
            false => write!(f, "{}:{}: {}", self.path, self.line, self.what),
        }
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
    /// The instance variables' names, and `Foo.bar` for what a module holds.
    pub(super) ivars: Vec<String>,
    /// The settings it reads.
    pub(super) sections: Vec<Section>,
    /// Whether the cop looks at comments.
    pub(super) wants_comments: bool,
    pub(super) wants_tokens: bool,
    /// Whether the cop extends `AutoCorrector`. RuboCop raises when one that
    /// doesn't makes an edit.
    pub(super) corrects: bool,
    /// Of an offense when neither the cop nor config says.
    pub(super) severity: Option<Severity>,
    /// What the project has to have for the cop to run.
    pub(super) requirements: Vec<Requirement>,
    /// The cop's own `message` method.
    pub(super) message_method: Option<usize>,
    pub(super) message_constant: Option<usize>,
    /// The classes that it has objects of. The first is the cop's own.
    pub(super) types: Vec<Type>,
    /// The methods of modules that are handed on.
    pub(super) modules: Vec<FxHashMap<String, Result<Callee, Refusal>>>,
    /// By the type of a node, the place of its class there.
    pub(super) node_types: Vec<Option<usize>>,
    /// Calls by the names that `public_send` may get.
    pub(super) named: FxHashMap<String, Call>,
    /// The modules whose code it runs, by their place in the library.
    pub(super) uses: Vec<usize>,
    /// What Ruby's `ancestors` should be for the cop, and for each other class that
    /// it makes objects of.
    pub(super) chains: Vec<Vec<usize>>,
    pub(super) lacks: Lacks,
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

/// A class whose source we have.
#[derive(Debug, Default)]
pub(super) struct Type {
    /// Its own path, and those of its mixins and superclasses.
    pub(super) paths: Vec<String>,
    /// Those that something may call without knowing the class. They take their
    /// object as the first argument.
    pub(super) methods: FxHashMap<String, Result<Callee, Refusal>>,
    /// Instance variables, for an object of ours. Those of a cop are elsewhere.
    pub(super) fields: Vec<String>,
    pub(super) initializer: Option<Callee>,
}

/// A `requires_gem` of a cop.
#[derive(Clone, Debug)]
pub(super) struct Requirement {
    pub(super) gem: String,
    pub(super) versions: Vec<String>,
    /// Of the version of Rails that the config targets, and not of the lockfile.
    pub(super) is_target: bool,
}

#[derive(Debug)]
pub(super) struct Method {
    pub(super) name: String,
    pub(super) params: Signature,
    /// Local variables, its parameters first. At least one, so that no two open
    /// methods have theirs at the same place.
    pub(super) slots: usize,
    pub(super) body: Expr,
    pub(super) at: Place,
    /// See `pure::is_pure`.
    pub(super) is_pure: bool,
}

/// A method's parameters.
#[derive(Debug, Default)]
pub(super) struct Signature {
    /// Those that take one value each, and `*rest`.
    pub(super) targets: Targets,
    /// Between those before and after, with their defaults.
    pub(super) optional: Vec<(usize, Expr)>,
    /// A keyword, its place, and its default unless it is required.
    pub(super) keywords: Vec<(String, usize, Option<Expr>)>,
    /// `**rest`
    pub(super) others: Option<usize>,
    pub(super) block: Option<usize>,
}

impl Signature {
    /// How many there are, if they are all of the plain kind. These have the
    /// first slots, in their order.
    pub(super) fn plain(&self) -> Option<usize> {
        let is_plain = self.targets.rest.is_none()
            && self.targets.after.is_empty()
            && self.optional.is_empty()
            && self.keywords.is_empty()
            && self.others.is_none()
            && self.block.is_none();
        let targets = &self.targets.before;
        let all = targets
            .iter()
            .all(|target| matches!(target, Target::Local(_)));
        (is_plain && all).then_some(targets.len())
    }

    pub(super) fn takes_keywords(&self) -> bool {
        !self.keywords.is_empty() || self.others.is_some()
    }
}

/// `a, *b, (c, d)`, as it takes a list apart.
#[derive(Debug, Default)]
pub(super) struct Targets {
    pub(super) before: Vec<Target>,
    /// `*rest`, or a `*` without a name.
    pub(super) rest: Option<Option<usize>>,
    pub(super) after: Vec<Target>,
}

impl Targets {
    /// Whether a block with these parameters takes a lone array apart.
    pub(super) fn takes_apart(&self) -> bool {
        let names = self.before.len() + self.after.len();
        names > 1 || (names == 1 && self.rest.is_some())
    }
}

#[derive(Debug)]
pub(super) enum Target {
    Local(usize),
    Ivar(usize),
    /// Of the object that the method belongs to, which has the first slot.
    Field(usize),
    Apart(Targets),
}

/// A part of the config.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Section {
    /// `cop_config`
    Own,
    /// `config.for_cop("Style/Foo")`
    Cop(String),
    /// `config["Style/Foo"]`, as it is written.
    Raw(String),
    /// `ConfigLoader.default_configuration["Style/Foo"]`
    Default(String),
    IsEnabled(String),
    /// `config.for_enabled_cop("Style/Foo")`
    Enabled(String),
    TargetRuby,
    TargetRails,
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
    /// Its first argument is the object that it was called on.
    pub(super) has_self: bool,
    pub(super) at: Place,
}

#[derive(Debug)]
pub(super) enum Supply {
    /// An argument of the matcher, from 0.
    Positional(usize),
    /// Likewise, for a pattern that asks no more than `equal?(%1)`.
    Identical(usize),
    Named(String),
    Constant(usize),
    /// A method of the cop that `#name` calls.
    Method(Callee),
    /// The same, for one that takes the object as its first argument.
    Own(Callee),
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
    /// It has no `return` or `break`, so it may run after its method has passed it on.
    pub(super) is_lambda: bool,
}

#[derive(Debug)]
pub(super) enum Params {
    /// `|a, b|` and `_1, _2`.
    Each(Targets),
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
    /// `&block`
    Value(Box<Expr>),
    /// What counts how often `to_enum(:name).count` is yielded to.
    Tally,
}

impl Given {
    pub(super) fn ignores_arguments(&self) -> bool {
        match self {
            Given::Block(block) => match &block.params {
                Params::Each(params) => {
                    params.rest.is_none() && params.before.is_empty() && params.after.is_empty()
                }
                Params::Whole(_) => false,
            },
            _ => false,
        }
    }
}

#[derive(Debug)]
pub(super) struct Call {
    pub(super) receiver: Expr,
    pub(super) name: Name,
    /// The name as it is written.
    pub(super) text: Box<str>,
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
    /// Of a class whose source we have.
    Library,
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
    /// `lambda { }`
    Lambda(Box<Given>),
    /// `ignored_node?`
    IsIgnored(Box<Expr>, Place),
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
    /// Keys and values, and `**other` with no value.
    Hash(Vec<(Expr, Option<Expr>)>, Place),
    /// `*list` among arguments.
    Splat(Box<Expr>, Place),
    /// From, to, and whether it leaves the last out.
    Ints(Box<(Expr, Expr)>, bool, Place),
    Constant(usize),
    Class(Class),
    Local(usize),
    SetLocal(usize, Box<Expr>),
    /// `a, b = c`
    Unpack(Targets, Box<Expr>, Place),
    Ivar(usize),
    SetIvar(usize, Box<Expr>),
    /// What a module holds, which outlives the file, so that it has to be set in
    /// this one before it is read.
    Global(usize, Place),
    /// What `self.max = 3` does for the option of `exclude_limit`, with the value
    /// in the first variable.
    Limit(String, Place),
    /// By its place in `Program::sections`.
    Setting(usize),
    Yield(Vec<Expr>, Place),
    /// How often a call yields to `Given::Tally`.
    CountYields(Box<Expr>, Place),
    BlockGiven,
    Seq(Vec<Expr>),
    If(Box<(Expr, Expr, Expr)>),
    And(Box<(Expr, Expr)>),
    Or(Box<(Expr, Expr)>),
    /// `when *list`, with the list and what is compared.
    AnyCase(Box<(Expr, Expr)>, Place),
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
    /// An instance variable of an object of ours.
    Field(Box<Expr>, usize),
    SetField(Box<Expr>, usize, Box<Expr>),
    /// `Foo.new`
    New(
        usize,
        Vec<Expr>,
        Vec<(String, Expr)>,
        Option<Box<Given>>,
        Place,
    ),
    /// `public_send(name)`, on the cop itself if there is no receiver.
    Send(Option<Box<Expr>>, Vec<Expr>, Place),
    /// `style_detected`, for an option of the cop.
    StyleDetected(Box<(Expr, Expr)>, Place),
    /// `no_acceptable_style!`
    NoStyle,
    IgnoreNode(Box<Expr>, Place),
    PartOfIgnored(Box<Expr>, Place),
    Source,
    /// A call of something that isn't a cop or a node.
    Static(Static, Vec<Expr>, Place),
    /// `Hash.new(0)` and `Hash.new { ... }`
    NewHash(Option<Box<Expr>>, Option<Box<Given>>, Place),
    /// Ruby has to do this.
    Escape(Box<Refusal>),
}

#[derive(Debug)]
pub(super) enum Item {
    One(Expr),
    /// `*list`
    All(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Static {
    /// `Parser::Source::Range.new`
    NewRange,
    /// `Array(list)`
    ToArray,
    /// `Integer(text)`
    ToInteger,
    Basename,
    Dirname,
    Extname,
    /// `File.join`
    JoinPath,
    /// `Regexp.escape`
    EscapeRegexp,
    /// `Regexp.new`
    NewRegexp,
    /// A literal with parts that are worked out, after its flags.
    JoinRegexp,
    /// `File.expand_path`
    FullPath,
    /// `config.file_to_exclude?`
    ExcludesFile,
    /// `begins_its_line?`
    BeginsLine,
    /// RuboCop's `leading_comment_lines`.
    LeadingLines,
    /// `Regexp.last_match`, in the block of a `scan`.
    LastMatch,
    /// RuboCop's `MagicComment.parse`.
    ReadMagic,
    /// `s(:lvar, name)`
    NewLvar,
    /// `Enumerable.instance_methods`
    EnumerableMethods,
}

/// The classes that a cop can ask about with `is_a?`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Symbol,
    String,
    Integer,
    Array,
    Hash,
    Float,
    Regexp,
    Range,
    Nil,
    /// `RuboCop::AST::Node` and those derived from it.
    Node(Kinds),
    /// One of `Program::types`.
    Type(usize),
    /// `Encoding::UTF_8`
    Utf8,
    /// `Parser::Source::Map::Heredoc`, which a heredoc's `loc` is.
    HeredocMap,
    /// A module as something to hand on, by its place in `Program::modules`.
    Module(usize),
    /// `Module.new`, by where that is.
    Made(Place),
}

impl Class {
    pub(super) fn named(path: &str) -> Option<Self> {
        Some(match path.trim_start_matches("::") {
            "Symbol" => Class::Symbol,
            "String" => Class::String,
            "Integer" => Class::Integer,
            "Array" => Class::Array,
            "Hash" => Class::Hash,
            "Float" => Class::Float,
            "Regexp" => Class::Regexp,
            "Range" => Class::Range,
            "NilClass" => Class::Nil,
            "Encoding::UTF_8" => Class::Utf8,
            "Parser::Source::Map::Heredoc" => Class::HeredocMap,
            "RuboCop::AST::Node" | "AST::Node" | "Parser::AST::Node" => {
                Class::Node(Kinds::of(Kind::ALL))
            }
            path => Class::Node(nodes_of_class(path)?),
        })
    }
}
