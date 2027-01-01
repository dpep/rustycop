use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/IndentationStyle", |config| {
        let styles = [("spaces", false), ("tabs", true)];
        Ok(IndentationStyle {
            wants_tabs: EnforcedStyle::new(config, &styles)?.chosen(),
            width: Alignment::new(config).width.max(0) as usize,
        })
    })
}

struct IndentationStyle {
    wants_tabs: bool,
    /// Of a level, in spaces.
    width: usize,
}

impl Cop for IndentationStyle {
    fn interests(&self) -> Interests {
        Interests::new()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let source = cx.source();
        if !self.wants_tabs && memchr::memchr(b'\t', source.text().as_bytes()).is_none() {
            return;
        }
        let mut literals = None;
        let mut start = 0;
        for line in source.lines() {
            let found = self.wrong_indentation(line);
            let at = Span::new(start, start + found as u32);
            start += line.len() as u32 + 1;
            if found == 0 {
                continue;
            }
            let literals = literals.get_or_insert_with(|| literal_texts(cx));
            if literals.iter().any(|literal| literal.contains(at)) {
                continue;
            }
            let message = if self.wants_tabs {
                "Space detected in indentation."
            } else {
                "Tab detected in indentation."
            };
            cx.offense_with_fix(at, message, |fixer, cx| {
                fixer.replace(
                    at,
                    if self.wants_tabs {
                        "\t".repeat(at.len() as usize / self.width)
                    } else {
                        cx.text(at).replace('\t', &" ".repeat(self.width))
                    },
                );
            });
        }
    }
}

impl IndentationStyle {
    /// Its length: the spaces at the start, or everything up to the last tab.
    fn wrong_indentation(&self, line: &str) -> usize {
        if self.wants_tabs {
            return line.len() - line.trim_start_matches(' ').len();
        }
        let indentation = line.len() - line.trim_start_matches(is_space).len();
        line[..indentation].rfind('\t').map_or(0, |last| last + 1)
    }
}

/// Where whitespace is part of a string.
fn literal_texts(cx: &Cx<'_>) -> Vec<Span> {
    let nodes = cx.root().into_iter().flat_map(Node::each_node);
    let strings = nodes.filter(|node| node.is_any(Kind::ANY_STR));
    let text = |node: Node<'_>| match node.loc(Part::HeredocBody) {
        Some(body) => Some(body.to(node.loc(Part::HeredocEnd)?.at_start())),
        None => node.loc(Part::Begin).map(|_| node.span()),
    };
    strings.filter_map(text).collect()
}
