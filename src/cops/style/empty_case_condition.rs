//! Adapted from RuboCop's `style/empty_case_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EmptyCaseCondition", |_config| Ok(EmptyCaseCondition))
}

struct EmptyCaseCondition;

impl Cop for EmptyCaseCondition {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Case])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        let others = [Return, Break, Next, Send, Csend, Yield, Super];
        if node.condition().is_some() || node.parent().is_some_and(|it| it.is_any(&others)) {
            return;
        }
        let bodies = node.when_branches().filter_map(Node::body);
        let mut bodies = bodies.chain(node.else_branch());
        let Some(keyword) = node.loc(Part::Keyword) else {
            return;
        };
        if bodies.any(|body| body.each_node().any(|it| it.kind() == Return)) {
            return;
        }
        let message = "Do not use empty `case` condition, instead use an `if` expression.";
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            correct(fixer, node, keyword, cx)
        });
    }
}

fn correct<'a>(fixer: &mut Fixer, node: Node<'a>, keyword: Span, cx: &Cx<'a>) {
    let whens: Vec<(Node<'a>, Span)> = node
        .when_branches()
        .filter_map(|when| Some((when, when.loc(Part::Keyword)?)))
        .collect();
    let Some(&(_, first)) = whens.first() else {
        return;
    };
    let at = keyword.to(first);
    fixer.replace(at, "if");
    let column = cx.column(at.start);
    let indent = " ".repeat(column as usize);
    let lines = cx.line(at.start)..cx.line(at.end);
    let comments = lines.filter_map(|line| cx.comment_on_line(line));
    let comments: Vec<String> = comments
        .map(|comment| format!("{indent}{}\n", cx.text(*comment)))
        .collect();
    let line = cx.source().line_span(cx.line(at.start)).start;
    fixer.insert_before(Span::new(line, at.end), comments.concat());
    for (_, keyword) in &whens[1..] {
        fixer.replace(*keyword, "elsif");
    }
    for (when, _) in whens {
        let conditions: Vec<Node<'a>> = when.conditions().collect();
        let (Some(first), Some(last)) = (conditions.first(), conditions.last()) else {
            continue;
        };
        let then = when.loc(Part::Begin).filter(|_| when.has_then());
        if let Some(then) = then.filter(|_| node.parent().is_some()) {
            fixer.replace(Span::new(last.span().end, then.end), "\n");
        }
        if conditions.len() > 1 {
            let sources: Vec<String> = conditions.iter().map(|it| as_operand(*it)).collect();
            fixer.replace(first.span().to(last.span()), sources.join(" || "));
        }
    }
}

fn as_operand(condition: Node<'_>) -> String {
    use Kind::*;
    let source = condition.source();
    match condition.is_assignment() || condition.is_any(&[If, And, Or, Irange, Erange]) {
        true => format!("({source})"),
        false => source.to_owned(),
    }
}
