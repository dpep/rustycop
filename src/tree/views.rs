//! What the nodes of each kind are made of, under rubocop-ast's names.
//!
//! `foo?` is `is_foo` here, or `has_foo` where that reads better. An accessor
//! that makes no sense for a kind returns `None`, `false` or nothing, where
//! RuboCop would raise. Follows the node classes of rubocop-ast (MIT,
//! Copyright (c) Bozhidar Batsov and contributors); `tests/tree` checks the two
//! against each other.

use super::node::Children;
use super::{Kind, Node, Part, Shape};
use crate::source::Span;

const ACCESS_MODIFIERS: [&str; 4] = ["public", "protected", "private", "module_function"];

const OPERATOR_METHODS: [&str; 30] = [
    "|", "^", "&", "<=>", "==", "===", "=~", ">", ">=", "<", "<=", "<<", ">>", "+", "-", "*", "/",
    "%", "**", "~", "+@", "-@", "!@", "~@", "[]", "[]=", "!", "!=", "!~", "`",
];

const COMPARISON_METHODS: [&str; 7] = ["==", "===", "!=", "<=", ">=", ">", "<"];

/// The groups RuboCop's `type?` knows, and its families of types.
impl Kind {
    pub const CALL: &'static [Kind] = &[Kind::Send, Kind::Csend];
    pub const ANY_BLOCK: &'static [Kind] = &[Kind::Block, Kind::Numblock, Kind::Itblock];
    pub const ANY_DEF: &'static [Kind] = &[Kind::Def, Kind::Defs];
    pub const ARGUMENT: &'static [Kind] = &[
        Kind::Arg,
        Kind::Optarg,
        Kind::Restarg,
        Kind::Kwarg,
        Kind::Kwoptarg,
        Kind::Kwrestarg,
        Kind::Blockarg,
        Kind::ForwardArg,
        Kind::Shadowarg,
    ];
    pub const NUMERIC: &'static [Kind] = &[Kind::Int, Kind::Float, Kind::Rational, Kind::Complex];
    pub const ANY_STR: &'static [Kind] = &[Kind::Str, Kind::Dstr, Kind::Xstr];
    pub const ANY_SYM: &'static [Kind] = &[Kind::Sym, Kind::Dsym];
    pub const RANGE: &'static [Kind] = &[Kind::Irange, Kind::Erange];
    pub const ANY_MATCH_PATTERN: &'static [Kind] = &[Kind::MatchPattern, Kind::MatchPatternP];
    pub const VARIABLE: &'static [Kind] = &[Kind::Ivar, Kind::Gvar, Kind::Cvar, Kind::Lvar];
    pub const EQUALS_ASGN: &'static [Kind] = &[
        Kind::Lvasgn,
        Kind::Ivasgn,
        Kind::Cvasgn,
        Kind::Gvasgn,
        Kind::Casgn,
        Kind::Masgn,
    ];
    pub const SHORTHAND_ASGN: &'static [Kind] = &[Kind::OpAsgn, Kind::OrAsgn, Kind::AndAsgn];
    /// For RuboCop's `assignment?`, ask the node: `a.b = 1` is a call.
    pub const ASSIGNMENTS: &'static [Kind] = &[
        Kind::Lvasgn,
        Kind::Ivasgn,
        Kind::Cvasgn,
        Kind::Gvasgn,
        Kind::Casgn,
        Kind::Masgn,
        Kind::OpAsgn,
        Kind::OrAsgn,
        Kind::AndAsgn,
    ];
    pub const LOOP: &'static [Kind] = &[
        Kind::WhilePost,
        Kind::UntilPost,
        Kind::While,
        Kind::Until,
        Kind::For,
    ];

    pub fn is_call(self) -> bool {
        Self::CALL.contains(&self)
    }

    /// A call, `super`, `yield` or `defined?`.
    fn is_dispatch(self) -> bool {
        use Kind::*;
        matches!(self, Send | Csend | Super | Zsuper | Yield | Defined)
    }

    pub fn is_any_block(self) -> bool {
        Self::ANY_BLOCK.contains(&self)
    }

    pub fn is_any_def(self) -> bool {
        Self::ANY_DEF.contains(&self)
    }

    pub fn is_conditional(self) -> bool {
        use Kind::*;
        matches!(self, If | While | Until | Case | CaseMatch)
    }

    pub fn is_literal(self) -> bool {
        self.is_truthy_literal() || self.is_falsey_literal()
    }

    /// A literal without parts, such as a number or a plain string.
    pub fn is_basic_literal(self) -> bool {
        use Kind::*;
        let composite = matches!(
            self,
            Dstr | Xstr | Dsym | Array | Hash | Irange | Erange | Regexp
        );
        self.is_literal() && !composite
    }

    pub fn is_truthy_literal(self) -> bool {
        use Kind::*;
        matches!(
            self,
            Str | Dstr
                | Xstr
                | Int
                | Float
                | Sym
                | Dsym
                | Array
                | Hash
                | Regexp
                | True
                | Irange
                | Erange
                | Complex
                | Rational
                | Regopt
        )
    }

    pub fn is_falsey_literal(self) -> bool {
        matches!(self, Kind::False | Kind::Nil)
    }

    pub fn is_mutable_literal(self) -> bool {
        use Kind::*;
        matches!(
            self,
            Str | Dstr | Xstr | Array | Hash | Regexp | Irange | Erange
        )
    }
}

