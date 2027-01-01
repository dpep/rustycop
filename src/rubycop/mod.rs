//! Cops written in Ruby, run without Ruby.
//!
//! A cop's source is read once (`read`), turned into something that runs
//! (`lower`), and then called like any other cop (`run`). Two things can keep it
//! from that: something about its class that we can't judge, which refuses the
//! cop, and something in a method that only Ruby can do, which hands over the
//! files that get there. Nothing is ever guessed.

mod facts;
mod ir;
mod lists;
mod lower;
mod methods;
mod names;
mod nodes;
mod read;
mod regex;
mod run;
mod state;
mod value;

#[cfg(test)]
mod tests;

pub use ir::Refusal;

use crate::cop::{Cop, CopDef, Cx, Interests};
use crate::tree::{Kind, Node};
use ir::{Callee, Program};
use read::Library;
use run::Run;
use state::Kept;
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

/// The cops in these files, given as path and code. What a cop needs from
/// another file is only found if that file is there too.
pub fn read(files: &[(&str, &str)]) -> Vec<Found> {
    let library = Library::read(files);
    let modules = library.modules();
    let cops = modules.iter().filter(|module| read::is_cop(module));
    cops.filter_map(|cop| {
        Some(Found {
            name: read::cop_name(&cop.path)?,
            cop: compile(&library, &modules, cop),
        })
    })
    .collect()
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
        CopDef::new(self.name.clone(), move |_| Ok(Running(cop.clone())))
    }
}

struct Compiled {
    program: Program,
    interests: Interests,
    /// The method for each type of node, on the way in and out.
    enter: Vec<Option<usize>>,
    leave: Vec<Option<usize>>,
    on_start: Option<usize>,
    on_end: Option<usize>,
    initializer: Option<usize>,
    /// `RESTRICT_ON_SEND`, when there is one.
    restrict: Option<Vec<String>>,
}

fn compile(
    library: &Library,
    modules: &[read::Module<'_>],
    cop: &read::Module<'_>,
) -> Result<RubyCop, Vec<Refusal>> {
    let mut refusals = Vec::new();
    let parts = read::parts(library, modules, cop, &mut refusals);
    if !refusals.is_empty() {
        return Err(refusals);
    }
    let mut lowerer = lower::Lowerer::new(library, modules, cop, &parts);
    let mut method = |name: &str| match lowerer.callee(name) {
        Some(Ok(Callee::Method(index))) => Ok(Some(index)),
        Some(Ok(Callee::Matcher(_))) | None => Ok(None),
        Some(Err(refusal)) => Err(refusal),
    };
    let mut hooks = Vec::new();
    for member in parts.members.iter().filter(|member| member.is_public) {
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
    let initializer = lowerer.initializer().unwrap_or_else(|refusal| {
        refusals.push(refusal);
        None
    });
    lowerer.finish();
    lowerer.program.message_method = message_method;
    lowerer.program.message_constant = lowerer.constant("MSG").ok();
    let restrict = match lowerer.has_constant("RESTRICT_ON_SEND") {
        false => None,
        true => match lowerer.constant("RESTRICT_ON_SEND") {
            Ok(index) => names_in(&lowerer.program.constants[index]),
            Err(what) => {
                refusals.push(Refusal {
                    path: library.files[usize::from(cop.file)].path.clone(),
                    line: cop.node.first_line(),
                    what,
                });
                None
            }
        },
    };
    if !refusals.is_empty() {
        return Err(refusals);
    }
    let program = lowerer.program;
    let none = || vec![None; Kind::ALL.len()];
    let mut compiled = Compiled {
        interests: Interests::new(),
        enter: none(),
        leave: none(),
        on_start,
        on_end,
        initializer,
        // An empty list restricts nothing.
        restrict: restrict.filter(|names| !names.is_empty()),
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
        name: read::cop_name(&cop.path).expect("only these are compiled"),
        compiled: Arc::new(compiled),
    })
}

fn names_in(constant: &Const) -> Option<Vec<String>> {
    let (Const::Array(values) | Const::Set(values)) = constant else {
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
            Some(_) if self.restrict.is_some() && kind.is_call() => self.restrict.clone(),
            Some(method) => names::names(&self.program, method, &[kind]),
        };
        let mut interests = Interests::new();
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

    /// Runs one of the cop's methods, and keeps what it changed.
    fn call<'a>(&self, method: usize, node: Option<Node<'a>>, cx: &mut Cx<'a>) {
        let mut kept = std::mem::take(cx.state::<Kept>());
        // A panic is an edit that RuboCop would raise for.
        let result = catch_unwind(AssertUnwindSafe(|| {
            let state = kept.restore(cx, self.program.ivars.len());
            let (source, root) = (cx.source(), cx.root());
            let run = Run::new(&self.program, Some(source), root, Some(cx), state);
            if let Some(method) = self.initializer
                && kept.start()
            {
                run.callback(method, None)?;
            }
            run.callback(method, node.map(Value::Node))?;
            kept.keep(run.finish());
            Ok::<(), Refusal>(())
        }));
        match result {
            Ok(Ok(())) => *cx.state::<Kept>() = kept,
            Ok(Err(refusal)) => cx.hand_over(refusal.to_string()),
            Err(panic) => {
                let message = panic.downcast_ref::<String>().map(String::as_str);
                let message = message.or(panic.downcast_ref::<&str>().copied());
                let at = self.program.methods[method].at;
                let refusal = self.program.refusal(at, message.unwrap_or("a failure"));
                cx.hand_over(refusal.to_string());
            }
        }
    }

    fn is_restricted(&self, node: Node<'_>) -> bool {
        node.kind().is_call()
            && self.restrict.as_ref().is_some_and(|names| {
                let name = node.method_name().unwrap_or_default();
                !names.iter().any(|known| known == name)
            })
    }
}

struct Running(Arc<Compiled>);

impl Cop for Running {
    fn interests(&self) -> Interests {
        self.0.interests.clone()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        match self.0.on_start {
            Some(method) => self.0.call(method, None, cx),
            None => cx.not_overridden(crate::cop::Hook::Start),
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(method) = self.0.enter[node.kind() as usize]
            && !self.0.is_restricted(node)
        {
            self.0.call(method, Some(node), cx);
        }
    }

    fn on_leave<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(method) = self.0.leave[node.kind() as usize]
            && !self.0.is_restricted(node)
        {
            self.0.call(method, Some(node), cx);
        }
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        match self.0.on_end {
            Some(method) => self.0.call(method, None, cx),
            None => cx.not_overridden(crate::cop::Hook::End),
        }
    }
}
