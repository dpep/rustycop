//! Adapted from RuboCop's `layout/case_indentation.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::{begins_its_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/CaseIndentation", |config| {
        let styles = [("case", Base::Case), ("end", Base::End)];
        Ok(CaseIndentation {
            base: EnforcedStyle::new(config, &styles)?,
            indents: config.is_on("IndentOneStep"),
            alignment: Alignment::new(config),
        })
    })
}

struct CaseIndentation {
    base: EnforcedStyle<Base>,
    /// `IndentOneStep`
    indents: bool,
    alignment: Alignment,
}

#[derive(Clone, Copy, PartialEq)]
enum Base {
    Case,
    End,
}

impl Base {
    fn of(self, case: Node<'_>) -> Option<Span> {
        case.loc(match self {
            Base::Case => Part::Keyword,
            Base::End => Part::End,
        })
    }
}

impl Cop for CaseIndentation {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Case, Kind::CaseMatch])
            .multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if self.base.chosen() == Base::End && ends_with_last_branch(node, cx) {
            return;
        }
        let word = match node.kind() {
            Kind::Case => "when",
            _ => "in",
        };
        let is_branch = |it: &Node<'_>| it.is_any(&[Kind::When, Kind::InPattern]);
        for keyword in node
            .children()
            .filter(is_branch)
            .filter_map(|it| it.loc(Part::Keyword))
        {
            self.check(node, keyword, word, cx);
        }
    }
}

impl CaseIndentation {
    fn check<'a>(&self, case: Node<'a>, keyword: Span, word: &str, cx: &mut Cx<'a>) {
        let Some(base) = self.base.chosen().of(case) else {
            return;
        };
        let column = cx.column(keyword.start);
        let step = match self.indents {
            false => 0,
            true if self.alignment.uses_tabs => 1,
            true => self.alignment.width,
        };
        let wanted = i64::from(cx.column(base.start)) + step;
        if i64::from(column) == wanted {
            return self.base.correct_style_detected(cx);
        }
        let (name, other) = match self.base.chosen() {
            Base::Case => ("case", Base::End),
            Base::End => ("end", Base::Case),
        };
        let depth = if self.indents {
            "one step more than"
        } else {
            "as deep as"
        };
        let message = format!("Indent `{word}` {depth} `{name}`.");
        cx.offense_with_fix(keyword, message, |fixer, cx| {
            let fits_other = other
                .of(case)
                .is_some_and(|other| cx.column(other.start) == column);
            if fits_other {
                self.base.opposite_style_detected(cx);
            } else {
                cx.no_acceptable_style();
            }
            let line_start = |at: Span| cx.source().line_span(cx.line(at.start)).start;
            let before = Span::new(line_start(keyword), keyword.start);
            if !cx.text(before).trim_start_matches(is_space).is_empty() {
                return;
            }
            if !self.alignment.uses_tabs {
                fixer.replace(before, " ".repeat(wanted.max(0) as usize));
            } else if begins_its_line(cx, base) {
                let indentation = cx.text(Span::new(line_start(base), base.start));
                fixer.replace(
                    before,
                    format!("{indentation}{}", "\t".repeat(step as usize)),
                );
            }
        });
    }
}

/// `end_and_last_conditional_same_line?`
fn ends_with_last_branch(case: Node<'_>, cx: &Cx<'_>) -> bool {
    let last = case.loc(Part::Else).or_else(|| {
        let branch = case.children().last()?;
        branch.loc(Part::Begin)
    });
    let line = |at: Span| cx.line(at.start);
    last.is_some_and(|last| case.loc(Part::End).map(line) == Some(line(last)))
}
