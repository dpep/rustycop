//! What has to be in a file for RuboCop to call a cop there at all. Ruby says
//! so for each cop, whether we can read it or not, as RuboCop's commissioner
//! goes by the same: the cop's callbacks, and its `RESTRICT_ON_SEND`.

use super::facts::Facts;
use crate::engine::{Failure, in_parallel};
use crate::tree::{Ast, Kind};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::ControlFlow;

#[derive(Debug)]
pub(super) struct Triggers<'f> {
    /// By cop. One that isn't here may be called for any file that parses.
    by_cop: BTreeMap<String, Trigger>,
    /// Cops that are not called for a file that doesn't.
    need_syntax: &'f BTreeSet<String>,
}

#[derive(Debug)]
struct Trigger {
    kinds: Vec<Kind>,
    /// For calls, unless any will do.
    names: Vec<String>,
}

/// A file to look into.
pub(super) struct Candidate<'f> {
    pub(super) path: &'f str,
    pub(super) bytes: Vec<u8>,
    pub(super) ruby: (u8, u8),
    pub(super) cops: &'f [String],
}

/// What a file has.
struct Present {
    kinds: Vec<bool>,
    calls: HashSet<String>,
}

impl<'f> Triggers<'f> {
    pub(super) fn new(facts: &'f Facts) -> Self {
        let trigger = |(cop, callbacks, names): (String, Vec<String>, Vec<String>)| {
            let kind = |callback: &String| {
                let node = callback.strip_prefix("on_");
                Kind::from_name(node.or(callback.strip_prefix("after_"))?)
            };
            // Others, as `on_new_investigation`, don't depend on nodes.
            let kinds = callbacks.iter().map(kind).collect::<Option<_>>()?;
            Some((cop, Trigger { kinds, names }))
        };
        Self {
            by_cop: facts.callbacks().filter_map(trigger).collect(),
            need_syntax: &facts.need_syntax,
        }
    }

    /// For each file, those of its cops that RuboCop wouldn't call.
    pub(super) fn idle(&self, files: &[Candidate<'_>]) -> Vec<Vec<String>> {
        let mut all = Vec::with_capacity(files.len());
        in_parallel(
            files,
            std::thread::available_parallelism().map_or(1, usize::from),
            |file| file.bytes.len() as u64,
            |worker, file| {
                let Candidate {
                    path,
                    bytes,
                    ruby,
                    cops,
                } = file;
                if cops.is_empty() {
                    return Vec::new();
                }
                match worker.parse(path, bytes.clone(), *ruby, false) {
                    Ok(_) => {}
                    Err(Failure::Syntax(_)) => {
                        let idle = cops.iter().filter(|cop| self.need_syntax.contains(*cop));
                        return idle.cloned().collect();
                    }
                    Err(_) => return Vec::new(),
                }
                let present = Present::new(worker.ast());
                let idle = cops.iter().filter(|cop| {
                    let trigger = self.by_cop.get(*cop);
                    trigger.is_some_and(|trigger| !trigger.fires(&present))
                });
                idle.cloned().collect()
            },
            |_, idle| {
                all.push(idle);
                ControlFlow::Continue(())
            },
        );
        all
    }
}

impl Trigger {
    fn fires(&self, file: &Present) -> bool {
        self.kinds.iter().any(|kind| match kind.is_call() {
            true if !self.names.is_empty() => {
                self.names.iter().any(|name| file.calls.contains(name))
            }
            _ => file.kinds[*kind as usize],
        })
    }
}

impl Present {
    fn new(ast: &Ast) -> Self {
        let mut present = Self {
            kinds: vec![false; Kind::ALL.len()],
            calls: HashSet::new(),
        };
        for node in ast.root().into_iter().flat_map(|root| root.each_node()) {
            present.kinds[node.kind() as usize] = true;
            if let Some(name) = node.method_name().filter(|_| node.kind().is_call())
                && !present.calls.contains(name)
            {
                present.calls.insert(name.into());
            }
        }
        present
    }
}
