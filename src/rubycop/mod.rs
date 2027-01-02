//! Cops written in Ruby, run without Ruby.
//!
//! A cop's source is read once (`read`), turned into something that runs
//! (`lower`), and then called like any other cop (`run`). Two things can keep it
//! from that: something about its class that we can't judge, which refuses the
//! cop, and something in a method that only Ruby can do, which hands over the
//! files that get there. Nothing is ever guessed.

mod classes;
mod comments;
mod facts;
mod hashes;
mod installed;
mod ir;
mod lists;
mod loaded;
mod lower;
mod methods;
mod names;
mod nodes;
mod offsets;
mod pure;
mod read;
mod regex;
mod run;
mod settings;
mod state;
mod tokens;
mod value;
mod variables;

#[cfg(test)]
mod tests;

pub use installed::read_installed;
pub use ir::Refusal;
pub(crate) use loaded::{Loaded, Module, Written, read_loaded};
pub(crate) use read::Needed;

use crate::config::ConfigError;
use crate::cop::{Cop, CopDef, CopMeta, Cx, Interests};
use crate::engine::{Panic, in_parallel};
use crate::tree::{Kind, Node, NodeId};
use ir::{Callee, Program};
use read::{Library, NodeClasses};
use run::Run;
use settings::Settings;
use std::cell::Cell;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use value::{Const, Value};

/// A cop found in a Ruby file.
pub struct Found {
    /// Such as `Style/Foo`.
    pub name: String,
    /// The cop, or all that keeps us from running it.
    pub cop: Result<RubyCop, Vec<Refusal>>,
}

/// A cop that runs here, though not necessarily on every file.
#[derive(Clone)]
pub struct RubyCop {
    name: String,
    compiled: Arc<Compiled>,
}

/// The cops in these files, given as path and code.
///
/// `others` is code that they use, in the same form: helpers, and the files of
/// RuboCop and its plugins that have a mixin or superclass of theirs. A cop that
/// needs something from a file that is in neither goes to Ruby.
///
/// A cop here may have the name of one of RuboCop's own, which it then changes.
/// That one must not run as if nothing had happened.
pub fn read(files: &[(&str, &str)], others: &[(&str, &str)]) -> Vec<Found> {
    found(&Library::read(files, others))
}

/// The cops in these files of RuboCop itself, of whatever version. They define
/// RuboCop's cops, where the same code in `read` would change them.
pub fn read_rubocops_own(files: &[(&str, &str)], others: &[(&str, &str)]) -> Vec<Found> {
    let mut library = Library::read(files, others);
    library.is_rubocop = true;
    found(&library)
}

fn found(library: &Library) -> Vec<Found> {
    let modules = library.modules();
    // Any cop may use what couldn't be read, or was changed.
    let mut everywhere = library.broken.clone();
    everywhere.extend(read::changes_rubocop(library, &modules));
    everywhere.extend(read::unnamed_cops(library));
    let nodes = NodeClasses::read(library, &modules);
    let cops = read::cops(library, &modules);
    let compiled = each(&cops, |&cop| match everywhere.is_empty() {
        true => compile(library, &modules, &nodes, cop),
        false => Err(everywhere.clone()),
    });
    let cops = cops.iter().zip(compiled);
    let cops = cops.map(|(&cop, compiled)| Found {
        name: read::cop_name(&modules[cop].path),
        cop: compiled.unwrap_or_else(give_up),
    });
    cops.collect()
}

fn give_up(panic: Panic) -> Result<RubyCop, Vec<Refusal>> {
    Err(vec![Refusal {
        path: Arc::default(),
        line: 0,
        what: panic.to_string(),
    }])
}

/// Does this for all of them on several threads, and keeps their order.
fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<Result<R, Panic>> {
    // More threads add to the CPU time and hardly shorten the wait.
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    let mut done = Vec::with_capacity(items.len());
    in_parallel(
        items,
        threads,
        |_, item| work(item),
        |_, result| {
            done.push(result);
            ControlFlow::Continue(())
        },
    );
    done
}

impl RubyCop {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The places that send a file to Ruby when the cop gets there.
    pub fn escapes(&self) -> &[Refusal] {
        &self.compiled.program.escapes
    }

