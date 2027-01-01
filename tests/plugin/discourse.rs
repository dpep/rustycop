//! A plugin as someone outside this crate would write it. Its cop is ported from
//! rubocop-discourse, which is MIT licensed; see NOTICE.md.

use rustycop::plugin::support::range_help::by_whole_lines;
use rustycop::plugin::support::util::is_space;
use rustycop::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId, Part, Plugin, Span};

pub(crate) const COP: &str = "Discourse/Services/EmptyLinesAroundBlocks";

pub(crate) fn plugin() -> Plugin {
    Plugin {
        name: "rubocop-discourse".into(),
        version: "4.6.0".into(),
        default_yml: include_str!("default.yml").into(),
        cops: vec![CopDef::new(COP, |_| Ok(EmptyLinesAroundBlocks))],
    }
}

/// ```ruby
/// model :my_model
///
/// params do
///   attribute :my_attribute
/// end
///
/// step :another_step
/// ```
struct EmptyLinesAroundBlocks;

#[derive(Default)]
struct File {
    /// A class in it includes `Service::Base`.
    is_service: bool,
    /// Blocks that get an empty line on one side, which may be another's other side.
    corrected: Vec<NodeId>,
}

impl Cop for EmptyLinesAroundBlocks {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Class, Kind::Block])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Class {
            cx.state::<File>().is_service |= includes_service(node);
        } else if cx.state::<File>().is_service && is_step(node) {
            check(node, cx);
        }
    }
}

fn includes_service(class: Node<'_>) -> bool {
    let is_include = |node: Node<'_>| {
        node.kind() == Kind::Send
            && node.is_command("include")
            && node.arguments().count() == 1
            && node.first_argument().is_some_and(|module| {
                module.const_name().as_deref() == Some("Service::Base")
                    && module.source().starts_with("Service")
            })
    };
    class.body().is_some_and(|body| match body.kind() {
        Kind::Begin => body.children().any(is_include),
        _ => is_include(body),
    })
}

/// A block on several lines, with others around it, of a call without arguments.
fn is_step(block: Node<'_>) -> bool {
    let is_bare = |call: Node<'_>| {
        call.kind() == Kind::Send && call.receiver().is_none() && !call.has_arguments()
    };
    block.send_node().is_some_and(is_bare)
        && !block.is_single_line_block()
        && block
            .parent()
            .is_some_and(|parent| parent.kind() == Kind::Begin)
}

fn check<'a>(block: Node<'a>, cx: &mut Cx<'a>) {
    let Some(end) = block.loc(Part::End) else {
        return;
    };
    let (before, after) = (block.left_sibling(), block.right_sibling());
    let has_code = |line: u32| {
        let exists = (1..=cx.source().line_count()).contains(&line);
        exists && !cx.line_text(line).chars().all(is_space)
    };
    let needs_before = before.is_some() && has_code(block.first_line() - 1);
    let needs_after = after.is_some() && has_code(cx.line(end.start) + 1);
    if !needs_before && !needs_after {
        return;
    }
    cx.offense_with_fix(
        block,
        "Add empty lines around a step block.",
        |fixer, cx| {
            let is_corrected = |sibling: Option<Node<'_>>, cx: &mut Cx<'_>| {
                let corrected = &cx.state::<File>().corrected;
                sibling.is_some_and(|sibling| corrected.contains(&sibling.id()))
            };
            if needs_before && !is_corrected(before, cx) {
                cx.state::<File>().corrected.push(block.id());
                let line = Span::new(by_whole_lines(cx, block).start, Span::from(block).end);
                fixer.insert_before(line, "\n");
            }
            if needs_after && !is_corrected(after, cx) {
                cx.state::<File>().corrected.push(block.id());
                fixer.insert_after(end, "\n");
            }
        },
    );
}
