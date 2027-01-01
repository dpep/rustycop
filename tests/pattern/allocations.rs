//! A pattern that doesn't match costs no allocation, since most don't.

use super::harness::with_nodes;
use rustycop::dev::Ast;
use rustycop::plugin::{Arg, Node, Pattern};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local!(static ALLOCATIONS: Cell<u32> = const { Cell::new(0) });

// SAFETY: defers to the system's allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        // SAFETY: as the caller promised.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as the caller promised.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn a_failed_match_allocates_nothing() {
    let texts = [
        "(send $_ :nope $...)",
        "(send $_receiver {:a :b} $... $_receiver)",
        "(send _ %name <(int $_) $str ...> nil)",
        "(hash (pair (sym $_) $int)+ str)",
        "{(send nil? $_x _x) | `(send (lvar $_) :none)}",
        "[$send !^begin (_ _ $/^nope$/ ...)]",
    ];
    let patterns = texts.map(|text| Pattern::parse(text).unwrap());
    let mut ast = Ast::default();
    let text = "foo(1, 'a', b: 1, c: 2)\nx = 1\nbar { |y| y.foo(y, [1, 2]) }";
    with_nodes(&mut ast, text, |nodes, _| {
        let before = ALLOCATIONS.get();
        for pattern in &patterns {
            let supplied = [("name", Arg::Name("foo"))];
            let bound = pattern.with(&supplied);
            let any = nodes.iter().any(|node: &Node| bound.matches(*node));
            assert!(!any, "{pattern:?} matches");
        }
        assert_eq!(ALLOCATIONS.get() - before, 0);
    });
}
