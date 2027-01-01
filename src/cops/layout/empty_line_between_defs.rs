use crate::cops::support::lines::{line_start, next_line};
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, Part, Span, Value};
use std::collections::HashSet;

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLineBetweenDefs", |config| {
        let is_on = |option| config.get(option).is_some_and(Value::is_truthy);
        let (min, max) = numbers_of_lines(config);
        let macros = config.get("DefLikeMacros");
        Ok(EmptyLineBetweenDefs {
            methods: is_on("EmptyLineBetweenMethodDefs"),
            classes: is_on("EmptyLineBetweenClassDefs"),
            modules: is_on("EmptyLineBetweenModuleDefs"),
            allows_adjacent_one_liners: is_on("AllowAdjacentOneLineDefs"),
            macros: macros
                .into_iter()
                .flat_map(Value::strings)
                .map(str::to_owned)
                .collect(),
            min,
            max,
        })
    })
}

/// A number, or a list of which the first and the last count.
fn numbers_of_lines(config: &CopConfig) -> (i64, i64) {
    let option = config.get("NumberOfEmptyLines");
    let one = std::slice::from_ref(option.unwrap_or(&Value::Int(1)));
    let numbers = option.and_then(Value::as_list).unwrap_or(one);
    let number = |value: Option<&Value>| value.and_then(Value::as_int).unwrap_or(1);
    (number(numbers.first()), number(numbers.last()))
}

struct EmptyLineBetweenDefs {
    methods: bool,
    classes: bool,
    modules: bool,
    allows_adjacent_one_liners: bool,
    macros: HashSet<String>,
    min: i64,
    max: i64,
}

impl Cop for EmptyLineBetweenDefs {
    fn interests(&self) -> Interests {
        let interests = Interests::new().kinds(&[Kind::Def, Kind::Defs, Kind::Class, Kind::Module]);
        if self.macros.is_empty() {
            return interests;
        }
        let macros: Vec<&str> = self.macros.iter().map(String::as_str).collect();
        interests.sends(&macros).blocks_of(&macros)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(next) = node.right_sibling() else {
            return;
        };
        let is_statement = |parent: Node<'_>| parent.kind() == Kind::Begin;
        if node.parent().is_some_and(is_statement)
            && self.is_definition(node)
            && self.is_definition(next)
        {
            self.check(node, next, cx);
        }
    }
}

impl EmptyLineBetweenDefs {
    fn is_definition(&self, node: Node<'_>) -> bool {
        match node.kind() {
            Kind::Def | Kind::Defs => self.methods,
            Kind::Class => self.classes,
            Kind::Module => self.modules,
            _ if self.macros.is_empty() => false,
            kind if kind == Kind::Send || kind.is_any_block() => {
                let call = node.send_node().unwrap_or(node);
                call.method_name()
                    .is_some_and(|name| self.macros.contains(name))
                    && call.is_macro()
            }
            _ => false,
        }
    }

    fn check<'a>(&self, previous: Node<'a>, node: Node<'a>, cx: &mut Cx<'a>) {
        let end = end_of(previous, cx);
        let between = Span::new(end, node.span().start.max(end));
        if (self.min..=self.max).contains(&1) && is_one_empty_line(cx.text(between)) {
            return;
        }
        let blank = blank_lines_between(between, cx);
        let count = blank.iter().filter(|&&is_blank| is_blank).count() as i64;
        if (self.min..=self.max).contains(&count) || has_several_groups(&blank) {
            return;
        }
        if self.allows_adjacent_one_liners && is_one_liner(previous) && is_one_liner(node) {
            return;
        }
        let message = self.message(node, count);
        cx.offense_with_fix(heading(node), message, |fixer, cx| {
            let start = node.span().start;
            // Without a line break anywhere below, RuboCop fails here too.
            let newline = next_line(cx, end).expect("a line ends after the first definition") - 1;
            let newline = if newline > start { start - 1 } else { newline };
            if count > self.max {
                let extra = (count - self.max) as u32;
                fixer.remove(Span::new(newline, newline + extra));
            } else {
                let missing = "\n".repeat((self.min - count) as usize);
                fixer.insert_after(Span::new(newline, newline + 1), missing);
            }
        });
    }

    fn message(&self, node: Node<'_>, count: i64) -> String {
        let (min, max) = (self.min, self.max);
        let kind = match node.kind() {
            Kind::Def | Kind::Defs => "method",
            kind if kind.is_any_block() => "block",
            kind => kind.name(),
        };
        let expected = if min != max {
            format!("{min}..{max} empty lines")
        } else {
            format!("{max} empty {}", if max == 1 { "line" } else { "lines" })
        };
        format!("Expected {expected} between {kind} definitions; found {count}.")
    }
}

/// The `def name`, `class Name`, or whole macro.
fn heading(node: Node<'_>) -> Span {
    match (node.loc(Part::Keyword), node.loc(Part::Name)) {
        (Some(keyword), Some(name)) => keyword.to(name),
        _ => node.span(),
    }
}

fn is_one_liner(node: Node<'_>) -> bool {
    if node.kind().is_any_block() {
        node.is_single_line_block()
    } else {
        node.is_single_line()
    }
}

/// Past the heredocs whose text comes below the node.
fn end_of(node: Node<'_>, cx: &Cx<'_>) -> u32 {
    let end = node.span().end;
    let last_line = line_start(cx, end);
    // They start on the last line, where most definitions have nothing but `end`.
    if node.children().all(|child| child.span().end < last_line) {
        return end;
    }
    let heredocs = node.descendants().filter(|node| node.is_heredoc());
    let ends = heredocs.filter_map(|heredoc| heredoc.loc(Part::HeredocEnd));
    let last = ends.map(|end| end.end).max().unwrap_or(0);
    last.max(end)
}

/// The usual case.
fn is_one_empty_line(between: &str) -> bool {
    let indentation = between.strip_prefix("\n\n");
    indentation.is_some_and(|spaces| spaces.bytes().all(|byte| byte == b' '))
}

/// Whether each line between the ends of a span is blank.
fn blank_lines_between(at: Span, cx: &Cx<'_>) -> Vec<bool> {
    let mut lines: Vec<&str> = cx.text(at).split('\n').skip(1).collect();
    lines.pop();
    let is_blank = |line: &str| line.chars().all(|c| is_space(c) || c == '\0');
    lines.into_iter().map(is_blank).collect()
}

/// `multiple_blank_lines_groups?`: a blank line comes after one that isn't, such as a
/// comment.
fn has_several_groups(blank: &[bool]) -> bool {
    let last_blank = blank.iter().rposition(|&is_blank| is_blank);
    let first_other = blank.iter().position(|&is_blank| !is_blank);
    matches!((last_blank, first_other), (Some(blank), Some(other)) if blank > other)
}
