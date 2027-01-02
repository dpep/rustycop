//! Adapted from RuboCop's `gemspec/deprecated_attribute_assignment.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::range_help::by_whole_lines_with_newline;
use crate::cops::support::util::sent_to;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Gemspec/DeprecatedAttributeAssignment", |_| {
        Ok(DeprecatedAttributeAssignment)
    })
}

struct DeprecatedAttributeAssignment;

impl Cop for DeprecatedAttributeAssignment {
    fn interests(&self) -> Interests {
        Interests::new().consts(&["Specification"])
    }

    fn on_node<'a>(&self, class: Node<'a>, cx: &mut Cx<'a>) {
        let Some(block) = specification(class) else {
            return;
        };
        let Some(parameter) = block.first_argument() else {
            return cx.hand_over("a gem specification without a parameter");
        };
        let mut nodes = block.descendants();
        let assignment =
            nodes.find_map(|it| Some((it, deprecated_attribute(it, parameter.source())?)));
        let Some((assignment, attribute)) = assignment else {
            return;
        };
        let message = format!("Do not set `{attribute}` in gemspec.");
        cx.offense_with_fix(assignment, message, |fixer, cx| {
            fixer.remove(by_whole_lines_with_newline(cx, assignment));
        });
    }
}

/// `gem_specification`: the block of a `Gem::Specification.new`
fn specification(class: Node<'_>) -> Option<Node<'_>> {
    let is_gems = class
        .namespace()
        .is_some_and(|it| it.is_global_const("Gem"));
    let call = sent_to(class).filter(|it| is_gems && it.is_method("new") && !it.has_arguments())?;
    call.block_node().filter(|it| it.kind() == Kind::Block)
}

/// The attribute in `spec.date = value`, or in `spec.test_files += value`
fn deprecated_attribute(node: Node<'_>, parameter: &str) -> Option<&'static str> {
    let is_addition = node.kind() == Kind::OpAsgn;
    let call = if is_addition { node.lhs()? } else { node };
    let name = call.method_name().filter(|_| call.kind() == Kind::Send)?;
    let attribute = match name {
        "test_files" if is_addition => "test_files",
        "test_files=" if !is_addition => "test_files",
        "date=" => "date",
        "specification_version=" => "specification_version",
        "rubygems_version=" => "rubygems_version",
        _ => return None,
    };
    let receiver = call.receiver()?;
    (receiver.source() == parameter).then_some(attribute)
}