/// Parts that more than one kind has.
impl<'a> Node<'a> {
    /// The node in the `n`th place of the shape, for kinds whose shape has no
    /// `Rest` before it. Names and counts take no place.
    pub fn place(self, n: usize) -> Option<Node<'a>> {
        let mut children = self.children();
        let mut optional = 0;
        let mut place = 0;
        for shape in self.kind().shape() {
            let node = match shape {
                Shape::One => children.next(),
                Shape::Opt => {
                    optional += 1;
                    let there = self.has_optional(optional - 1);
                    there.then(|| children.next()).flatten()
                }
                Shape::Rest => return None,
                _ => continue,
            };
            if place == n {
                return node;
            }
            place += 1;
        }
        None
    }

    /// The optional node after a `Rest`: an `else`, or the body of a `when`.
    fn trailing(self) -> Option<Node<'a>> {
        let optionals = self.kind().shape().iter().filter(|s| **s == Shape::Opt);
        let last = optionals.count() as u8 - 1;
        self.has_optional(last)
            .then(|| self.children().last())
            .flatten()
    }

    /// The nodes between the optional ones at either end.
    fn middle(self) -> impl Iterator<Item = Node<'a>> {
        let nodes = self.slots().filter_map(|slot| match slot {
            super::Slot::Node(node) => Some(node),
            _ => None,
        });
        let first = self.kind().shape().first() == Some(&Shape::Opt) && self.has_optional(0);
        let end = self.trailing().map(Node::id);
        nodes
            .skip(usize::from(first))
            .take_while(move |node| Some(node.id()) != end)
    }

    /// What a method is called on. A block answers for its call, and `def a.b`
    /// has one too.
    #[inline]
    pub fn receiver(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::Defs => self.first_child(),
            Kind::Send | Kind::Csend => self.has_optional(0).then(|| self.first_child()).flatten(),
            kind if kind.is_any_block() => self.send_node()?.receiver(),
            _ => None,
        }
    }

    /// The method called or defined. A block answers for its call.
    pub fn method_name(self) -> Option<&'a str> {
        match self.kind() {
            Kind::Send | Kind::Csend | Kind::Def | Kind::Defs => self.name(),
            Kind::Super | Kind::Zsuper => Some("super"),
            Kind::Yield => Some("yield"),
            Kind::Defined => Some("defined?"),
            kind if kind.is_any_block() => self.send_node()?.method_name(),
            _ => None,
        }
    }

    /// RuboCop's `method?`.
    #[inline]
    pub fn is_method(self, name: &str) -> bool {
        match self.kind() {
            Kind::Send | Kind::Csend | Kind::Def | Kind::Defs => self.is_named(name),
            _ => self.method_name() == Some(name),
        }
    }

    /// RuboCop's `command?`: a call of this name without a receiver.
    pub fn is_command(self, name: &str) -> bool {
        self.kind().is_call() && self.receiver().is_none() && self.is_method(name)
    }

    /// The `args` node of a method or block.
    pub fn args(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::Def => self.place(0),
            Kind::Defs | Kind::Block => self.place(1),
            _ => None,
        }
    }

    /// The arguments of a call, `return`, `break` or `next`, or the
    /// parameters of a method or block.
    #[inline]
    pub fn arguments(self) -> Children<'a> {
        match self.kind() {
            Kind::Send | Kind::Csend => {
                let mut children = self.children();
                if self.has_optional(0) {
                    children.next();
                }
                children
            }
            Kind::Super | Kind::Yield | Kind::Defined => self.children(),
            Kind::Return | Kind::Break | Kind::Next => match self.first_child() {
                Some(first) if first.kind() == Kind::Begin => first.children(),
                _ => self.children(),
            },
            _ => match self.args() {
                Some(args) => args.children(),
                None => Children::none(self),
            },
        }
    }

    pub fn has_arguments(self) -> bool {
        self.first_argument().is_some()
    }

    pub fn first_argument(self) -> Option<Node<'a>> {
        self.arguments().next()
    }

    pub fn last_argument(self) -> Option<Node<'a>> {
        self.arguments().last()
    }

    pub fn has_splat_argument(self) -> bool {
        self.arguments()
            .any(|arg| matches!(arg.kind(), Kind::Splat | Kind::Restarg))
    }

    pub fn has_block_argument(self) -> bool {
        self.last_argument()
            .is_some_and(|arg| matches!(arg.kind(), Kind::BlockPass | Kind::Blockarg))
    }

    /// Whether a call's arguments have parentheses around them.
    #[inline]
    pub fn is_parenthesized(self) -> bool {
        let bytes = self.ast.source().text().as_bytes();
        let closes = |end: Span| bytes[end.start as usize] == b')';
        self.kind().is_dispatch() && self.loc(Part::End).is_some_and(closes)
    }

    /// The code inside: of a method, block, class, loop, or branch. For an
    /// `if`, the branch RuboCop calls `if_branch`.
    pub fn body(self) -> Option<Node<'a>> {
        use Kind::*;
        match self.kind() {
            Block | Defs | For | Class | InPattern | Resbody => self.place(2),
            Def | Numblock | Itblock | Module | Sclass => self.place(1),
            While | Until | WhilePost | UntilPost => self.place(1),
            If => self.if_branch(),
            When => self.trailing(),
            Rescue => self.place(0),
            Kwbegin => self.kwbegin_body(),
            _ => None,
        }
    }

    fn kwbegin_body(self) -> Option<Node<'a>> {
        if let Some(rescue) = self.rescue_node() {
            return rescue.body();
        }
        let first = self.first_child()?;
        if first.kind() == Kind::Ensure {
            return first.place(0);
        }
        Some(if first.right_sibling().is_none() {
            first
        } else {
            self
        })
    }

    /// The condition of an `if` or a loop, or what a `case` examines.
    pub fn condition(self) -> Option<Node<'a>> {
        use Kind::*;
        match self.kind() {
            If | While | Until | WhilePost | UntilPost | Case | CaseMatch => self.place(0),
            _ => None,
        }
    }

    /// The word it starts with, as written, such as `elsif`. A ternary has none.
    pub fn keyword(self) -> Option<&'a str> {
        self.loc(Part::Keyword)
            .map(|span| self.ast.source().slice(span))
    }

    /// The operator, as written for `and` and `or`, and without its `=` for
    /// an assignment such as `a += 1`.
    pub fn operator(self) -> Option<&'a str> {
        match self.kind() {
            Kind::OpAsgn => self.own_name(),
            Kind::OrAsgn => Some("||"),
            Kind::AndAsgn => Some("&&"),
            Kind::Kwsplat | Kind::ForwardedKwrestarg => Some("**"),
            Kind::And | Kind::Or => self
                .loc(Part::Operator)
                .map(|span| self.ast.source().slice(span)),
            _ => None,
        }
    }

    /// The left side of `and`, `or`, or an assignment to several targets or
    /// with an operator.
    pub fn lhs(self) -> Option<Node<'a>> {
        use Kind::*;
        match self.kind() {
            And | Or | Masgn | OpAsgn | OrAsgn | AndAsgn => self.place(0),
            _ => None,
        }
    }

    /// The right side of `and` or `or`, or the value of an assignment.
    /// RuboCop's `expression` as well.
    pub fn rhs(self) -> Option<Node<'a>> {
        use Kind::*;
        match self.kind() {
            And | Or | Masgn | OpAsgn | OrAsgn | AndAsgn => self.place(1),
            Lvasgn | Ivasgn | Cvasgn | Gvasgn => self.first_child(),
            Casgn if self.has_optional(0) => self.child(1),
            Casgn => self.first_child(),
            _ => None,
        }
    }

    /// The name of a class or module.
    pub fn identifier(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::Class | Kind::Module | Kind::Sclass => self.place(0),
            _ => None,
        }
    }

    pub fn parent_class(self) -> Option<Node<'a>> {
        (self.kind() == Kind::Class)
            .then(|| self.place(1))
            .flatten()
    }

    /// The first or last line has the other's code on it: RuboCop's
    /// `same_line?` of a hash's elements.
    pub fn is_same_line(self, other: Node<'_>) -> bool {
        self.last_line() == other.first_line() || self.first_line() == other.last_line()
    }

    /// `a` in `a ? b : c` is not modified, but `b` in `b if a` is.
    pub fn is_modifier_form(self) -> bool {
        match self.kind() {
            Kind::If => !self.is_ternary() && !self.is_elsif() && self.loc(Part::End).is_none(),
            Kind::While | Kind::Until => self.loc(Part::End).is_none(),
            Kind::WhilePost | Kind::UntilPost => true,
            _ => false,
        }
    }

    /// The body starts with `then`.
    pub fn has_then(self) -> bool {
        self.loc_is(Part::Begin, "then")
    }

    /// The body of a loop starts with `do`.
    pub fn has_do(self) -> bool {
        Kind::LOOP.contains(&self.kind()) && self.loc_is(Part::Begin, "do")
    }

    /// There is an `else`, or for an `if`, an `elsif`. It may be empty.
    pub fn has_else(self) -> bool {
        self.loc(Part::Else).is_some()
    }

    /// Each branch's body, `None` for an empty one.
    pub fn branches(self) -> Vec<Option<Node<'a>>> {
        let mut branches: Vec<_> = match self.kind() {
            Kind::If => return self.if_branches(),
            Kind::Case => self.when_branches().map(Node::body).collect(),
            Kind::CaseMatch => self.in_pattern_branches().map(Node::body).collect(),
            Kind::Rescue => self.resbody_branches().map(Node::body).collect(),
            _ => return Vec::new(),
        };
        if self.has_else() {
            let body = self.else_branch();
            branches.push(body.filter(|body| body.kind() != Kind::EmptyElse));
        }
        branches
    }

    pub fn else_branch(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::If if self.is_unless() => self.place(1),
            Kind::If => self.place(2),
            Kind::Case | Kind::CaseMatch | Kind::Rescue => self.trailing(),
            _ => None,
        }
    }

    /// RuboCop's `assignment?`, which counts `a.b = 1` and `a[0] = 1`.
    pub fn is_assignment(self) -> bool {
        self.is_any(Kind::ASSIGNMENTS) || self.is_setter_method()
    }

    /// Whether something uses what this evaluates to, as far as the code
    /// around it shows.
    pub fn is_value_used(self) -> bool {
        use Kind::*;
        let Some(parent) = self.parent() else {
            return false;
        };
        match parent.kind() {
            Array | Defined | Dstr | Dsym | Eflipflop | Erange | Float | Hash | Iflipflop
            | Irange | Pair | Regexp | Str | Sym | When | Xstr => parent.is_value_used(),
            Begin | Kwbegin => self.right_sibling().is_none() && parent.is_value_used(),
            For => !parent.body().is_some_and(|body| body.is(self)) || parent.is_value_used(),
            Case | If => parent.condition().is_some_and(|c| c.is(self)) || parent.is_value_used(),
            While | Until | WhilePost | UntilPost => parent.condition().is_some_and(|c| c.is(self)),
            _ => true,
        }
    }

    pub fn is_literal(self) -> bool {
        self.kind().is_literal()
    }

    /// RuboCop's `keyword?`: it is written with a keyword, such as `self`, `and`
    /// but not `&&`, or `__FILE__`.
    pub fn is_keyword(self) -> bool {
        use Kind::*;
        match self.kind() {
            Alias | Break | Case | Class | Def | Defs | Defined | Kwbegin | Ensure | For | If
            | Module | Next | Postexe | Redo | Rescue | Retry | Return | SelfRef | Super
            | Zsuper | Undef | Until | When | While | Yield => true,
            And | Or => self.is_semantic_operator(),
            Send => self.is_prefix_not(),
            Str | Sym | Int | Const => {
                matches!(self.source(), "__FILE__" | "__LINE__" | "__ENCODING__")
            }
            _ => false,
        }
    }

    /// `raise`, `fail`, `return`, `break` or `next` on one line, alone or
    /// after `and` or `or`.
    pub fn is_guard_clause(self) -> bool {
        let node = match self.kind() {
            Kind::And | Kind::Or => self.rhs().unwrap_or(self),
            _ => self,
        };
        let leaves = match node.kind() {
            Kind::Return | Kind::Break | Kind::Next => true,
            _ => node.kind() == Kind::Send && (node.is_command("raise") || node.is_command("fail")),
        };
        leaves && node.is_single_line()
    }
}

