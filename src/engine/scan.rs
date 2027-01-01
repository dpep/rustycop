//! One pass over a file's nodes, calling cops.

use super::plan::{ActiveCop, CopIndex, Names, Plan};
use super::report::{CopError, HandedOver, Report, location, reported};
use crate::cop::{Cop, Cx, Hook, Problem, Scratch, Suppresses};
use crate::directive::WithNames;
use crate::tree::{Ast, NodeId};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;
use std::sync::atomic::Ordering;

/// The scan's part of a worker's buffers.
#[derive(Default)]
pub(crate) struct Scanner {
    scratch: Scratch,
    names: Names,
    /// By the cops' places in the plan.
    active: Vec<bool>,
    /// Open nodes that some cop wants to know the end of.
    open: Vec<(NodeId, u32)>,
    pub(crate) calls: Vec<u64>,
}

impl Scanner {
    /// Runs the plan's cops for which `applies` holds, given their ids.
    pub(crate) fn scan(
        &mut self,
        ast: &Ast,
        plan: &Plan,
        applies: &dyn Fn(usize) -> bool,
        suppresses: Suppresses<'_>,
        directives: Option<WithNames<'_>>,
    ) -> Report {
        self.active.clear();
        self.active
            .extend(plan.cops.iter().map(|cop| applies(cop.id)));
        self.calls.clear();
        self.calls.resize(plan.cops.len(), 0);
        self.scratch.start(plan.cops.len());
        self.names.start(ast.name_count());
        self.open.clear();

        let _quiet = Quiet::start();
        let mut run = Run {
            active: &self.active,
            calls: &mut self.calls,
            cx: Cx {
                ast,
                cops: &plan.cops,
                cop: 0,
                scratch: &mut self.scratch,
                suppresses,
                directives,
            },
        };
        run.hook(Hook::Start);
        for node in ast.root().into_iter().flat_map(|root| root.each_node()) {
            let id = node.id();
            while let Some(&(done, end)) = self.open.last()
                && end <= id.index()
            {
                self.open.pop();
                let done = ast.node(done);
                run.nodes(plan.leave(done.kind()), done.id(), |cop, cx| {
                    cop.on_leave(done, cx);
                });
            }
            run.nodes(plan.enter(node.kind()), id, |cop, cx| cop.on_node(node, cx));
            let named = plan.by_name(node, &mut self.names);
            run.nodes(named, id, |cop, cx| cop.on_node(node, cx));
            if !plan.leave(node.kind()).is_empty() {
                self.open.push((id, node.end_index()));
            }
        }
        while let Some((done, _)) = self.open.pop() {
            let done = ast.node(done);
            run.nodes(plan.leave(done.kind()), done.id(), |cop, cx| {
                cop.on_leave(done, cx);
            });
        }
        run.hook(Hook::End);

        let source = ast.source();
        let mut chars = source.char_cursor();
        let problems = self.scratch.problems.drain(..);
        let errors = problems
            .map(|problem| CopError {
                cop: plan.cops[problem.cop].name().clone(),
                message: problem.message,
                thrown_at: problem.thrown_at,
                at: problem
                    .node
                    .map(|id| location(source, &mut chars, Some(ast.node(id).span()))),
            })
            .collect();
        let handed_over = std::mem::take(&mut self.scratch.handed_over);
        let is_ours = |cop: usize| !handed_over.iter().any(|(other, _)| *other == cop);
        let allowed = self.scratch.take_allowed();
        let allowed = allowed.filter(|(cop, _)| is_ours(*cop));
        let allowed = allowed.map(|(cop, allowed)| (plan.cops[cop].name().clone(), allowed));
        let allowed = allowed.collect();
        let found = self.scratch.found.drain(..);
        let found = found.filter(|found| is_ours(found.cop));
        Report {
            offenses: reported(source, &plan.cops, found),
            errors,
            handed_over: handed_over
                .iter()
                .map(|(cop, reason)| HandedOver {
                    cop: plan.cops[*cop].name().clone(),
                    reason: reason.clone(),
                })
                .collect(),
            allowed,
        }
    }
}

struct Run<'a> {
    active: &'a [bool],
    calls: &'a mut [u64],
    cx: Cx<'a>,
}

impl<'a> Run<'a> {
    #[inline]
    fn nodes(&mut self, cops: &[CopIndex], node: NodeId, call: impl Fn(&dyn Cop, &mut Cx<'a>)) {
        for &cop in cops {
            let cop = usize::from(cop);
            if self.active[cop] {
                self.calls[cop] += 1;
                self.call(cop, Some(node), &call);
            }
        }
    }

    /// Calls a hook of every cop that overrides it.
    fn hook(&mut self, hook: Hook) {
        let cops: &'a [ActiveCop] = self.cx.cops;
        for (index, cop) in cops.iter().enumerate() {
            let overrides = match hook {
                Hook::Start => &cop.has_start,
                Hook::End => &cop.has_end,
            };
            if !self.active[index] || !overrides.load(Ordering::Relaxed) {
                continue;
            }
            self.call(index, None, &|cop, cx| match hook {
                Hook::Start => cop.on_start(cx),
                Hook::End => cop.on_end(cx),
            });
            if self.cx.scratch.not_overridden.take().is_some() {
                overrides.store(false, Ordering::Relaxed);
            } else {
                self.calls[index] += 1;
            }
        }
    }

    #[inline]
    fn call(&mut self, index: usize, node: Option<NodeId>, call: &impl Fn(&dyn Cop, &mut Cx<'a>)) {
        self.cx.cop = index;
        if !self.cx.scratch.handed_over.is_empty() && self.cx.scratch.is_handed_over(index) {
            return;
        }
        let cop = &*self.cx.cops[index].cop;
        let cx = &mut self.cx;
        // What a panic can leave half done is this cop's own state.
        if catch_unwind(AssertUnwindSafe(|| call(cop, cx))).is_err() {
            self.problem(index, node);
        }
    }

    /// A cop that fails on one node fails on many, so each place in its code is
    /// reported once.
    #[cold]
    fn problem(&mut self, cop: usize, node: Option<NodeId>) {
        let Panic { message, thrown_at } = PANIC.take().unwrap_or_default();
        let problems = &mut self.cx.scratch.problems;
        let known = |p: &Problem| p.cop == cop && p.thrown_at == thrown_at;
        if !problems.iter().any(known) {
            problems.push(Problem {
                cop,
                message,
                thrown_at,
                node,
            });
        }
    }
}

#[derive(Default)]
struct Panic {
    message: String,
    thrown_at: String,
}

thread_local! {
    static IN_COP: Cell<bool> = const { Cell::new(false) };
    /// The last panic in a cop.
    static PANIC: RefCell<Option<Panic>> = const { RefCell::new(None) };
}

/// While it lives, a panic on this thread is kept instead of printed.
struct Quiet;

impl Quiet {
    fn start() -> Self {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let print = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                if !IN_COP.get() {
                    return print(info);
                }
                let message = info.payload_as_str().unwrap_or("panicked");
                let thrown_at = info.location().map(ToString::to_string);
                PANIC.set(Some(Panic {
                    message: message.to_owned(),
                    thrown_at: thrown_at.unwrap_or_default(),
                }));
            }));
        });
        IN_COP.set(true);
        Self
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        IN_COP.set(false);
        // A panic that gets here is the engine's own.
        if std::thread::panicking()
            && let Some(panic) = PANIC.take()
        {
            eprintln!("{} ({})", panic.message, panic.thrown_at);
        }
    }
}
