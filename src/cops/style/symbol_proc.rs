//! Adapted from RuboCop's `style/symbol_proc.rb` and its `PatternMatchingHelp` and
//! `CommentsHelp` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::cops::support::allowed_pattern::AllowedPatterns;
use crate::cops::support::range_help::{
    Side, Space, with_surrounding_comma, with_surrounding_space,
};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Value};

const NAME: &str = "Style/SymbolProc";

pub(crate) fn def() -> CopDef {
    CopDef::new(NAME, |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        let active_support = config.all_cops("ActiveSupportExtensionsEnabled");
        Ok(SymbolProc {
            methods: AllowedMethods::new(config),
            patterns: AllowedPatterns::new(config)?,
            allows_arguments: is_on("AllowMethodsWithArguments"),
            allows_comments: is_on("AllowComments"),
            has_active_support: active_support.is_some_and(Value::is_truthy),
        })
    })
}

struct SymbolProc {
    methods: AllowedMethods,
    patterns: AllowedPatterns,
    allows_arguments: bool,
    allows_comments: bool,
    has_active_support: bool,
}

impl Cop for SymbolProc {
    fn interests(&self) -> Interests {
        let interests = Interests::new().kinds(Kind::ANY_BLOCK);
        if self.allows_comments {
            interests.directives()
        } else {
            interests
        }
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(called), Some(call)) = (method_of_parameter(node), node.send_node()) else {
            return;
        };
        let name = call.method_name().unwrap_or_default();
        if self.is_allowed(node, call, name)
            || is_unsafe(call, name)
            || is_in_pattern(node)
            || self.allows_comments && has_comments(node, cx)
        {
            return;
        }
        let (Some(begin), Some(end)) = (node.loc(Part::Begin), node.loc(Part::End)) else {
            return;
        };
        if call.is_lambda_literal() {
            let original = if node.is_single_line() {
                format!("`{}`", node.source())
            } else {
                "a lambda literal with a block".to_owned()
            };
            let message = format!("Use `lambda(&:{called})` instead of {original}.");
            cx.offense_with_fix(node, message, |fixer, _| {
                fixer.replace(node, format!("lambda(&:{called})"));
            });
            return;
        }
        let message = format!("Pass `&:{called}` as an argument to `{name}` instead of a block.");
        cx.offense_with_fix(begin.to(end), message, |fixer, cx| {
            correct(fixer, node, call, called, cx);
        });
    }
}

impl SymbolProc {
    fn is_allowed(&self, block: Node<'_>, call: Node<'_>, name: &str) -> bool {
        let is_proc_new = || {
            call.kind() == Kind::Send
                && name == "new"
                && !call.has_arguments()
                && call.receiver().is_some_and(|on| on.is_global_const("Proc"))
        };
        self.has_active_support && (matches!(name, "lambda" | "proc") || is_proc_new())
            || self.methods.allow(name)
            || self.patterns.allow(name)
            || self.allows_arguments && call.has_arguments()
            // `|a,|` takes the first element.
            || block.args().is_some_and(|args| args.source().contains(','))
    }
}

/// `b` for a block such as `{ |a| a.b }`.
fn method_of_parameter<'a>(block: Node<'a>) -> Option<&'a str> {
    let body = block.body().filter(|body| body.kind() == Kind::Send)?;
    let variable = body.receiver().filter(|on| on.kind() == Kind::Lvar)?;
    if body.has_arguments() {
        return None;
    }
    let is_parameter = match block.kind() {
        Kind::Block => {
            let mut parameters = block.arguments();
            let first = parameters
                .next()
                .filter(|first| first.kind() == Kind::Arg)?;
            parameters.next().is_none() && first.name() == variable.name()
        }
        Kind::Numblock => variable.name() == Some("_1"),
        _ => variable.name() == Some("it"),
    };
    is_parameter.then(|| body.method_name()).flatten()
}

/// A hash yields two values to these, and an array's pass two to compare.
fn is_unsafe(call: Node<'_>, name: &str) -> bool {
    call.receiver()
        .is_some_and(|receiver| match receiver.kind() {
            Kind::Hash => matches!(name, "reject" | "select"),
            Kind::Array => matches!(name, "min" | "max"),
            _ => false,
        })
}

/// `in_pattern?`: a pattern can have `-> { }` but not a call with arguments.
fn is_in_pattern(node: Node<'_>) -> bool {
    use Kind::*;
    let mut child = node;
    for around in node.ancestors() {
        match around.kind() {
            InPattern => return around.pattern().is_some_and(|pattern| pattern.is(child)),
            MatchPattern | MatchPatternP => {
                return around.child(1).is_some_and(|pattern| pattern.is(child));
            }
            ArrayPattern | ArrayPatternWithTail | Begin | ConstPattern | FindPattern
            | HashPattern | MatchAlt | MatchAs | Pair => child = around,
            _ => return false,
        }
    }
    false
}

/// Comments to keep: on a line of the block before its last, unless a directive turns this
/// cop off for some of them. The offense only shows with `--ignore-disable-comments` then.
fn has_comments(block: Node<'_>, cx: &Cx<'_>) -> bool {
    let first = block.first_line();
    let Some(end) = block.loc(Part::End).map(|end| cx.line(end.start)) else {
        return false;
    };
    if !(first..end).any(|line| cx.comment_on_line(line).is_some()) {
        return false;
    }
    let directives = cx.directives();
    let mut disabled = directives
        .disabled_lines()
        .filter(|lines| lines.cop == NAME);
    !disabled.any(|lines| {
        let starts = lines.first.unwrap_or(0);
        let covers = starts <= first && lines.last.is_none_or(|last| last + 1 >= end);
        let is_inside = first <= starts && lines.last.is_some_and(|last| last < end);
        covers || is_inside
    })
}

fn correct<'a>(fixer: &mut Fixer, block: Node<'a>, call: Node<'a>, called: &str, cx: &Cx<'a>) {
    let (Some(begin), Some(end)) = (block.loc(Part::Begin), block.loc(Part::End)) else {
        return;
    };
    let left = Space {
        side: Side::Left,
        ..Space::default()
    };
    if let Some(last) = call.last_argument() {
        let argument = with_surrounding_comma(cx, last, Side::Right);
        let comma = if cx.text(argument).ends_with(',') {
            ""
        } else {
            ","
        };
        fixer.insert_after(argument, format!("{comma} &:{called}"));
        fixer.remove(with_surrounding_space(cx, begin.to(end), left));
    } else {
        // Empty parentheses go as well.
        let parentheses = call.loc(Part::Begin);
        let replaced = parentheses.unwrap_or(begin).to(end);
        let replaced = with_surrounding_space(cx, replaced, left);
        fixer.replace(replaced, format!("(&:{called})"));
    }
}