/// Calls.
impl<'a> Node<'a> {
    /// The method's name where it is called, or the keyword of a `super` or
    /// `yield`. `a.()` has none.
    pub fn selector(self) -> Option<Span> {
        if !self.kind().is_dispatch() {
            return None;
        }
        self.loc(Part::Keyword).or(self.loc(Part::Selector))
    }

    /// The block this call is given, if it is a literal one.
    pub fn block_node(self) -> Option<Node<'a>> {
        let parent = self
            .parent()
            .filter(|parent| parent.kind().is_any_block())?;
        parent.first_child()?.is(self).then_some(parent)
    }

    pub fn has_block(self) -> bool {
        self.block_node().is_some()
    }

    /// RuboCop's `macro?`: a call without a receiver, right inside a class,
    /// module or similar.
    pub fn is_macro(self) -> bool {
        self.kind().is_dispatch() && self.receiver().is_none() && self.is_in_macro_scope()
    }

    fn is_in_macro_scope(self) -> bool {
        let Some(parent) = self.parent() else {
            return true;
        };
        match parent.kind() {
            Kind::Sclass | Kind::Class | Kind::Module => true,
            _ if parent.is_class_constructor() => true,
            Kind::Kwbegin | Kind::Begin | Kind::Block | Kind::Numblock | Kind::Itblock => {
                parent.is_in_macro_scope()
            }
            // RuboCop compares code, so a condition that reads like a branch counts.
            Kind::If => {
                let mut branches = parent.children().skip(1);
                branches.any(|branch| branch.same_code(self)) && parent.is_in_macro_scope()
            }
            _ => false,
        }
    }

    /// `private` and friends, with or without arguments.
    pub fn is_access_modifier(self) -> bool {
        self.is_bare_access_modifier() || self.is_non_bare_access_modifier()
    }

    pub fn is_bare_access_modifier(self) -> bool {
        let is_bare = self.kind() == Kind::Send && self.first_child().is_none();
        is_bare && self.has_access_modifier_name() && self.is_macro()
    }

    pub fn is_non_bare_access_modifier(self) -> bool {
        self.has_access_modifier_name() && self.has_arguments() && self.is_macro()
    }

    fn has_access_modifier_name(self) -> bool {
        self.kind() == Kind::Send && ACCESS_MODIFIERS.iter().any(|name| self.is_named(name))
    }

    /// The `def` in `private def foo`, however many calls wrap it.
    pub fn def_modifier(self) -> Option<Node<'a>> {
        if self.kind() != Kind::Send || self.receiver().is_some() {
            return None;
        }
        let argument = self.first_argument()?;
        if argument.kind().is_any_def() {
            return Some(argument);
        }
        argument.def_modifier()
    }

    /// Whether it assigns to an attribute or an element: `a.b = 1`.
    pub fn is_setter_method(self) -> bool {
        self.kind().is_call() && self.loc(Part::Operator).is_some()
    }

    /// RuboCop's `command_call?`: arguments without parentheses.
    pub fn is_command_call(self) -> bool {
        self.kind().is_dispatch()
            && self.has_arguments()
            && !self.is_parenthesized()
            && !self.is_operator_method()
            && !self.is_setter_method()
    }

    /// Called with a `.`.
    pub fn is_dot(self) -> bool {
        self.kind().is_call() && self.loc_is(Part::Dot, ".")
    }

    /// Called with a `::`.
    pub fn is_double_colon(self) -> bool {
        self.kind().is_call() && self.loc_is(Part::Dot, "::")
    }

    /// Called with a `&.`.
    pub fn is_safe_navigation(self) -> bool {
        self.kind().is_call() && self.loc_is(Part::Dot, "&.")
    }

    /// `a.()`
    pub fn is_implicit_call(self) -> bool {
        self.kind().is_call() && self.is_method("call") && self.selector().is_none()
    }

    pub fn is_unary_operation(self) -> bool {
        let starts_with = |selector: Span| selector.start == self.span().start;
        self.kind().is_call()
            && self.is_operator_method()
            && self.selector().is_some_and(starts_with)
    }

    pub fn is_binary_operation(self) -> bool {
        let starts_with = |selector: Span| selector.start == self.span().start;
        self.kind().is_call()
            && self.is_operator_method()
            && self.selector().is_some_and(|s| !starts_with(s))
    }

    pub fn is_arithmetic_operation(self) -> bool {
        let arithmetic = |name| ["+", "-", "*", "/", "%", "**"].contains(&name);
        self.kind().is_call() && self.method_name().is_some_and(arithmetic)
    }

    /// `!a` or `not a`.
    pub fn is_negation_method(self) -> bool {
        self.receiver().is_some() && self.is_method("!")
    }

    /// `not a`
    pub fn is_prefix_not(self) -> bool {
        self.is_negation_method() && self.loc_is(Part::Selector, "not")
    }

    /// `!a`
    pub fn is_prefix_bang(self) -> bool {
        self.is_negation_method() && self.loc_is(Part::Selector, "!")
    }

    /// Another call is made on this one's result.
    pub fn is_chained(self) -> bool {
        self.parent().is_some_and(|parent| {
            parent.kind().is_call() && parent.receiver().is_some_and(|r| r.is(self))
        })
    }

    /// An argument of an ordinary call, but not of `a&.b` or `super`.
    pub fn is_argument(self) -> bool {
        self.parent().is_some_and(|parent| {
            parent.kind() == Kind::Send && parent.arguments().any(|arg| arg.is(self))
        })
    }

    // --- by the method's name ---

    /// Most names start with a letter, and no operator does.
    #[inline]
    fn may_be_operator(self) -> bool {
        match self.kind() {
            Kind::Send | Kind::Csend | Kind::Def | Kind::Defs => !self.starts_with_letter(),
            kind => kind.is_any_block(),
        }
    }

    pub fn is_operator_method(self) -> bool {
        self.may_be_operator()
            && self
                .method_name()
                .is_some_and(|n| OPERATOR_METHODS.contains(&n))
    }

    pub fn is_comparison_method(self) -> bool {
        self.may_be_operator()
            && self
                .method_name()
                .is_some_and(|n| COMPARISON_METHODS.contains(&n))
    }

    /// Ends with `=` but doesn't compare.
    pub fn is_assignment_method(self) -> bool {
        !self.is_comparison_method() && self.method_name().is_some_and(|n| n.ends_with('='))
    }

    pub fn is_predicate_method(self) -> bool {
        self.method_name().is_some_and(|name| name.ends_with('?'))
    }

    pub fn is_bang_method(self) -> bool {
        self.method_name().is_some_and(|name| name.ends_with('!'))
    }

    pub fn is_camel_case_method(self) -> bool {
        self.method_name()
            .is_some_and(|name| name.starts_with(|c: char| c.is_ascii_uppercase()))
    }
}

