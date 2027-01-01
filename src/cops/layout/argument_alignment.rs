use crate::cops::support::alignment::{Alignment, aligns_separators};
use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::lines::line_indentation;
use crate::cops::support::util::begins_its_line;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

const ALIGN: &str = "Align the arguments of a method call if they span more than one line.";
const INDENT: &str = "Use one level of indentation for arguments following the first line of a \
                      multi-line method call.";

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/ArgumentAlignment", |config| {
        let styles = [
            ("with_first_argument", false),
            ("with_fixed_indentation", true),
        ];
        Ok(ArgumentAlignment {
            alignment: Alignment::new(config),
            is_fixed: EnforcedStyle::new(config, &styles)?.chosen(),
            separators_are_aligned: aligns_separators(config),
        })
    })
}

struct ArgumentAlignment {
    alignment: Alignment,
    /// One level from the line with the method's name.
    is_fixed: bool,
    /// `Layout/HashAlignment` moves the pairs of a hash instead.
    separators_are_aligned: bool,
}

impl Cop for ArgumentAlignment {
    fn interests(&self) -> Interests {
        Interests::new().multiline().every_call()
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut arguments = node.arguments();
        let Some(first) = arguments.next() else {
            return;
        };
        let has_several =
            !arguments.is_empty() || first.kind() == Kind::Hash && first.pairs().nth(1).is_some();
        if !has_several || node.is_method("[]=") || is_binary_operator_call(node) {
            return;
        }
        if self.is_fixed {
            return self.check_fixed(node, cx);
        }
        if self.separators_are_aligned {
            return;
        }
        if is_unbraced_hash(first) {
            self.alignment.check(first.pairs(), None, ALIGN, cx);
        } else {
            self.alignment.check(node.arguments(), None, ALIGN, cx);
        }
    }
}

impl ArgumentAlignment {
    fn check_fixed<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let mut items: Vec<Node<'a>> = node.arguments().collect();
        if let Some(hash) = items.pop_if(|last| is_unbraced_hash(*last))
            && !self.separators_are_aligned
        {
            items.extend(hash.pairs());
        }
        if !items.iter().any(|&item| begins_its_line(cx, item)) {
            return;
        }
        // `a.(1)` has no name.
        let Some(method) = node.loc(Part::Selector).or(node.loc(Part::Begin)) else {
            return;
        };
        let indentation = line_indentation(cx, cx.line(method.start));
        let column = indentation + self.alignment.width;
        self.alignment.check(items, Some(column), INDENT, cx);
    }
}

fn is_unbraced_hash(node: Node<'_>) -> bool {
    node.kind() == Kind::Hash && !node.has_braces()
}

fn is_binary_operator_call(node: Node<'_>) -> bool {
    node.is_binary_operation() && !node.is_method("[]") && node.loc(Part::Dot).is_none()
}
