//! Adapted from RuboCop's `style/multiline_memoization.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineMemoization", |config| {
        let styles = [("keyword", true), ("braces", false)];
        Ok(MultilineMemoization {
            alignment: Alignment::new(config),
            with_keywords: EnforcedStyle::new(config, &styles)?,
        })
    })
}

struct MultilineMemoization {
    alignment: Alignment,
    with_keywords: EnforcedStyle<bool>,
}

impl Cop for MultilineMemoization {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::OrAsgn]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(value) = node.rhs().filter(|value| value.is_multiline()) else {
            return;
        };
        let wants_keywords = self.with_keywords.chosen();
        let is_bad = match value.kind() {
            Kind::Begin => wants_keywords,
            Kind::Kwbegin => {
                let mut parts = value.children();
                !wants_keywords && !parts.any(|it| it.is_any(&[Kind::Rescue, Kind::Ensure]))
            }
            _ => false,
        };
        let (Some(begin), Some(end)) = (value.loc(Part::Begin), value.loc(Part::End)) else {
            return;
        };
        if !is_bad {
            return;
        }
        let message = match wants_keywords {
            true => "Wrap multiline memoization blocks in `begin` and `end`.",
            false => "Wrap multiline memoization blocks in `(` and `)`.",
        };
        cx.offense_with_fix(node, message, |fixer, cx| {
            if !wants_keywords {
                fixer.replace(begin, "(");
                fixer.replace(end, ")");
                return;
            }
            let column = cx.column(value.span().start) as usize;
            if cx.source().text()[begin.end as usize..].starts_with('\n') {
                fixer.replace(begin, "begin");
            } else {
                fixer.replace(
                    begin,
                    format!("begin\n{}", self.alignment.indentation(value, cx)),
                );
            }
            let is_alone = |c| is_space(c) || c == ')';
            if cx.line_text(cx.line(end.start)).chars().all(is_alone) {
                fixer.replace(end, "end");
            } else {
                fixer.replace(end, format!("\n{}end", " ".repeat(column)));
            }
        });
    }
}