/// Blocks, and the calls that take them.
impl<'a> Node<'a> {
    /// The call a block belongs to.
    pub fn send_node(self) -> Option<Node<'a>> {
        self.kind()
            .is_any_block()
            .then(|| self.first_child())
            .flatten()
    }

    /// A block between `{` and `}`.
    pub fn has_braces(self) -> bool {
        matches!(
            self.kind(),
            Kind::Hash | Kind::Block | Kind::Numblock | Kind::Itblock
        ) && self.loc_is(Part::End, "}")
    }

    /// A block between `do` and `end`.
    pub fn has_keywords(self) -> bool {
        self.kind().is_any_block() && self.loc_is(Part::End, "end")
    }

    /// A block given to `lambda` or `->`, or the call that is given it. Like RuboCop's, it
    /// doesn't ask the block for the receiver.
    pub fn is_lambda(self) -> bool {
        match self.send_node() {
            Some(call) => call.is_method("lambda"),
            None => self.is_command("lambda") && self.has_block(),
        }
    }

    /// The `->` itself, which is the call of its block.
    pub fn is_lambda_literal(self) -> bool {
        self.is_command("lambda") && self.source() == "->" && self.has_block()
    }

    /// `proc { }`, `Proc.new { }` or `Proc.new`.
    pub fn is_proc(self) -> bool {
        let proc_new = |call: Node<'a>| {
            call.kind() == Kind::Send
                && call.is_method("new")
                && call.receiver().is_some_and(|r| r.is_global_const("Proc"))
                && !call.has_arguments()
        };
        match self.kind() {
            Kind::Send => proc_new(self),
            Kind::Block => self.send_node().is_some_and(|call| {
                proc_new(call)
                    || (call.kind() == Kind::Send
                        && call.is_command("proc")
                        && !call.has_arguments())
            }),
            _ => false,
        }
    }

    /// `Class.new`, `Struct.new`, `Data.define` and so on, with or without a block.
    pub fn is_class_constructor(self) -> bool {
        let call = self.send_node().unwrap_or(self);
        let on = |name| call.receiver().is_some_and(|r| r.is_global_const(name));
        call.kind() == Kind::Send
            && match call.method_name() {
                Some("new") => ["Class", "Module", "Struct"].into_iter().any(on),
                Some("define") => on("Data"),
                _ => false,
            }
    }
}

