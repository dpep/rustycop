//! One pass over a file's nodes, calling cops.

use super::correct::{Correcting, Round, round};
use super::plan::{ActiveCop, CopIndex, Names, Plan};
use super::report::{CopError, HandedOver, Report, location, reported};
use crate::cop::{Cop, Cx, Found, Hook, Problem, Scratch, Suppresses};
use crate::directive::WithNames;
use crate::source::{Source, Span};
use crate::tree::{Ast, Node, NodeId};
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;
use std::sync::atomic::Ordering;

/// Which nodes of its kinds a cop is called for in this file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Wants {
    All,
    Multiline,
    Nothing,
}

/// The scan's part of a worker's buffers.
#[derive(Default)]
pub(crate) struct Scanner {
    scratch: Scratch,
    names: Names,
    /// By the cops' places in the plan.
    wants: Vec<Wants>,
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
        correcting: Option<Correcting>,
    ) -> Report {
        self.wants.clear();
        self.wants.extend(plan.cops.iter().map(|cop| {
            if !applies(cop.id) {
                Wants::Nothing
            } else if cop.multiline {
                Wants::Multiline
            } else {
                Wants::All
            }
        }));
        self.calls.clear();
        self.calls.resize(plan.cops.len(), 0);
        self.scratch.start(plan.cops.len());
        self.names.start(ast.name_count());
        self.open.clear();

        let _quiet = Quiet::start();
        let mut run = Run {
            wants: &mut self.wants,
            calls: &mut self.calls,
            cx: Cx {
                ast,
                cops: &plan.cops,
                cop: 0,
                scratch: &mut self.scratch,
                suppresses,
                directives,
                correcting,
            },
        };
        run.hook(Hook::Start);
        let mut line = Line::default();
        for node in ast.root().into_iter().flat_map(|root| root.each_node()) {
            while let Some(&(done, end)) = self.open.last()
                && end <= node.id().index()
            {
                self.open.pop();
                run.leave(ast.node(done), plan);
            }
            let (any, named) = (plan.enter(node.kind()), plan.by_name(node, &mut self.names));
            if !any.is_empty() || !named.is_empty() {
                let is_single_line =
                    plan.is_by_lines(node.kind()) && !line.goes_past(node.span(), ast.source());
                let most = match is_single_line {
                    true => Wants::All,
                    false => Wants::Multiline,
                };
                run.nodes(any, node, most, |cop, cx| cop.on_node(node, cx));
                run.nodes(named, node, most, |cop, cx| cop.on_node(node, cx));
            }
            if !plan.leave(node.kind()).is_empty() {
                self.open.push((node.id(), node.end_index()));
            }
        }
        while let Some((done, _)) = self.open.pop() {
            run.leave(ast.node(done), plan);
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
        let mut found: Vec<Found> = found.filter(|found| is_ours(found.cop)).collect();
        let round = correcting.map_or(Round::Unchanged, |correcting| {
            round(source.text(), &plan.cops, &mut found, correcting)
        });
        Report {
            offenses: reported(source, &plan.cops, found.into_iter()),
            round,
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

/// The line of the last node, which is often the next one's as well.
#[derive(Default)]
struct Line {
    start: u32,
    /// Where the next one starts.
    end: u32,
}

impl Line {
    /// Whether the span, which starts in this line, ends in another.
    #[inline]
    fn goes_past(&mut self, span: Span, source: &Source) -> bool {
        if !(self.start..self.end).contains(&span.start) {
            let line = source.line(span.start) as usize;
            let starts = source.line_starts();
            self.start = starts[line - 1];
            self.end = starts.get(line).copied().unwrap_or(u32::MAX);
        }
        span.end >= self.end
    }
}

struct Run<'a> {
    wants: &'a mut [Wants],
    calls: &'a mut [u64],
    cx: Cx<'a>,
}

impl<'a> Run<'a> {
    /// Calls those of the cops that want this much or less.
    #[inline]
    fn nodes(
        &mut self,
        cops: &[CopIndex],
        node: Node<'a>,
        most: Wants,
        call: impl Fn(&dyn Cop, &mut Cx<'a>),
    ) {
        let mut rest = cops.iter();
        while !rest.as_slice().is_empty() {
            // What a panic can leave half done is this cop's own state. The cops after
            // it still get the node.
            let done = catch_unwind(AssertUnwindSafe(|| {
                for &cop in rest.by_ref() {
                    let cop = usize::from(cop);
                    if self.wants[cop] <= most {
                        self.calls[cop] += 1;
                        self.cx.cop = cop;
                        call(&*self.cx.cops[cop].cop, &mut self.cx);
                    }
                }
            }));
            if done.is_err() {
                self.problem(Some(node.id()));
            }
        }
        self.drop_handed_over();
    }

    fn leave(&mut self, node: Node<'a>, plan: &Plan) {
        let cops = plan.leave(node.kind());
        self.nodes(cops, node, Wants::Multiline, |cop, cx| {
            cop.on_leave(node, cx)
        });
    }

    /// A cop that left the file to RuboCop isn't called again.
    #[inline]
    fn drop_handed_over(&mut self) {
        for (cop, _) in &self.cx.scratch.handed_over {
            self.wants[*cop] = Wants::Nothing;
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
            if self.wants[index] == Wants::Nothing || !overrides.load(Ordering::Relaxed) {
                continue;
            }
            self.cx.cop = index;
            let cx = &mut self.cx;
            let done = catch_unwind(AssertUnwindSafe(|| match hook {
                Hook::Start => cop.cop.on_start(cx),
                Hook::End => cop.cop.on_end(cx),
            }));
            if done.is_err() {
                self.problem(None);
            }
            if self.cx.scratch.not_overridden.take().is_some() {
                overrides.store(false, Ordering::Relaxed);
            } else {
                self.calls[index] += 1;
            }
        }
        self.drop_handed_over();
    }

    /// A cop that fails on one node fails on many, so each place in its code is
    /// reported once.
    #[cold]
    fn problem(&mut self, node: Option<NodeId>) {
        let cop = self.cx.cop;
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
