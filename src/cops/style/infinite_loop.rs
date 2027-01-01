//! Adapted from RuboCop's `style/infinite_loop.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Variable};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/InfiniteLoop", |config| {
        Ok(InfiniteLoop {
            width: Alignment::new(config).width.max(0) as usize,
        })
    })
}

struct InfiniteLoop {
    width: usize,
}

impl Cop for InfiniteLoop {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::While, Kind::Until, Kind::WhilePost, Kind::UntilPost])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(condition) = node.condition() else {
            return;
        };
        let never_ends = match node.kind() {
            Kind::While | Kind::WhilePost => condition.kind().is_truthy_literal(),
            _ => condition.kind().is_falsey_literal(),
        };
        let Some(keyword) = node.loc(Part::Keyword).filter(|_| never_ends) else {
            return;
        };
        let mut variables = cx.scopes().flat_map(|scope| scope.variables());
        if variables.any(|variable| is_hidden_by_block(variable, node.span())) {
            return;
        }
        cx.offense_with_fix(
            keyword,
            "Use `Kernel#loop` for infinite loops.",
            |fixer, cx| {
                self.fix(node, fixer, cx);
            },
        );
    }
}

/// It gets its first value in the loop and is used after it, where it would be unknown if
/// the loop were a block.
fn is_hidden_by_block(variable: Variable<'_>, the_loop: Span) -> bool {
    let assigned = || {
        variable
            .assignments()
            .map(|assignment| assignment.node().span())
    };
    let mut references = variable.references();
    references.any(|reference| reference.node().span().start > the_loop.end)
        && assigned().any(|at| the_loop.contains(at))
        && !assigned().any(|at| at.end < the_loop.start)
}

impl InfiniteLoop {
    fn fix(&self, node: Node<'_>, fixer: &mut Fixer, cx: &Cx<'_>) {
        if matches!(node.kind(), Kind::WhilePost | Kind::UntilPost) {
            let body = node.body();
            let parts = body.and_then(|body| Some((body.loc(Part::Begin)?, body.loc(Part::End)?)));
            if let Some((begin, end)) = parts {
                fixer.replace(begin, "loop do");
                fixer.remove(Span::new(end.end, node.span().end));
            }
        } else if let Some(body) = node.body().filter(|_| node.is_modifier_form()) {
            fixer.replace(node, self.block(node, body, cx));
        } else if let (Some(keyword), Some(condition)) = (node.loc(Part::Keyword), node.condition())
        {
            let end = match node.loc(Part::Begin) {
                Some(begin) if node.has_do() => begin,
                _ => condition.span(),
            };
            fixer.replace(Span::new(keyword.start, end.end), "loop do");
        }
    }

    fn block(&self, node: Node<'_>, body: Node<'_>, cx: &Cx<'_>) -> String {
        let source = body.source();
        if node.is_single_line() {
            return format!("loop {{ {source} }}");
        }
        let line = cx.line_text(body.first_line());
        let indentation = &line[..line.len() - line.trim_start_matches(is_space).len()];
        let inside = " ".repeat(cx.column(node.span().start) as usize + self.width);
        let source = format!("{inside}{}", source.replace('\n', &format!("\n{inside}")));
        format!("loop do\n{indentation}{source}\n{indentation}end")
    }
}