/// Definitions and constants.
impl<'a> Node<'a> {
    /// `def a = 1`
    pub fn is_endless(self) -> bool {
        self.kind().is_any_def() && self.loc(Part::End).is_none()
    }

    /// `def a(...)`
    pub fn is_argument_forwarding(self) -> bool {
        self.kind().is_any_def() && self.arguments().any(|a| a.kind() == Kind::ForwardArg)
    }

    /// The value of an optional parameter.
    pub fn default_value(self) -> Option<Node<'a>> {
        matches!(self.kind(), Kind::Optarg | Kind::Kwoptarg)
            .then(|| self.first_child())
            .flatten()
    }

    /// What comes before the `::` of a constant.
    pub fn namespace(self) -> Option<Node<'a>> {
        matches!(self.kind(), Kind::Const | Kind::Casgn)
            .then(|| self.place(0))
            .flatten()
    }

    /// `A::B` for `::A::B`, as far as it is made of constants.
    pub fn const_name(self) -> Option<String> {
        if !matches!(self.kind(), Kind::Const | Kind::Casgn) {
            return None;
        }
        let name = self.name()?;
        Some(match self.namespace() {
            Some(scope) if scope.kind() != Kind::Cbase => {
                format!("{}::{name}", scope.const_name().unwrap_or_default())
            }
            _ => name.to_owned(),
        })
    }

    /// `Name` or `::Name`.
    pub fn is_global_const(self, name: &str) -> bool {
        let scope = |scope: Node<'a>| scope.kind() == Kind::Cbase;
        self.kind() == Kind::Const
            && self.name() == Some(name)
            && self.namespace().is_none_or(scope)
    }

    /// The targets of `a, (b, *c) = d`, flattened.
    pub fn assignments(self) -> Vec<Node<'a>> {
        let targets = match self.kind() {
            Kind::Masgn => return self.lhs().map(Node::assignments).unwrap_or_default(),
            Kind::Mlhs => self.children(),
            _ => return Vec::new(),
        };
        let mut all = Vec::new();
        for target in targets {
            match target.kind() {
                Kind::Splat => all.push(target.first_child().unwrap_or(target)),
                Kind::Mlhs => all.extend(target.assignments()),
                _ => all.push(target),
            }
        }
        all
    }
}

