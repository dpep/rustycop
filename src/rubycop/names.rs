//! Works out which calls a hook can do something for.
//!
//! It runs the hook on a call of which it only knows that its name is none of
//! those the hook compares it with. If every way through ends without an
//! effect, and without anything that could raise, calls of other names need not
//! be looked at. What isn't understood makes the cop see every call.

use super::facts::nodes_with;
use super::ir::{Call, Callee, Expr, Item, Matcher, Name, Program, Supply};
use super::methods::Method;
use super::value::Const;
use crate::cop::Interests;
use crate::tree::Kind;
use std::collections::BTreeSet;

/// What is known of a value.
#[derive(Clone, Debug, PartialEq)]
enum About {
    /// The node that the hook was called with.
    Subject,
    /// Its `method_name`, which is none of the names found.
    SubjectName,
    Node,
    MaybeNode,
    Nodes,
    Int,
    Sym(String),
    Constant(usize),
    List(Vec<About>),
    Truthy,
    Falsey,
    /// It was made without an effect, and that is all.
    Unknown,
}

/// How running something went, when it had no effect.
struct Ran {
    /// `None` if it always returned.
    value: Option<About>,
    returned: Option<About>,
}

impl Ran {
    fn new(value: About) -> Self {
        Self {
            value: Some(value),
            returned: None,
        }
    }
}

struct Search<'p> {
    program: &'p Program,
    /// The types of node that the hook is called with.
    kinds: &'p [Kind],
    names: BTreeSet<String>,
    depth: u32,
}

/// The names of the calls, or of the blocks' calls, that matter to this hook.
/// `None` means that any may.
pub(super) fn names(program: &Program, hook: usize, kinds: &[Kind]) -> Option<Vec<String>> {
    let mut search = Search {
        program,
        kinds,
        names: BTreeSet::new(),
        depth: 0,
    };
    search.method(hook, vec![About::Subject])?;
    let names = search.names;
    // The scan doesn't look at the names of these.
    let odd = |name: &String| matches!(&**name, "super" | "yield" | "defined?");
    (!names.iter().any(odd)).then(|| names.into_iter().collect())
}

fn join(a: Option<About>, b: Option<About>) -> Option<About> {
    match (a, b) {
        (Some(a), Some(b)) if a == b => Some(a),
        (Some(_), Some(_)) => Some(About::Unknown),
        (a, b) => a.or(b),
    }
}

