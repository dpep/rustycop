use crate::cops::support::alignment::Alignment;
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::is_space;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

const ALIGN: &str = "Align the elements of an array literal if they span more than one line.";
const INDENT: &str = "Use one level of indentation for elements following the first line of a \
                      multi-line array.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ArrayAlignment", |config| {
        let styles = [
            ("with_first_element", false),
            ("with_fixed_indentation", true),
        ];
        Ok(ArrayAlignment {
            alignment: Alignment::new(config),
            is_fixed: EnforcedStyle::new(config, &styles)?.chosen(),
        })
    })
}

struct ArrayAlignment {
    alignment: Alignment,
    /// One level from the line the array starts on.
    is_fixed: bool,
}

impl Cop for ArrayAlignment {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Array])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let parent = node.parent();
        let has_several = node.children().nth(1).is_some();
        if !has_several || parent.is_some_and(|parent| parent.kind() == Kind::Masgn) {
            return;
        }
        if !self.is_fixed {
            return self.alignment.check(node.children(), None, ALIGN, cx);
        }
        let start = if node.is_bracketed() {
            Some(node)
        } else {
            parent
        };
        let line = cx.line_text(start.unwrap_or(node).first_line());
        let indentation = line.chars().take_while(|&c| is_space(c)).count() as i64;
        let column = indentation + self.alignment.width;
        self.alignment
            .check(node.children(), Some(column), INDENT, cx);
    }
}
