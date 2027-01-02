//! Adapted from rubocop-performance's `performance/concurrent_monotonic_time.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/ConcurrentMonotonicTime", |_| {
        Ok(ConcurrentMonotonicTime)
    })
}

struct ConcurrentMonotonicTime;

impl Cop for ConcurrentMonotonicTime {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["monotonic_time"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node
            .receiver()
            .is_some_and(|it| it.is_global_const("Concurrent"))
        {
            return;
        }
        let mut prefer = "Process.clock_gettime(Process::CLOCK_MONOTONIC".to_owned();
        if let Some(unit) = node.first_argument() {
            prefer.extend([", ", unit.source()]);
        }
        prefer.push(')');
        let message = format!("Use `{prefer}` instead of `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, _| fixer.replace(node, prefer));
    }
}
