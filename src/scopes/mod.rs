//! The local variables of a file: where each is declared, assigned and read, and
//! which assignments nothing uses. It takes the place of RuboCop's `VariableForce`.
//!
//! [`Cx::scopes`](crate::plugin::Cx::scopes) works this out once per file, when the
//! first cop asks. Every view here is small and `Copy`, and borrows the file rather
//! than the `Cx`, so a cop can report while it loops:
//!
//! ```
//! use rustycop::plugin::{Cop, Cx, Interests};
//!
//! struct UnreadVariable;
//!
//! impl Cop for UnreadVariable {
//!     fn interests(&self) -> Interests {
//!         Interests::new()
//!     }
//!
//!     fn on_start<'a>(&self, cx: &mut Cx<'a>) {
//!         for variable in cx.scopes().flat_map(|scope| scope.variables()) {
//!             if !variable.is_used() {
//!                 let message = format!("Nothing reads `{}`.", variable.name());
//!                 cx.offense(variable.declaration(), message);
//!             }
//!         }
//!     }
//! }
//! ```
//!
//! What counts as used is decided as RuboCop decides it, which is cautious: a variable
//! that a block captures counts as used, for instance, since nobody knows when the
//! block runs.
//!
//! Adapted from RuboCop's `variable_force/` (MIT, Copyright (c) Bozhidar Batsov).

mod branch;
mod build;
mod captures;
mod dump;

pub use dump::dump;

use crate::source::Span;
use crate::tree::{Ast, Kind, Node, NodeId, Part};
use branch::{Branch, Extent};

/// What `Ast` keeps.
#[derive(Default)]
pub(crate) struct Table {
    scopes: Vec<ScopeRec>,
    variables: Vec<VariableRec>,
    /// The scopes, by index, in the order they end.
    left: Vec<u32>,
}

struct ScopeRec {
    node: NodeId,
    is_top_level: bool,
    /// By index, in the order they are declared.
    variables: Vec<u32>,
}

struct VariableRec {
    name: u32,
    /// Set when a regexp declares it, whose node doesn't have the name.
    captured_name: Option<Box<str>>,
    scope: u32,
    declaration: NodeId,
    /// What the name meant before, visible here or not.
    hidden: u32,
    shadows: Option<u32>,
    is_captured_by_block: bool,
    /// As they run.
    assignments: Vec<AssignmentRec>,
    references: Vec<NodeId>,
}

struct AssignmentRec {
    node: NodeId,
    /// The child of the innermost control structure around it.
    branch: Option<NodeId>,
    is_reassigned: bool,
    references: Vec<NodeId>,
    /// RuboCop has one of them more than once.
    is_repeated: bool,
}

impl Table {
    pub(crate) fn of(ast: &Ast) -> Self {
        build::build(ast)
    }

    fn extent<'a>(&self, ast: &'a Ast, scope: u32) -> Extent<'a> {
        let scope = &self.scopes[scope as usize];
        Extent {
            node: ast.node(scope.node),
            is_top_level: scope.is_top_level,
        }
    }
}

impl AssignmentRec {
    fn is_referenced(&self) -> bool {
        !self.references.is_empty()
    }

    fn refer(&mut self, node: NodeId) {
        // A loop can use it for several reasons at once.
        if self.references.last() == Some(&node) {
            self.is_repeated = true;
        } else {
            self.references.push(node);
        }
    }

    fn branch<'a>(&self, ast: &'a Ast, scope: Extent<'a>) -> Option<Branch<'a>> {
        let child = ast.node(self.branch?);
        Some(Branch { child, scope })
    }
}

fn declares_argument(kind: Kind) -> bool {
    Kind::ARGUMENT.contains(&kind) && kind != Kind::ForwardArg
}

/// A piece of code with its own local variables: a method, class, module or block,
/// or the file's outermost code.
///
/// A file that is a single method, class, module or block has two scopes with the
/// same node. The outer one holds only what runs outside, such as the arguments of
/// the block's call.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    ast: &'a Ast,
    table: &'a Table,
    index: u32,
}

impl<'a> Scope<'a> {
    fn rec(self) -> &'a ScopeRec {
        &self.table.scopes[self.index as usize]
    }

    fn extent(self) -> Extent<'a> {
        self.table.extent(self.ast, self.index)
    }

    /// The `def`, `class`, block and so on. For the outermost code, all of it.
    pub fn node(self) -> Node<'a> {
        self.ast.node(self.rec().node)
    }

    /// The file's outermost code, when that isn't a single method, class, module
    /// or block.
    pub fn is_top_level(self) -> bool {
        self.rec().is_top_level
    }

    pub fn body(self) -> Option<Node<'a>> {
        if self.is_top_level() {
            Some(self.node())
        } else {
            self.node().body()
        }
    }

    /// The variables declared here, in the order that RuboCop sees them.
    pub fn variables(self) -> impl DoubleEndedIterator<Item = Variable<'a>> + ExactSizeIterator {
        let variables = self.rec().variables.iter();
        variables.map(move |&index| self.view(index))
    }

    /// A variable declared here. One from a scope around this is not found.
    pub fn variable(self, name: &str) -> Option<Variable<'a>> {
        self.variables().find(|variable| variable.name() == name)
    }

    /// The nodes that belong to this scope, and not to one inside it. A block's
    /// call belongs to the scope around the block, and so does a class's name.
    pub fn nodes(self) -> impl Iterator<Item = Node<'a>> {
        let extent = self.extent();
        let node = self.node();
        let mut below = node.descendants();
        let rest = std::iter::from_fn(move || {
            loop {
                let node = below.next()?;
                if extent.includes(node) {
                    return Some(node);
                }
                below.skip_children();
            }
        });
        self.is_top_level().then_some(node).into_iter().chain(rest)
    }

    fn view(self, index: u32) -> Variable<'a> {
        Variable {
            ast: self.ast,
            table: self.table,
            index,
        }
    }
}