/// Conditions, cases and rescues.
impl<'a> Node<'a> {
    pub fn is_if(self) -> bool {
        self.kind() == Kind::If && self.keyword() == Some("if")
    }

    pub fn is_unless(self) -> bool {
        self.kind() == Kind::If && self.keyword() == Some("unless")
    }

    pub fn is_elsif(self) -> bool {
        self.kind() == Kind::If && self.keyword() == Some("elsif")
    }

    /// `unless` for `if`, and `if` for `unless`.
    pub fn inverse_keyword(self) -> &'static str {
        match self.keyword() {
            Some("if") => "unless",
            Some("unless") => "if",
            _ => "",
        }
    }

    pub fn is_ternary(self) -> bool {
        self.loc(Part::Question).is_some()
    }

    /// The branch under the keyword: for `unless`, the one that runs when the
    /// condition is false.
    pub fn if_branch(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::If if self.is_unless() => self.place(2),
            Kind::If => self.place(1),
            _ => None,
        }
    }

    /// An `if` followed by an `elsif`.
    pub fn is_elsif_conditional(self) -> bool {
        self.kind() == Kind::If && self.else_branch().is_some_and(Node::is_elsif)
    }

    fn if_branches(self) -> Vec<Option<Node<'a>>> {
        let mut branches = vec![self.if_branch()];
        let mut node = self;
        while !node.is_ternary()
            && let Some(next) = node.else_branch().filter(|n| n.is_elsif())
        {
            branches.push(next.if_branch());
            node = next;
        }
        if node.is_ternary() || node.has_else() {
            branches.push(node.else_branch());
        }
        branches
    }

    /// The `when`s of a `case`.
    pub fn when_branches(self) -> impl Iterator<Item = Node<'a>> {
        self.children().filter(|node| node.kind() == Kind::When)
    }

    /// The `in`s of a `case`.
    pub fn in_pattern_branches(self) -> impl Iterator<Item = Node<'a>> {
        let children = self.children();
        children.filter(|node| node.kind() == Kind::InPattern)
    }

    /// What a `when` compares with.
    pub fn conditions(self) -> impl Iterator<Item = Node<'a>> {
        let when = (self.kind() == Kind::When).then(|| self.middle());
        when.into_iter().flatten()
    }

    /// The pattern of an `in`.
    pub fn pattern(self) -> Option<Node<'a>> {
        (self.kind() == Kind::InPattern)
            .then(|| self.place(0))
            .flatten()
    }

    /// The `rescue` clauses of a `rescue` node.
    pub fn resbody_branches(self) -> impl Iterator<Item = Node<'a>> {
        self.children().filter(|node| node.kind() == Kind::Resbody)
    }

    /// The classes a `rescue` clause names.
    pub fn exceptions(self) -> Children<'a> {
        match self.kind() {
            Kind::Resbody => self.place(0).map_or(Children::none(self), Node::children),
            _ => Children::none(self),
        }
    }

    /// The `e` of `rescue => e`.
    pub fn exception_variable(self) -> Option<Node<'a>> {
        (self.kind() == Kind::Resbody)
            .then(|| self.place(1))
            .flatten()
    }

    /// The `rescue` node of a `begin` or an `ensure`.
    pub fn rescue_node(self) -> Option<Node<'a>> {
        let first = match self.kind() {
            Kind::Ensure => self.place(0)?,
            Kind::Kwbegin => self.first_child()?,
            _ => return None,
        };
        match first.kind() {
            Kind::Rescue => Some(first),
            Kind::Ensure => first.rescue_node(),
            _ => None,
        }
    }

    /// The `ensure` node of a `begin`.
    pub fn ensure_node(self) -> Option<Node<'a>> {
        let first = self.first_child()?;
        (self.kind() == Kind::Kwbegin && first.kind() == Kind::Ensure).then_some(first)
    }

    /// The code an `ensure` runs last.
    pub fn ensure_branch(self) -> Option<Node<'a>> {
        (self.kind() == Kind::Ensure)
            .then(|| self.place(1))
            .flatten()
    }

    /// `&&` or `||`.
    pub fn is_logical_operator(self) -> bool {
        matches!(self.kind(), Kind::And | Kind::Or)
            && (self.loc_is(Part::Operator, "&&") || self.loc_is(Part::Operator, "||"))
    }

    /// `and` or `or`.
    pub fn is_semantic_operator(self) -> bool {
        matches!(self.kind(), Kind::And | Kind::Or) && !self.is_logical_operator()
    }
}

