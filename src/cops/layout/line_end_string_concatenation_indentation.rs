//! Adapted from RuboCop's `layout/line_end_string_concatenation_indentation.rb` (MIT,
//! Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const ALIGN: &str = "Align parts of a string concatenated with backslash.";
const INDENT: &str = "Indent the first part of a string concatenated with backslash.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/LineEndStringConcatenationIndentation", |config| {
        let styles = [("aligned", true), ("indented", false)];
        Ok(LineEndStringConcatenationIndentation {
            aligns: EnforcedStyle::new(config, &styles)?.chosen(),
            alignment: Alignment::new(config),
        })
    })
}

struct LineEndStringConcatenationIndentation {
    aligns: bool,
    alignment: Alignment,
}

impl Cop for LineEndStringConcatenationIndentation {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Dstr]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_part =
            |part: Node<'_>| part.is_any(&[Kind::Str, Kind::Dstr]) && !part.source().contains('\n');
        let parts: Vec<Node<'a>> = node.children().collect();
        if parts.len() < 2 || !parts.iter().copied().all(is_part) {
            return;
        }
        let column = |part: Node<'_>| i64::from(cx.column(part.span().start));
        let columns: Vec<i64> = parts.iter().copied().map(column).collect();
        if self.aligns && !is_always_indented(node) {
            self.check_aligned(&parts, &columns, 1, columns[0], cx);
            return;
        }
        let indented = base_column(node, cx) + self.alignment.width;
        if columns[1] != indented {
            cx.offense_with_fix(parts[1], INDENT, |fixer, cx| {
                self.alignment
                    .shift(fixer, parts[1], indented - columns[1], cx);
            });
        }
        self.check_aligned(&parts, &columns, 2, indented, cx);
    }
}

impl LineEndStringConcatenationIndentation {
    fn check_aligned<'a>(
        &self,
        parts: &[Node<'a>],
        columns: &[i64],
        from: usize,
        target: i64,
        cx: &mut Cx<'a>,
    ) {
        let mut base = columns[from - 1];
        let mut start = from;
        for run in columns[from..].chunk_by(|a, b| a == b) {
            let parts = &parts[start..start + run.len()];
            start += run.len();
            let column = run[0];
            if column != base && column != target {
                cx.offense_with_fix(parts[0], ALIGN, |fixer, cx| {
                    for part in parts {
                        self.alignment.shift(fixer, *part, target - column, cx);
                    }
                });
            }
            base = column;
        }
    }
}

fn is_always_indented(node: Node<'_>) -> bool {
    use Kind::*;
    node.parent()
        .is_none_or(|parent| parent.is_any(&[Block, Begin, Def, Defs, If]))
}

fn base_column(node: Node<'_>, cx: &Cx<'_>) -> i64 {
    if let Some(pair) = node.parent().filter(|parent| parent.kind() == Kind::Pair) {
        return cx.column(pair.span().start).into();
    }
    let line = cx.text(cx.source().line_span(node.first_line()));
    line.chars().take_while(|&c| is_space(c)).count() as i64
}