/// The scopes of a file, as they end: an inner scope comes before the one around it.
pub(crate) fn scopes(ast: &Ast) -> impl DoubleEndedIterator<Item = Scope<'_>> + ExactSizeIterator {
    let table = ast.scope_table();
    let scope = move |&index| Scope { ast, table, index };
    table.left.iter().map(scope)
}

/// A local variable or a parameter.
#[derive(Clone, Copy)]
pub struct Variable<'a> {
    ast: &'a Ast,
    table: &'a Table,
    index: u32,
}

impl<'a> Variable<'a> {
    fn rec(self) -> &'a VariableRec {
        &self.table.variables[self.index as usize]
    }

    pub fn name(self) -> &'a str {
        let captured = self.rec().captured_name.as_deref();
        let name = captured.or_else(|| self.declaration().name());
        name.expect("only what has a name declares a variable")
    }

    /// The scope it is declared in.
    pub fn scope(self) -> Scope<'a> {
        Scope {
            ast: self.ast,
            table: self.table,
            index: self.rec().scope,
        }
    }

    /// What makes it a variable: a parameter, the first assignment, or a pattern's
    /// `match_var`. A named group is declared by the whole `/(?<a>.)/ =~ b`.
    pub fn declaration(self) -> Node<'a> {
        self.ast.node(self.rec().declaration)
    }

    /// The name where it is declared. A named group has none of its own, so it
    /// answers with the regexp, as RuboCop's cops do.
    pub fn name_span(self) -> Span {
        name_span(self.declaration())
    }

    /// Whether its name asks for it to go unused, by starting with `_`.
    pub fn should_be_unused(self) -> bool {
        self.name().starts_with('_')
    }

    // --- what kind of variable ---

    /// A parameter of a method or block, block-local variables included.
    pub fn is_argument(self) -> bool {
        declares_argument(self.declaration().kind())
    }

    pub fn is_method_argument(self) -> bool {
        self.is_argument() && self.scope().node().kind().is_any_def()
    }

    pub fn is_block_argument(self) -> bool {
        self.is_argument() && self.scope().node().kind() == Kind::Block
    }

    /// `a:`, with or without a default. Not `**a`.
    pub fn is_keyword_argument(self) -> bool {
        matches!(self.declaration().kind(), Kind::Kwarg | Kind::Kwoptarg)
    }

    /// The `b` of `|a; b|`.
    pub fn is_block_local(self) -> bool {
        self.declaration().kind() == Kind::Shadowarg
    }

    /// The variable of a scope around this one that it hides, when it is a
    /// parameter with the same name. Only what was declared earlier counts.
    pub fn shadows(self) -> Option<Variable<'a>> {
        let index = self.rec().shadows?;
        Some(Variable { index, ..self })
    }

    // --- what happens to it ---

    /// As they run, which is not always source order: what a `while` after an `end`
    /// assigns comes after its body. A parameter's own declaration isn't one, and
    /// neither is a pattern's `match_var`.
    pub fn assignments(
        self,
    ) -> impl DoubleEndedIterator<Item = Assignment<'a>> + ExactSizeIterator {
        let all = self.rec().assignments.iter();
        all.map(move |rec| Assignment {
            variable: self,
            rec,
        })
    }

    /// What reads it, in the order they run.
    pub fn references(self) -> impl DoubleEndedIterator<Item = Reference<'a>> + ExactSizeIterator {
        let nodes = self.rec().references.iter();
        nodes.map(move |&id| Reference {
            node: self.ast.node(id),
        })
    }

    pub fn is_referenced(self) -> bool {
        !self.rec().references.is_empty()
    }

    /// A block inside its scope reads or assigns it.
    pub fn is_captured_by_block(self) -> bool {
        self.rec().is_captured_by_block
    }

    /// Read, or captured by a block, which may read it at any time. Ask
    /// [`Assignment::is_used`] about one value.
    pub fn is_used(self) -> bool {
        self.is_captured_by_block() || self.is_referenced()
    }
}

/// The name in an assignment or parameter, or the regexp with a named group.
fn name_span(node: Node<'_>) -> Span {
    match (node.kind(), node.first_child()) {
        (Kind::MatchWithLvasgn, Some(regexp)) => regexp.span(),
        _ => node.loc(Part::Name).unwrap_or(node.span()),
    }
}

