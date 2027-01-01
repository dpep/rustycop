//! Adapted from RuboCop's `layout/multiline_block_layout.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::line_length_help::max_line_length;
use crate::cops::support::range_help::{Side, Space, with_surrounding_space};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};

const ARGUMENTS: [Kind; 9] = [
    Kind::Arg,
    Kind::Optarg,
    Kind::Restarg,
    Kind::Kwarg,
    Kind::Kwoptarg,
    Kind::Kwrestarg,
    Kind::Blockarg,
    Kind::ForwardArg,
    Kind::Shadowarg,
];

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/MultilineBlockLayout", |config| {
        let max_length = max_line_length(config)?;
        Ok(MultilineBlockLayout { max_length })
    })
}

struct MultilineBlockLayout {
    max_length: Option<i64>,
}

impl Cop for MultilineBlockLayout {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_BLOCK).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(begin) = node.loc(Part::Begin) else {
            return;
        };
        let below = node.args().filter(|args| {
            args.first_child().is_some() && cx.line(begin.start) != args.last_line()
        });
        let beside = node.body().filter(|body| is_on_line_of(begin, *body, cx));
        if below.is_none() && beside.is_none() || node.is_single_line() {
            return;
        }
        if below.is_some_and(|args| args.span().end < begin.end) {
            cx.hand_over("RuboCop's correction fails on these parameters");
            return;
        }
        if let Some(args) = below.filter(|args| !self.needs_line_break(node, *args, cx)) {
            let message = "Block argument expression is not on the same line as the block start.";
            cx.offense_with_fix(args, message, |fixer, cx| {
                correct(fixer, node, begin, below, cx);
            });
        }
        if let Some(body) = beside {
            let message = "Block body expression is on the same line as the block start.";
            cx.offense_with_fix(body, message, |fixer, cx| {
                correct(fixer, node, begin, below, cx);
            });
        }
    }
}

impl MultilineBlockLayout {
    /// `line_break_necessary_in_args?`
    fn needs_line_break(&self, node: Node<'_>, args: Node<'_>, cx: &Cx<'_>) -> bool {
        let first_line = node.source().split('\n').next().unwrap_or_default();
        let space_and_pipes = if first_line.ends_with('|') { 1 } else { 3 };
        let column = cx.column(node.span().start) as usize;
        let length = column
            + space_and_pipes
            + first_line.chars().count()
            + parameters(args, args).chars().count();
        self.max_length.is_some_and(|max| length as i64 > max)
    }
}

fn is_on_line_of(before: Span, node: Node<'_>, cx: &Cx<'_>) -> bool {
    let between = Span::new(before.end, node.span().start);
    !cx.text(between).contains('\n')
}

/// `below`: the parameters, if they aren't on the line of the block's start.
fn correct<'a>(
    fixer: &mut Fixer,
    node: Node<'a>,
    begin: Span,
    below: Option<Node<'a>>,
    cx: &Cx<'a>,
) {
    let mut before_body = begin;
    if let Some(args) = below {
        let space = Space {
            side: Side::Right,
            newlines: false,
            ..Space::default()
        };
        let end = with_surrounding_space(cx, args, space).end;
        let text = format!(" |{}|", parameters(args, args));
        fixer.replace(Span::new(begin.end, end), text);
        before_body = args.span().at_end();
    }
    let Some(body) = node
        .body()
        .filter(|body| is_on_line_of(before_body, *body, cx))
    else {
        return;
    };
    let first = match body.kind() {
        Kind::Begin if !body.source().starts_with('(') => body.first_child(),
        _ => Some(body),
    };
    if let Some(first) = first {
        let indent = " ".repeat(cx.column(node.span().start) as usize);
        fixer.insert_before(first, format!("\n  {indent}"));
    }
}

/// `block_arg_string`. `some` can be a part of `args` in parentheses.
fn parameters(args: Node<'_>, some: Node<'_>) -> String {
    let sources = some.children().map(|parameter| match parameter.kind() {
        Kind::Mlhs => format!("({})", parameters(args, parameter)),
        _ => parameter.source().to_owned(),
    });
    let mut text = sources.collect::<Vec<_>>().join(", ");
    let is_one = args
        .descendants()
        .filter(|it| it.is_any(&ARGUMENTS))
        .count()
        == 1;
    if is_one && args.source().contains(',') {
        text.push(',');
    }
    text
}