    /// What it looks at.
    pub fn interests(&self) -> &Interests {
        &self.compiled.interests
    }

    pub fn def(&self) -> CopDef {
        let cop = self.compiled.clone();
        let meta = cop.meta.clone();
        let mut def = CopDef::new(self.name.clone(), move |config| {
            let whole = config.whole();
            let needs = cop.program.requirements.iter();
            let needs = needs.map(|need| match need.is_target {
                true => whole.targets_rails(&need.versions),
                false => whole.locks_gem(&need.gem, &need.versions),
            });
            let needs: Vec<Option<bool>> = needs.collect();
            if needs.contains(&None) {
                return Err(ConfigError("an unusual `requires_gem`".into()));
            }
            Ok(Running {
                is_wanted: !needs.contains(&Some(false)),
                settings: Settings::new(&cop.program.sections, config),
                cop: cop.clone(),
            })
        });
        def.meta = meta;
        def
    }
}

struct Compiled {
    program: Program,
    interests: Interests,
    meta: CopMeta,
    /// The method for each type of node, on the way in and out.
    enter: Vec<Option<usize>>,
    leave: Vec<Option<usize>>,
    on_start: Option<usize>,
    on_end: Option<usize>,
    /// For each scope that ends.
    on_scope: Option<usize>,
    initializer: Option<usize>,
    /// `RESTRICT_ON_SEND`, when there is one.
    restrict: Option<Vec<String>>,
    /// Only Ruby knows all of its names.
    is_restrict_partial: bool,
}

fn compile<'l>(
    library: &'l Library,
    modules: &read::Modules<'l>,
    nodes: &NodeClasses<'l>,
    cop: usize,
) -> Result<RubyCop, Vec<Refusal>> {
    let mut refusals = Vec::new();
    let parts = read::parts(library, modules, cop, &mut refusals);
    if !refusals.is_empty() {
        return Err(refusals);
    }
    let parts = Arc::new(parts);
    let mut lowerer = lower::Lowerer::new(library, modules, nodes, parts.clone());
    let mut method = |name: &str| match lowerer.callee(name) {
        Some(Ok(Callee::Method(index))) => Ok(Some(index)),
        Some(Ok(Callee::Matcher(_))) | None => Ok(None),
        Some(Err(refusal)) => Err(refusal),
    };
    let mut hooks = Vec::new();
    let mut seen = Vec::new();
    for member in &parts.members {
        // The first of a name is the one that counts.
        if seen.contains(&&*member.name) {
            continue;
        }
        seen.push(&*member.name);
        if !member.is_public {
            continue;
        }
        let hook = member.name.strip_prefix("on_").map(|name| (name, true));
        let hook = hook.or(member.name.strip_prefix("after_").map(|name| (name, false)));
        let Some((kind, enter)) = hook else { continue };
        let Some(kind) = Kind::from_name(kind) else {
            continue;
        };
        match method(&member.name) {
            Ok(Some(index)) => hooks.push((kind, enter, index)),
            Ok(None) => {}
            Err(refusal) => refusals.push(refusal),
        }
    }
    let mut special = |name: &str| {
        method(name).unwrap_or_else(|refusal| {
            refusals.push(refusal);
            None
        })
    };
    let on_start = special("on_new_investigation");
    let on_end = special("on_investigation_end");
    let message_method = special("message");
    let is_hook = |names: &[&str]| {
        let mut all = parts.members.iter();
        parts.joins_variables && all.any(|m| m.is_public && names.contains(&&*m.name))
    };
    let on_scope = match is_hook(&[variables::HOOK]) {
        true => special(variables::HOOK),
        false => None,
    };
    if is_hook(&variables::OTHER_HOOKS) {
        let at = library.place(modules[cop].file, modules[cop].node);
        refusals.push(library.refusal(at, "a cop that looks at variables before their scope ends"));
    }
    let initializer = lowerer.initializer().unwrap_or_else(|refusal| {
        refusals.push(refusal);
        None
    });
    lowerer.finish();
    lowerer.program.severity = read::default_severity(modules, &modules[cop].path);
    lowerer.program.message_method = message_method;
    lowerer.program.message_constant = lowerer.own_constant("MSG").and_then(Result::ok);
    let restrict = match lowerer.own_constant("RESTRICT_ON_SEND") {
        None => None,
        Some(Ok(index)) => names_in(&lowerer.program.constants[index]),
        Some(Err(what)) => {
            let at = library.place(modules[cop].file, modules[cop].node);
            refusals.push(library.refusal(at, what));
            None
        }
    };
    let is_restrict_partial = matches!(lowerer.own_constant("RESTRICT_ON_SEND"), Some(Ok(index))
        if matches!(lowerer.program.constants[index], Const::Partly(_)));
    let program = &lowerer.program;
    let has_memory = !program.ivars.is_empty()
        || parts
            .members
            .iter()
            .any(|m| matches!(m.kind, read::MemberKind::Limit(_)));
    if is_restrict_partial && has_memory {
        let at = library.place(modules[cop].file, modules[cop].node);
        refusals.push(library.refusal(at, "a `RESTRICT_ON_SEND` that only Ruby has all of"));
    }
    if !refusals.is_empty() {
        return Err(refusals);
    }
    let mut program = lowerer.program;
    for method in 0..program.methods.len() {
        program.methods[method].is_pure = pure::is_pure(&program, method);
    }
    let none = || vec![None; Kind::ALL.len()];
    let mut compiled = Compiled {
        interests: Interests::new(),
        meta: parts.meta.clone(),
        enter: none(),
        leave: none(),
        on_start,
        on_end,
        on_scope,
        initializer,
        // An empty list restricts nothing.
        restrict: restrict.filter(|names| !names.is_empty()),
        is_restrict_partial,
        program,
    };
    for (kind, enter, method) in hooks {
        let table = if enter {
            &mut compiled.enter
        } else {
            &mut compiled.leave
        };
        table[kind as usize] = Some(method);
    }
    compiled.interests = compiled.find_interests();
    Ok(RubyCop {
        name: read::cop_name(&modules[cop].path),
        compiled: Arc::new(compiled),
    })
}