/// Literals.
impl<'a> Node<'a> {
    pub fn is_single_quoted(self) -> bool {
        self.kind() == Kind::Str && self.loc_is(Part::Begin, "'")
    }

    pub fn is_double_quoted(self) -> bool {
        self.kind() == Kind::Str && self.loc_is(Part::Begin, "\"")
    }

    /// `?a`
    pub fn is_character_literal(self) -> bool {
        self.kind() == Kind::Str && self.loc_is(Part::Begin, "?")
    }

    pub fn is_heredoc(self) -> bool {
        self.loc(Part::HeredocBody).is_some()
    }

    /// A string or array that opens with `%`.
    pub fn is_percent_literal(self) -> bool {
        matches!(
            self.kind(),
            Kind::Str | Kind::Dstr | Kind::Xstr | Kind::Array
        ) && self.opening().is_some_and(|o| o.starts_with('%'))
    }

    /// `%w[]` or `%W[]`
    pub fn is_percent_string_array(self) -> bool {
        let prefix = |o: &str| o.starts_with("%w") || o.starts_with("%W");
        self.kind() == Kind::Array && self.opening().is_some_and(prefix)
    }

    /// `%i[]` or `%I[]`
    pub fn is_percent_symbol_array(self) -> bool {
        let prefix = |o: &str| o.starts_with("%i") || o.starts_with("%I");
        self.kind() == Kind::Array && self.opening().is_some_and(prefix)
    }

