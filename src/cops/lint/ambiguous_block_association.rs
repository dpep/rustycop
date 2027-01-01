//! Adapted from RuboCop's `lint/ambiguous_block_association.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/AmbiguousBlockAssociation", |config| {
        Ok(AmbiguousBlockAssociation {
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
        })
    })
}

const BLOCK_METHODS: [&str; 20] = [
    "map",
    "collect",
    "flat_map",
    "collect_concat",
    "select",
    "filter",
    "find_all",
    "reject",
    "find",
    "detect",
    "each",
    "each_with_object",
    "each_with_index",
    "reduce",
    "inject",
    "sort_by",
    "min_by",
    "max_by",
    "group_by",
    "filter_map",
];

struct AmbiguousBlockAssociation {
    methods: AllowedMethods,
    patterns: AllowedPatterns,
}

impl Cop for AmbiguousBlockAssociation {
    // Starting from the block: most calls have none among their arguments.
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if let Some(parent) = node.parent().filter(|parent| parent.kind().is_call())
            && parent.last_argument().is_some_and(|last| last.is(node))
        {
            self.check_argument(node, parent, cx);
        }
        if !node.has_braces() {
            self.check_do_block(node, cx);
        }
    }
}

impl AmbiguousBlockAssociation {
    /// In `some_method a { }`, the block goes to `a`.
    fn check_argument<'a>(&self, block: Node<'a>, call: Node<'a>, cx: &mut Cx<'a>) {
        let Some(inner) = block.send_node().filter(|inner| !inner.has_arguments()) else {
            return;
        };
        if call.is_parenthesized()
            || block.is_lambda()
            || block.is_proc()
            || call.is_assignment()
            || call.is_operator_method()
            || call.is_method("[]")
            || self.allows(block, inner)
        {
            return;
        }
        let message = format!(
            "Parenthesize the param `{}` to make sure that the block will be associated with the \
             `{}` method call.",
            block.source(),
            inner.source()
        );
        cx.offense_with_fix(call, message, |fixer, _| {
            if let (Some(selector), Some(first)) = (call.selector(), call.first_argument()) {
                let space = Span::new(selector.end, first.span().start);
                fixer.remove(space);
                fixer.insert_before(space, "(");
                fixer.insert_after(block, ")");
            }
        });
    }

    /// In `some_method a.map do end`, the block goes to `some_method`.
    fn check_do_block<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some(call) = block.send_node().filter(|call| call.kind() == Kind::Send) else {
            return;
        };
        let Some(last) = call.last_argument().filter(|_| !call.is_parenthesized()) else {
            return;
        };
        let end = call.span().end;
        let needs_block = |node: &Node<'_>| {
            node.kind().is_call()
                && node.span().end == end
                && !node.has_arguments()
                && node
                    .method_name()
                    .is_some_and(|name| BLOCK_METHODS.contains(&name))
        };
        let Some(inner) = last.each_node().find(needs_block) else {
            return;
        };
        if self.allows(inner, inner) {
            return;
        }
        let message = format!(
            "`{}` is called without a block because the `do` block binds to `{}`. Use braces or \
             extract to a variable.",
            inner.method_name().unwrap_or_default(),
            call.method_name().unwrap_or_default()
        );
        cx.offense(inner, message);
    }

    fn allows(&self, called: Node<'_>, call: Node<'_>) -> bool {
        called
            .method_name()
            .is_some_and(|name| self.methods.allow(name))
            || self.patterns.allow(call.source())
    }
}