fn names_in(constant: &Const) -> Option<Vec<String>> {
    let (Const::Array(values) | Const::Set(values) | Const::Partly(values)) = constant else {
        return None;
    };
    // A string never equals a method's name.
    let names = values.iter().filter_map(|value| match value {
        Const::Sym(name) => Some(name.to_string()),
        _ => None,
    });
    Some(names.collect())
}

impl Compiled {
    fn find_interests(&self) -> Interests {
        let hooked = |table: &[Option<usize>], kind: Kind| table[kind as usize];
        let names = |kind: Kind| match hooked(&self.enter, kind) {
            None => Some(Vec::new()),
            Some(_) if self.is_restrict_partial && kind.is_call() => None,
            Some(_) if self.restrict.is_some() && kind.is_call() => self.restrict.clone(),
            Some(method) => names::names(&self.program, method, &[kind]),
        };
        let mut interests = Interests::new();
        if self.program.wants_tokens {
            interests = interests.tokens();
        }
        match (names(Kind::Send), names(Kind::Csend)) {
            (Some(sends), Some(csends)) => {
                let others = sends.iter().filter(|name| !csends.contains(name));
                interests = interests.sends(&others.collect::<Vec<_>>());
                interests = interests.calls(&csends);
            }
            _ => interests = interests.every_call(),
        }
        let is_hooked = |kind: &Kind| hooked(&self.enter, *kind).is_some();
        let blocks: Option<Vec<Vec<String>>> =
            Kind::ANY_BLOCK.iter().map(|kind| names(*kind)).collect();
        match blocks {
            Some(blocks) => {
                let mut blocks = blocks.concat();
                blocks.sort_unstable();
                blocks.dedup();
                interests = interests.blocks_of(&blocks);
            }
            None => {
                let kinds = Kind::ANY_BLOCK.iter().copied().filter(is_hooked);
                interests = interests.kinds(&kinds.collect::<Vec<_>>());
            }
        }
        let others = Kind::ALL.iter().copied().filter(is_hooked);
        let others = others.filter(|kind| !kind.is_call() && !kind.is_any_block());
        interests = interests.kinds(&others.collect::<Vec<_>>());
        let leave = Kind::ALL.iter().copied();
        let leave = leave.filter(|kind| hooked(&self.leave, *kind).is_some());
        interests.leave(&leave.collect::<Vec<_>>())
    }