/// One assignment of a value to a variable.
#[derive(Clone, Copy)]
pub struct Assignment<'a> {
    variable: Variable<'a>,
    rec: &'a AssignmentRec,
}

impl<'a> Assignment<'a> {
    /// The `lvasgn`, which has no value of its own in `a += 1` or `a, b = c`. For a
    /// named group, the whole `/(?<a>.)/ =~ b`.
    pub fn node(self) -> Node<'a> {
        self.variable.ast.node(self.rec.node)
    }

    pub fn variable(self) -> Variable<'a> {
        self.variable
    }

    /// The name that is assigned. A named group answers with the regexp.
    pub fn name_span(self) -> Span {
        name_span(self.node())
    }

    /// Something may read this value. That is the question to ask about a useless
    /// assignment.
    pub fn is_used(self) -> bool {
        let in_block = self.variable.is_captured_by_block() && self.variable.is_referenced();
        self.is_referenced() || (!self.is_reassigned() && in_block)
    }

    /// Something reads this value, as far as the order of the code shows.
    pub fn is_referenced(self) -> bool {
        self.rec.is_referenced()
    }

    /// Replaced, in the same branch, before anything read it.
    pub fn is_reassigned(self) -> bool {
        self.rec.is_reassigned
    }

    /// What may read this value. A loop stands for a read in its next round.
    pub fn references(self) -> impl DoubleEndedIterator<Item = Node<'a>> + ExactSizeIterator {
        let nodes = self.rec.references.iter();
        nodes.map(move |&id| self.variable.ast.node(id))
    }

    /// Whether RuboCop's list of them is longer, as it has a loop once per reason.
    pub(crate) fn has_repeated_references(self) -> bool {
        self.rec.is_repeated
    }

    // --- what kind of assignment ---

    /// The node of which the assignment is a part: an `a += 1`, an `a, b = c`, the
    /// splat of `*a`, or a `for`. `None` for a plain `a = 1`.
    pub fn outer_node(self) -> Option<Node<'a>> {
        let node = self.node();
        let parent = node.parent()?;
        if is_operator_assignment(parent) && parent.lhs().is_some_and(|lhs| lhs.is(node)) {
            return Some(parent);
        }
        multiple_assignment(parent)
            .or_else(|| (parent.kind() == Kind::Splat).then_some(parent))
            .or_else(|| {
                let around = match parent.kind() {
                    Kind::Mlhs => parent.parent()?,
                    _ => parent,
                };
                (around.kind() == Kind::For).then_some(around)
            })
    }

    /// `a += 1`, `a ||= 1` and the like.
    pub fn is_operator_assignment(self) -> bool {
        self.outer_node().is_some_and(is_operator_assignment)
    }

    /// `a, b = c`
    pub fn is_multiple_assignment(self) -> bool {
        self.is_part_of(Kind::Masgn)
    }

    /// The `a` of `for *a in b`. A splat in `*a, b = c` is part of the multiple
    /// assignment.
    pub fn is_rest_assignment(self) -> bool {
        self.is_part_of(Kind::Splat)
    }

    /// `for a in b`
    pub fn is_for_assignment(self) -> bool {
        self.is_part_of(Kind::For)
    }

    /// `rescue => a`
    pub fn is_exception_assignment(self) -> bool {
        let node = self.node();
        let variable = node.parent().and_then(Node::exception_variable);
        variable.is_some_and(|variable| variable.is(node))
    }

    /// `/(?<a>.)/ =~ b`
    pub fn is_regexp_capture(self) -> bool {
        self.node().kind() == Kind::MatchWithLvasgn
    }

    fn is_part_of(self, kind: Kind) -> bool {
        self.outer_node().is_some_and(|node| node.kind() == kind)
    }

    fn branch(self) -> Option<Branch<'a>> {
        self.rec
            .branch(self.variable.ast, self.variable.scope().extent())
    }
}

fn is_operator_assignment(node: Node<'_>) -> bool {
    Kind::SHORTHAND_ASGN.contains(&node.kind())
}

/// The `masgn` whose targets, nested ones included, have this parent.
fn multiple_assignment(parent: Node<'_>) -> Option<Node<'_>> {
    let targets = match parent.kind() {
        Kind::Splat => parent.parent()?,
        _ => parent,
    };
    if targets.kind() != Kind::Mlhs {
        return None;
    }
    let mut around = parent.parent()?;
    while around.kind() == Kind::Mlhs {
        around = around.parent()?;
    }
    (around.kind() == Kind::Masgn).then_some(around)
}

/// A use of a variable's value.
#[derive(Clone, Copy)]
pub struct Reference<'a> {
    node: Node<'a>,
}

impl<'a> Reference<'a> {
    /// The `lvar`, or what reads the variable without naming it or in order to
    /// assign it again: a `super`, a `binding`, or an `a += 1`.
    pub fn node(self) -> Node<'a> {
        self.node
    }

    /// Not by a bare `super`, which passes on the method's arguments, or a
    /// `binding`, through which anything may be read.
    pub fn is_explicit(self) -> bool {
        !matches!(self.node.kind(), Kind::Zsuper | Kind::Send)
    }
}
