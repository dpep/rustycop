//! Adapted from rubocop-performance's `performance/string_bytesize.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const MESSAGE: &str = "Use `String#bytesize` instead of calculating the size of the bytes array.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/StringBytesize", |_| Ok(StringBytesize))
}

struct StringBytesize;

impl Cop for StringBytesize {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["size", "length", "count"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_bytes = |it: &Node<'_>| {
            it.kind().is_call()
                && it.is_method("bytes")
                && it.receiver().is_some_and(|it| it.kind() != Kind::Int)
                && !it.has_arguments()
        };
        let Some(bytes) = node.receiver().filter(is_bytes) else {
            return;
        };
        if let Some(at) = from_selector(bytes, node).filter(|_| !node.has_arguments()) {
            cx.offense_with_fix(at, MESSAGE, |fixer, _| fixer.replace(at, "bytesize"));
        }
    }
}