    /// Runs the cop on a file, as all the calls of its methods there.
    fn run<'a>(&self, calls: &[Later], settings: &Settings, cx: &mut Cx<'a>) {
        let latest = Cell::new(0);
        let ast = cx.ast;
        // A panic is an edit that RuboCop would raise for.
        let result = catch_unwind(AssertUnwindSafe(|| {
            let run = Run::new(&self.program, settings, Some(ast), Some(cx));
            if let Some(method) = self.initializer {
                run.callback(method, Vec::new())?;
            }
            for (method, arg) in calls {
                latest.set(*method);
                let node = match arg {
                    Arg::Node(id) => Some(ast.node(*id)),
                    _ => None,
                };
                run.is_unsure
                    .set(node.is_some_and(|node| self.is_unlisted(node)));
                let args = match arg {
                    Arg::Scope(n) => run.ended_scope(*n),
                    _ => node.map(Value::Node).into_iter().collect(),
                };
                run.callback(*method, args)?;
            }
            run.finish();
            Ok::<(), Refusal>(())
        }));
        match result {
            Ok(Ok(())) => {}
            Ok(Err(refusal)) => cx.hand_over(refusal.to_string()),
            Err(panic) => {
                let message = panic.downcast_ref::<String>().map(String::as_str);
                let message = message.or(panic.downcast_ref::<&str>().copied());
                let at = self.program.methods[latest.get()].at;
                let refusal = self.program.refusal(at, message.unwrap_or("a failure"));
                cx.hand_over(refusal.to_string());
            }
        }
    }

    fn is_restricted(&self, node: Node<'_>) -> bool {
        !self.is_restrict_partial && self.is_unlisted(node)
    }

    fn is_unlisted(&self, node: Node<'_>) -> bool {
        node.kind().is_call()
            && self.restrict.as_ref().is_some_and(|names| {
                let name = node.method_name().unwrap_or_default();
                !names.iter().any(|known| known == name)
            })
    }
}

/// A method to call.
type Later = (usize, Arg);

enum Arg {
    None,
    Node(NodeId),
    /// By its place among those that end.
    Scope(usize),
}

/// What the engine asks of the cop is kept, and done at the end of the file. What
/// the cop remembers from one call to the next can then borrow from the tree.
struct Running {
    cop: Arc<Compiled>,
    settings: Settings,
    /// The project has the gems that the cop is for.
    is_wanted: bool,
}

impl Cop for Running {
    fn interests(&self) -> Interests {
        match self.is_wanted {
            true => self.cop.interests.clone(),
            false => Interests::new(),
        }
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        // RuboCop goes through the variables before it walks the tree.
        let on_start = self.cop.on_start.map(|method| (method, Arg::None));
        let scopes = self.cop.on_scope.into_iter();
        let scopes = scopes.flat_map(|method| {
            let scopes = 0..crate::scopes::scopes(cx.ast).len();
            scopes.map(move |n| (method, Arg::Scope(n)))
        });
        let is_called = self.cop.on_start.is_some() || self.cop.on_scope.is_some();
        match self.is_wanted && is_called {
            true => cx
                .state::<Vec<Later>>()
                .extend(on_start.into_iter().chain(scopes)),
            false => cx.not_overridden(crate::cop::Hook::Start),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(method) = self.cop.enter[node.kind() as usize]
            && !self.cop.is_restricted(node)
        {
            cx.state::<Vec<Later>>()
                .push((method, Arg::Node(node.id())));
        }
    }

    fn on_leave<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(method) = self.cop.leave[node.kind() as usize]
            && !self.cop.is_restricted(node)
        {
            cx.state::<Vec<Later>>()
                .push((method, Arg::Node(node.id())));
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        if !self.is_wanted {
            return cx.not_overridden(crate::cop::Hook::End);
        }
        let mut calls = std::mem::take(cx.state::<Vec<Later>>());
        calls.extend(self.cop.on_end.map(|method| (method, Arg::None)));
        if !calls.is_empty() {
            self.cop.run(&calls, &self.settings, cx);
        }
    }
}
