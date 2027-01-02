//! Linting files, one after another or in parallel.

use super::correct::Correcting;
use super::panic::{Panic, guarded};
use super::plan::Plan;
use super::report::Report;
use super::scan::Scanner;
use super::syntax;
use crate::cop::Suppresses;
use crate::directive::WithNames;
use crate::source::{Source, SourceError};
use crate::tree::{Ast, Diagnostic, ParseError, RubyVersion};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// The parser, lowering and some cops recurse. Only what is used becomes memory.
pub(crate) const STACK: usize = 16 << 20;

/// How many results for each thread may wait for the one that takes them.
const QUEUED: usize = 8;

/// Why a file has no tree for cops to look at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Failure {
    /// The bytes aren't text. The message is RuboCop's.
    Unreadable(String),
    Syntax(Vec<Diagnostic>),
    /// RuboCop may be able to lint the file, and we can't say anything.
    Unsupported(String),
}

/// One thread's buffers. A file is two steps, because its directives have a
/// say in which plan it gets: `parse`, then `scan` or `failed`.
#[derive(Default)]
pub(crate) struct Worker {
    ast: Ast,
    scanner: Scanner,
}

impl Worker {
    /// Reads one file. `path` is what cops and `__FILE__` see. `tokens` says
    /// whether a cop is likely to want them: getting them later costs another parse.
    ///
    /// # Errors
    /// When there is nothing to scan. The comments are there for `Syntax`.
    pub(crate) fn parse(
        &mut self,
        path: &str,
        bytes: Vec<u8>,
        ruby: (u8, u8),
        tokens: bool,
    ) -> Result<&Ast, Failure> {
        let source = Source::new(path, bytes).map_err(|err| match err {
            SourceError::Invalid(message) => Failure::Unreadable(message),
            SourceError::UnknownEncoding(name) => {
                Failure::Unsupported(format!("{name} is an encoding only RuboCop reads"))
            }
            SourceError::TooLarge => Failure::Unsupported("the file is over 2 GB".into()),
        })?;
        match self.ast.parse(source, RubyVersion(ruby.0, ruby.1), tokens) {
            Ok(()) => match self.ast.differs() {
                None => Ok(&self.ast),
                Some(what) => Err(Failure::Unsupported(format!(
                    "{what}, for Ruby {}.{}",
                    ruby.0, ruby.1
                ))),
            },
            Err(ParseError::Syntax(errors)) => Err(Failure::Syntax(errors)),
            Err(ParseError::TooDeep) => {
                Err(Failure::Unsupported("the code is nested too deeply".into()))
            }
        }
    }

    /// The file parsed last.
    pub(crate) fn ast(&self) -> &Ast {
        &self.ast
    }

    /// Runs the plan's cops for which `applies` holds, given their ids.
    pub(crate) fn scan(
        &mut self,
        plan: &Plan,
        applies: &dyn Fn(usize) -> bool,
        suppresses: Suppresses<'_>,
    ) -> Report {
        self.scanner
            .scan(&self.ast, plan, applies, suppresses, None, None)
    }

    /// The same with the file's directives, for cops that read them, and with
    /// corrections if `correcting`.
    pub(crate) fn scan_with(
        &mut self,
        plan: &Plan,
        applies: &dyn Fn(usize) -> bool,
        suppresses: Suppresses<'_>,
        directives: WithNames<'_>,
        correcting: Option<Correcting>,
    ) -> Report {
        let directives = Some(directives);
        self.scanner
            .scan(&self.ast, plan, applies, suppresses, directives, correcting)
    }

    /// What `Lint/Syntax` says of a file that `parse` failed on. `None` for an
    /// unsupported one, which has to go to RuboCop.
    pub(crate) fn failed(
        &self,
        failure: &Failure,
        ruby: (u8, u8),
        suppresses: Suppresses<'_>,
    ) -> Option<Report> {
        match failure {
            Failure::Unreadable(message) => Some(syntax::unreadable(message.clone())),
            Failure::Syntax(errors) => {
                let source = self.ast.source();
                Some(syntax::errors(source, errors, ruby, suppresses))
            }
            Failure::Unsupported(_) => None,
        }
    }

    /// How often the last scan called each cop, by its place in the plan.
    /// Exact, so a gate can compare it from one commit to the next.
    pub(crate) fn calls(&self) -> &[u64] {
        &self.scanner.calls
    }
}

/// Does `work` for every item on `threads` threads, and hands `each` the results
/// in the items' order, as early as it can. Stops when `each` breaks. A panic in `work`
/// costs the item it was for.
pub(crate) fn in_parallel<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(&mut Worker, &T) -> R + Sync,
    mut each: impl FnMut(usize, Result<R, Panic>) -> ControlFlow<()>,
) {
    let next = AtomicUsize::new(0);
    let threads = threads.clamp(1, items.len().max(1));
    // Results can be large, and `each` slower than the threads. It waits for none of them
    // in particular, so a full queue can't block both sides.
    let (send, receive) = mpsc::sync_channel(threads * QUEUED);
    let (next, work) = (&next, &work);
    let run = |send: mpsc::SyncSender<(usize, Result<R, Panic>)>| {
        let mut worker = Worker::default();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else { return };
            let result = guarded(|| work(&mut worker, item));
            if result.is_err() {
                worker = Worker::default();
            }
            if send.send((i, result)).is_err() {
                return;
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let send = send.clone();
            let builder = std::thread::Builder::new().stack_size(STACK);
            let thread = builder.spawn_scoped(scope, move || run(send));
            thread.expect("start a thread");
        }
        drop(send);
        // Owned here, so that leaving early tells the workers to stop.
        let receive = receive;
        let mut waiting: Vec<Option<Result<R, Panic>>> = items.iter().map(|_| None).collect();
        let mut due = 0;
        for (i, result) in &receive {
            waiting[i] = Some(result);
            while let Some(result) = waiting.get_mut(due).and_then(Option::take) {
                if each(due, result).is_break() {
                    return;
                }
                due += 1;
            }
        }
    });
}
