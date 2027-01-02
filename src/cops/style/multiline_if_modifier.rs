//! Adapted from RuboCop's `style/multiline_if_modifier.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span};
use std::ops::RangeInclusive;

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultilineIfModifier", |config| {
        let width = Alignment::new(config).width;
        Ok(MultilineIfModifier { width })
    })
}

struct MultilineIfModifier {
    width: i64,
}

impl Cop for MultilineIfModifier {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::If]).multiline()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if !node.is_modifier_form() {
            return;
        }
        let (Some(body), Some(condition)) = (node.body(), node.condition()) else {
            return;
        };
        if !body.is_multiline() || is_part_of_ignored_node(cx, node) {
            return;
        }
        let keyword = node.keyword().unwrap_or_default();
        let message = format!(
            "Favor a normal {keyword}-statement over a modifier clause in a multiline statement."
        );
        cx.offense_with_fix(node, message, |fixer, cx| {
            let offset = cx.column(node.span().start) as usize;
            let mut lines = vec![format!("{keyword} {}", condition.source())];
            lines.extend(move_heredocs(condition, node, fixer, cx));
            lines.push(self.indented(body, offset, cx));
            lines.extend(move_heredocs(body, node, fixer, cx));
            lines.push(format!("{}end", " ".repeat(offset)));
            fixer.replace(node, lines.join("\n"));
        });
        ignore_node(cx, node);
    }
}

impl MultilineIfModifier {
    /// `indented_body`
    fn indented(&self, body: Node<'_>, offset: usize, cx: &Cx<'_>) -> String {
        let indentation = " ".repeat(offset + self.width.max(0) as usize);
        let code = format!("{}{}", " ".repeat(offset), body.source());
        let verbatim: Vec<_> = body
            .each_node()
            .filter_map(|it| text_lines(it, cx))
            .collect();
        let lines = (body.first_line()..).zip(code.split_inclusive('\n'));
        lines
            .map(|(number, line)| {
                let rest = line.trim_start_matches(is_space);
                // All of it is in ASCII.
                let has_offset = line.len() - rest.len() >= offset;
                if line == "\n" || !has_offset || verbatim.iter().any(|it| it.contains(&number)) {
                    return line.to_owned();
                }
                format!("{indentation}{}", &line[offset..])
            })
            .collect()
    }
}

/// `verbatim_line_range`: the lines of a string that spaces at the start would change.
fn text_lines(node: Node<'_>, cx: &Cx<'_>) -> Option<RangeInclusive<u32>> {
    if !Kind::ANY_STR.contains(&node.kind()) {
        return None;
    }
    if let (Some(body), Some(end)) = (node.loc(Part::HeredocBody), node.loc(Part::HeredocEnd)) {
        let lines = cx.line(body.start)..=cx.line(end.start);
        return (!node.source().starts_with("<<~")).then_some(lines);
    }
    node.loc(Part::Begin).and(node.loc(Part::End))?;
    Some(node.first_line() + 1..=node.last_line())
}

/// Removes the texts of the heredocs in a part of the node that are below it, and returns
/// them.
fn move_heredocs(part: Node<'_>, node: Node<'_>, fixer: &mut Fixer, cx: &Cx<'_>) -> Option<String> {
    let texts = part.each_node().filter_map(|it| {
        let (body, end) = (it.loc(Part::HeredocBody)?, it.loc(Part::HeredocEnd)?);
        (cx.line(body.start) > node.last_line()).then(|| body.join(end))
    });
    let all = texts.reduce(Span::join)?;
    let lines = by_whole_lines_with_newline(cx, all);
    fixer.remove(lines);
    let text = cx.text(lines);
    Some(text.strip_suffix('\n').unwrap_or(text).to_owned())
}