    /// `[1, 2]`
    pub fn has_square_brackets(self) -> bool {
        self.kind() == Kind::Array && self.loc_is(Part::Begin, "[")
    }

    /// An array with delimiters, unlike the one in `a = 1, 2`.
    pub fn is_bracketed(self) -> bool {
        self.kind() == Kind::Array && self.loc(Part::Begin).is_some()
    }

    fn opening(self) -> Option<&'a str> {
        self.loc(Part::Begin)
            .map(|span| self.ast.source().slice(span))
    }

    /// The pairs of a hash, without its double splats.
    pub fn pairs(self) -> impl Iterator<Item = Node<'a>> {
        let hash = (self.kind() == Kind::Hash).then(|| self.children());
        hash.into_iter()
            .flatten()
            .filter(|node| node.kind() == Kind::Pair)
    }

    /// The key of a pair. A double splat is its own key and value.
    pub fn key(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::Pair => self.place(0),
            Kind::Kwsplat | Kind::ForwardedKwrestarg => Some(self),
            _ => None,
        }
    }

    /// The value of a pair. `value` is a literal's.
    pub fn pair_value(self) -> Option<Node<'a>> {
        match self.kind() {
            Kind::Pair => self.place(1),
            Kind::Kwsplat | Kind::ForwardedKwrestarg => Some(self),
            _ => None,
        }
    }

    /// `a => b`
    pub fn has_hash_rocket(self) -> bool {
        self.kind() == Kind::Pair && self.loc_is(Part::Operator, "=>")
    }

    /// `a: b`
    pub fn has_colon(self) -> bool {
        self.kind() == Kind::Pair && self.loc_is(Part::Operator, ":")
    }

    /// `{ a: }`
    pub fn is_value_omission(self) -> bool {
        self.kind() == Kind::Pair && self.source().ends_with(':')
    }

    /// The `regopt` of a regexp.
    pub fn regopt(self) -> Option<Node<'a>> {
        (self.kind() == Kind::Regexp)
            .then(|| self.children().last())
            .flatten()
    }

    /// Whether a regexp has this flag: `x`, `i`, `m`, `n`, `u` or `o`.
    pub fn has_regexp_option(self, option: char) -> bool {
        self.regopt().is_some_and(|o| o.source().contains(option))
    }

    /// `/a/`, not `%r{a}`.
    pub fn is_slash_literal(self) -> bool {
        self.kind() == Kind::Regexp && self.loc_is(Part::Begin, "/")
    }

    /// Whether a regexp, string, symbol or command has a `#{}` in it.
    pub fn has_interpolation(self) -> bool {
        use Kind::*;
        matches!(self.kind(), Regexp | Dstr | Dsym | Xstr)
            && self.children().any(|part| part.kind() == Begin)
    }

    /// The start of a range. `None` for `..1`.
    pub fn range_begin(self) -> Option<Node<'a>> {
        Kind::RANGE
            .contains(&self.kind())
            .then(|| self.place(0))
            .flatten()
    }

    /// The end of a range. `None` for `1..`.
    pub fn range_end(self) -> Option<Node<'a>> {
        Kind::RANGE
            .contains(&self.kind())
            .then(|| self.place(1))
            .flatten()
    }
}