impl Search<'_> {
    /// `None` for an effect, or for what isn't understood.
    fn method(&mut self, index: usize, args: Vec<About>) -> Option<About> {
        let method = &self.program.methods[index];
        if self.depth > 8 || Some(args.len()) != method.params.plain() {
            return None;
        }
        self.depth += 1;
        let mut locals = args;
        locals.resize(method.slots, About::Falsey);
        let ran = self.run(&method.body, &mut locals);
        self.depth -= 1;
        let ran = ran?;
        join(ran.value, ran.returned)
    }

    /// Where no `return` is expected.
    fn value(&mut self, expr: &Expr, locals: &mut Vec<About>) -> Option<About> {
        let ran = self.run(expr, locals)?;
        ran.returned.is_none().then_some(ran.value)?
    }

    fn truth(&self, value: &About) -> Option<bool> {
        match value {
            About::Falsey => Some(false),
            About::MaybeNode | About::Unknown => None,
            About::Constant(index) => Some(!matches!(
                self.program.constants[*index],
                Const::Nil | Const::Bool(false)
            )),
            _ => Some(true),
        }
    }

    fn run(&mut self, expr: &Expr, locals: &mut Vec<About>) -> Option<Ran> {
        Some(Ran::new(match expr {
            Expr::Nil | Expr::False => About::Falsey,
            Expr::True | Expr::Str(_) | Expr::Float(_) | Expr::Regex(_) => About::Truthy,
            Expr::Int(_) => About::Int,
            Expr::Sym(name) => About::Sym(name.clone()),
            Expr::Constant(index) => About::Constant(*index),
            Expr::Local(slot) => locals[*slot].clone(),
            Expr::SetLocal(slot, value) => {
                let value = self.value(value, locals)?;
                locals[*slot] = value.clone();
                value
            }
            Expr::Array(items, _) => {
                let mut list = Vec::new();
                for item in items {
                    let Item::One(item) = item else { return None };
                    list.push(self.value(item, locals)?);
                }
                About::List(list)
            }
            Expr::Seq(all) => {
                let mut ran = Ran::new(About::Falsey);
                for expr in all {
                    let next = self.run(expr, locals)?;
                    ran.returned = join(ran.returned, next.returned);
                    ran.value = next.value;
                    if ran.value.is_none() {
                        break;
                    }
                }
                return Some(ran);
            }
            Expr::Return(value) => {
                return Some(Ran {
                    returned: Some(self.value(value, locals)?),
                    value: None,
                });
            }
            Expr::If(parts) => {
                let condition = self.value(&parts.0, locals)?;
                return self.branch(self.truth(&condition), &parts.1, &parts.2, locals);
            }
            Expr::And(sides) => {
                let left = self.value(&sides.0, locals)?;
                match self.truth(&left) {
                    Some(false) => left,
                    Some(true) => return self.run(&sides.1, locals),
                    None => return self.either(About::Unknown, &sides.1, locals, About::Falsey),
                }
            }
            Expr::Or(sides) => {
                let left = self.value(&sides.0, locals)?;
                match self.truth(&left) {
                    Some(true) => left,
                    Some(false) => return self.run(&sides.1, locals),
                    None => return self.either(About::Unknown, &sides.1, locals, About::Truthy),
                }
            }
            Expr::Own(callee, args, keywords, given, _) => {
                let args: Option<Vec<About>> =
                    args.iter().map(|arg| self.value(arg, locals)).collect();
                let args = args?;
                if !keywords.is_empty() {
                    return None;
                }
                match callee {
                    Callee::Method(index) => self.method(*index, args)?,
                    Callee::Matcher(index) => {
                        let matcher = &self.program.matchers[*index];
                        self.matcher(matcher, &args, given.is_some())?
                    }
                }
            }
            Expr::Call(call) => self.call(call, locals)?,
            _ => return None,
        }))
    }

    /// One side of an `if` or both, whose variables may then differ.
    fn branch(
        &mut self,
        truth: Option<bool>,
        yes: &Expr,
        no: &Expr,
        locals: &mut Vec<About>,
    ) -> Option<Ran> {
        match truth {
            Some(true) => self.run(yes, locals),
            Some(false) => self.run(no, locals),
            None => {
                let mut others = locals.clone();
                let yes = self.run(yes, locals)?;
                let no = self.run(no, &mut others)?;
                merge(locals, others);
                Some(Ran {
                    value: join(yes.value, no.value),
                    returned: join(yes.returned, no.returned),
                })
            }
        }
    }

    /// The right side of `&&` or `||`, which may not run. If it does and is
    /// `same`, then the whole is that either way.
    fn either(
        &mut self,
        left: About,
        right: &Expr,
        locals: &mut Vec<About>,
        same: About,
    ) -> Option<Ran> {
        let before = locals.clone();
        let right = self.run(right, locals)?;
        merge(locals, before);
        let value = match right.value {
            Some(value) if value == same => value,
            _ => left,
        };
        Some(Ran {
            value: Some(value),
            returned: right.returned,
        })
    }

    fn matcher(&mut self, matcher: &Matcher, args: &[About], has_block: bool) -> Option<About> {
        // A method that the pattern calls could do anything.
        let is_method = |(_, supply): &(String, Supply)| matches!(supply, Supply::Method(_));
        let calls = matcher.supplies.iter().any(is_method);
        if args.len() != matcher.positional + 1 {
            return None;
        }
        if args[0] == About::Subject && !matcher.search {
            let roots = Interests::of_any_patterns(&[&matcher.pattern]);
            let is_call = self.kinds.iter().any(|kind| kind.is_call());
            let any = roots.every_call && is_call;
            if !any && !self.kinds.iter().any(|kind| roots.kinds.contains(kind)) {
                if is_call {
                    self.names
                        .extend(roots.sends.into_iter().chain(roots.calls));
                } else {
                    self.names.extend(roots.blocks_of);
                }
                return Some(About::Falsey);
            }
        }
        let is_node = matches!(args[0], About::Subject | About::Node);
        let fits = is_node || (args[0] == About::MaybeNode && !matcher.search);
        (fits && !calls && !has_block).then_some(About::Unknown)
    }

    /// A question about the subject's name, which has an answer once the name
    /// is none of these.
    fn is_none_of(&mut self, names: &About) -> Option<()> {
        let constant = |value: &Const| match value {
            Const::Sym(name) => Some(Some(name.to_string())),
            // A name is a symbol, so these don't matter.
            Const::Str(_) | Const::Nil | Const::Int(_) => Some(None),
            _ => None,
        };
        let names: Vec<Option<String>> = match names {
            About::Sym(name) => vec![Some(name.clone())],
            About::Constant(index) => match &self.program.constants[*index] {
                Const::Array(values) | Const::Set(values) => {
                    values.iter().map(constant).collect::<Option<_>>()?
                }
                value => vec![constant(value)?],
            },
            About::List(list) => {
                let name = |item: &About| match item {
                    About::Sym(name) => Some(Some(name.clone())),
                    _ => None,
                };
                list.iter().map(name).collect::<Option<_>>()?
            }
            _ => return None,
        };
        self.names.extend(names.into_iter().flatten());
        Some(())
    }

    fn call(&mut self, call: &Call, locals: &mut Vec<About>) -> Option<About> {
        let receiver = self.value(&call.receiver, locals)?;
        if !call.keywords.is_empty() {
            return None;
        }
        if call.safe && receiver == About::Falsey {
            return Some(receiver);
        }
        let may_be_nil = receiver == About::MaybeNode;
        let is_node = matches!(receiver, About::Subject | About::Node);
        let args: Option<Vec<About>> = call
            .args
            .iter()
            .map(|arg| self.value(arg, locals))
            .collect();
        let args = args?;
        let method = match &call.name {
            Name::HasKind(kinds) => {
                let has = self
                    .kinds
                    .iter()
                    .filter(|kind| kinds.contains(**kind))
                    .count();
                return match receiver {
                    About::Subject if has == 0 => Some(About::Falsey),
                    About::Subject if has == self.kinds.len() => Some(About::Truthy),
                    _ => (is_node || (may_be_nil && call.safe)).then_some(About::Unknown),
                };
            }
            Name::Asks(_, _, kinds) => {
                let all = self.kinds.iter().all(|kind| kinds.contains(*kind));
                return (receiver == About::Subject && all).then_some(About::Unknown);
            }
            Name::Library => return None,
            Name::Method(method) => *method,
        };
        if call.given.is_some() {
            return None;
        }
        match (method, &args[..]) {
            (Method::Not, []) => Some(match self.truth(&receiver) {
                Some(true) => About::Falsey,
                Some(false) => About::Truthy,
                None => About::Unknown,
            }),
            (Method::IsNil, []) => Some(match receiver {
                About::MaybeNode | About::Unknown | About::Falsey | About::Constant(_) => {
                    About::Unknown
                }
                _ => About::Falsey,
            }),
            (Method::Eq | Method::CaseEq | Method::Ne, [other]) => {
                let same = match (&receiver, other) {
                    (About::SubjectName, About::SubjectName) => About::Unknown,
                    (About::SubjectName, names @ (About::Sym(_) | About::Constant(_)))
                    | (names @ (About::Sym(_) | About::Constant(_)), About::SubjectName) => {
                        // A list is equal to no name, but `===` of a set looks inside.
                        self.is_none_of(names)?;
                        About::Falsey
                    }
                    _ => About::Unknown,
                };
                Some(match (method, same) {
                    (Method::Ne, About::Falsey) => About::Truthy,
                    (_, same) => same,
                })
            }
            (Method::Includes, [About::SubjectName]) => {
                self.is_none_of(&receiver)?;
                let is_list = !matches!(receiver, About::Sym(_));
                is_list.then_some(About::Falsey)
            }
            (Method::IsCalled, [name]) if receiver == About::Subject => {
                self.is_none_of(name)?;
                Some(About::Falsey)
            }
            (Method::IsCommand, [name])
                if receiver == About::Subject && self.kinds.iter().all(|kind| kind.is_call()) =>
            {
                self.is_none_of(name)?;
                Some(About::Falsey)
            }
            (Method::CalledName, []) if receiver == About::Subject => Some(About::SubjectName),
            (Method::ToSym, []) if receiver == About::SubjectName => Some(receiver),
            (Method::Any | Method::None | Method::All, []) => {
                let About::List(list) = &receiver else {
                    return None;
                };
                let all = list.iter().all(|item| self.truth(item) == Some(false));
                let none_known = !list.is_empty() && all;
                Some(match (none_known, method) {
                    (true, Method::None) => About::Truthy,
                    (true, _) => About::Falsey,
                    _ => About::Unknown,
                })
            }
            (method, []) => self.step(method, &receiver, call.safe),
            (Method::Gt | Method::Ge | Method::Lt | Method::Le, [About::Int])
                if receiver == About::Int =>
            {
                Some(About::Unknown)
            }
            _ => None,
        }
    }

    /// Moving around from the subject, which every call and block can do.
    fn step(&self, method: Method, receiver: &About, safe: bool) -> Option<About> {
        let is_subject = *receiver == About::Subject;
        let is_node = is_subject || *receiver == About::Node;
        let fits = is_node || (safe && *receiver == About::MaybeNode);
        match method {
            Method::Parent | Method::Receiver if fits => Some(About::MaybeNode),
            Method::FirstArgument | Method::LastArgument | Method::BlockNode if is_subject => {
                let having = nodes_with(method.name());
                let all = self.kinds.iter().all(|kind| having.contains(*kind));
                all.then_some(About::MaybeNode)
            }
            Method::SendNode if is_subject && self.kinds.iter().all(|kind| kind.is_any_block()) => {
                Some(About::Node)
            }
            Method::Arguments if is_subject && self.kinds.iter().all(|kind| kind.is_call()) => {
                Some(About::Nodes)
            }
            Method::Size | Method::Length | Method::Count if *receiver == About::Nodes => {
                Some(About::Int)
            }
            Method::IsEmpty | Method::Any | Method::None if *receiver == About::Nodes => {
                Some(About::Unknown)
            }
            Method::First | Method::Last if *receiver == About::Nodes => Some(About::MaybeNode),
            _ => None,
        }
    }
}

fn merge(locals: &mut [About], others: Vec<About>) {
    for (local, other) in locals.iter_mut().zip(others) {
        if *local != other {
            *local = About::Unknown;
        }
    }
}
