use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::util::{has_call_on_one_line, is_space};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/DotPosition", |config| {
        let styles = [("leading", true), ("trailing", false)];
        Ok(DotPosition {
            leading: EnforcedStyle::new(config, &styles)?,
        })
    })
}

struct DotPosition {
    leading: EnforcedStyle<bool>,
}

impl Cop for DotPosition {
    fn interests(&self) -> Interests {
        Interests::new().multiline().every_call()
    }

    fn on_node<'a>(&self, call: Node<'a>, cx: &mut Cx<'a>) {
        let Some((receiver, dot, name)) = parts(call) else {
            return;
        };
        if self.is_right(receiver, dot, name, cx) {
            return self.leading.correct_style_detected(cx);
        }
        self.leading.opposite_style_detected(cx);
        let leading = self.leading.chosen();
        let place = if leading {
            "next line, together with the method name"
        } else {
            "previous line, together with the method call receiver"
        };
        let text = cx.text(dot);
        cx.offense_with_fix(
            dot,
            format!("Place the {text} on the {place}."),
            |fixer, cx| {
                let alone = cx.line_text(cx.line(dot.start)).trim_matches(is_space) == ".";
                let removed = match alone {
                    true => by_whole_lines_with_newline(cx, dot),
                    false => dot,
                };
                // One edit, so that another that covers the dot can't leave it behind.
                if leading {
                    let gap = Span::new(removed.end, name.start);
                    fixer.replace(removed.join(gap), format!("{}{text}", cx.text(gap)));
                } else {
                    let gap = Span::new(receiver.span().end, removed.start);
                    fixer.replace(gap.join(removed), format!("{text}{}", cx.text(gap)));
                }
            },
        );
    }

    fn on_end<'a>(&self, cx: &mut Cx<'a>) {
        if has_call_on_one_line(cx, |call| parts(call).is_some()) {
            self.leading.correct_style_detected(cx);
        }
    }
}

/// The receiver, the dot and the name, or what stands for it: `a.()` has none.
fn parts(call: Node<'_>) -> Option<(Node<'_>, Span, Span)> {
    let (dot, receiver) = (call.loc(Part::Dot)?, call.receiver()?);
    let name = call.loc(Part::Selector).or(call.loc(Part::Begin))?;
    (!call.is_double_colon()).then_some((receiver, dot, name))
}

impl DotPosition {
    /// `proper_dot_position?`
    fn is_right(&self, receiver: Node<'_>, dot: Span, name: Span, cx: &Cx<'_>) -> bool {
        let has_newline = |from: u32, to: u32| {
            let between = cx
                .source()
                .text()
                .as_bytes()
                .get(from as usize..to as usize);
            between.is_some_and(|between| between.contains(&b'\n'))
        };
        if !has_newline(receiver.span().end, name.start) {
            return true;
        }
        // A fix would move the dot past a comment or an empty line.
        let before = last_heredoc_line(receiver, cx).unwrap_or_else(|| receiver.last_line());
        let name_line = cx.line(name.start);
        let dot_line = cx.line(dot.start);
        name_line > before.max(dot_line) + 1 || (dot_line == name_line) == self.leading.chosen()
    }
}

/// A heredoc that the receiver is, or is given, ends below the dot.
fn last_heredoc_line(receiver: Node<'_>, cx: &Cx<'_>) -> Option<u32> {
    let end = |node: Node<'_>| {
        let end = node.loc(Part::HeredocEnd)?;
        Some(cx.line(end.start))
    };
    match receiver.kind() {
        Kind::Send | Kind::Csend => receiver.arguments().filter_map(end).max(),
        _ => end(receiver),
    }
}
