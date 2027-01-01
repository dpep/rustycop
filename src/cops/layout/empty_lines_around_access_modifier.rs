use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::lines::character_at;
use crate::cops::support::range_help::by_whole_lines;
use crate::cops::support::source_lines::{code_line, is_blank, looks_like_comment};
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, NodeId, Part, Slot, Value};

const AROUND_BODY: &str = "Layout/EmptyLinesAroundBlockBody";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Around,
    OnlyBefore,
}

pub(crate) fn def() -> CopDef {
    CopDef::new("Layout/EmptyLinesAroundAccessModifier", |config| {
        let styles = [
            ("around", Style::Around),
            ("only_before", Style::OnlyBefore),
        ];
        let body = config.for_cop(AROUND_BODY);
        let body = body.get("EnforcedStyle").and_then(Value::as_str);
        let body = body.filter(|_| config.is_enabled(AROUND_BODY));
        Ok(EmptyLinesAroundAccessModifier {
            style: EnforcedStyle::new(config, &styles)?.chosen(),
            blocks_have_empty_lines: body == Some("empty_lines"),
            blocks_have_no_empty_lines: body == Some("no_empty_lines"),
        })
    })
}

struct EmptyLinesAroundAccessModifier {
    style: Style,
    blocks_have_empty_lines: bool,
    blocks_have_no_empty_lines: bool,
}

impl Cop for EmptyLinesAroundAccessModifier {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Class, Kind::Module, Kind::Sclass])
            .sends(&["public", "protected", "private", "module_function"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() != Kind::Send {
            cx.state::<LastModule>().0 = Some(node.id());
            return;
        }
        if !node.is_bare_access_modifier() || node.has_block() {
            return;
        }
        let (first, last) = (node.first_line(), node.last_line());
        if next_in_place(node).is_some_and(|next| next.first_line() == first) {
            return;
        }
        let modifier = Modifier::new(node, (first, last), cx);
        if self.is_expected(&modifier, cx) {
            return;
        }
        let message = self.message(&modifier, cx);
        cx.offense_with_fix(node, message, |fixer, cx| {
            let line = by_whole_lines(cx, node);
            if self.should_insert_before(&modifier, cx) {
                fixer.insert_before(line, "\n");
            }
            if !self.should_insert_after(node) {
                return;
            }
            match self.style {
                Style::Around => {
                    if !modifier.is_next_line_empty(cx) {
                        fixer.insert_after(line, "\n");
                    }
                }
                Style::OnlyBefore => {
                    if self.has_removable_line_after(&modifier, cx) {
                        let next = cx.source().line_span(last + 1).start;
                        fixer.remove(character_at(cx, next));
                    }
                }
            }
        });
    }
}

impl EmptyLinesAroundAccessModifier {
    fn is_expected(&self, modifier: &Modifier<'_>, cx: &Cx<'_>) -> bool {
        match self.style {
            Style::Around => modifier.is_previous_line_empty(cx) && modifier.is_next_line_empty(cx),
            Style::OnlyBefore => {
                // `private()` is no special modifier to RuboCop, which compares the source.
                let is_special = matches!(modifier.node.source(), "private" | "protected");
                !(is_special && self.has_removable_line_after(modifier, cx))
                    && modifier.is_previous_line_empty(cx)
            }
        }
    }

    fn message(&self, modifier: &Modifier<'_>, cx: &Cx<'_>) -> String {
        let name = modifier
            .node
            .loc(Part::Selector)
            .map_or("", |at| cx.text(at));
        let advice = match self.style {
            Style::Around if modifier.opens_body => "Keep a blank line after",
            Style::Around => "Keep a blank line before and after",
            Style::OnlyBefore if self.has_removable_line_after(modifier, cx) => {
                "Remove a blank line after"
            }
            Style::OnlyBefore => "Keep a blank line before",
        };
        format!("{advice} `{name}`.")
    }

    fn has_removable_line_after(&self, modifier: &Modifier<'_>, cx: &Cx<'_>) -> bool {
        let node = modifier.node;
        let next = next_in_place(node);
        if next.is_some_and(Node::is_bare_access_modifier) {
            return false;
        }
        if self.blocks_have_empty_lines && is_inside_block(node) && next.is_none() {
            return false;
        }
        let after = modifier.last_line + 1;
        is_blank(modifier.next_line(cx))
            && (after..=cx.source().code_line_count())
                .any(|line| code_line(cx, line).is_some_and(|line| !is_blank(line)))
    }

    fn should_insert_before(&self, modifier: &Modifier<'_>, cx: &Cx<'_>) -> bool {
        if modifier.is_previous_line_empty(cx) {
            return false;
        }
        let statement = statement_of(modifier.node);
        if !(self.blocks_have_no_empty_lines && is_inside_block(statement)) {
            return true;
        }
        let Some(parent) = statement.parent().filter(|p| p.kind() == Kind::Begin) else {
            return true;
        };
        parent
            .first_child()
            .is_none_or(|first| !first.same_code(statement))
    }

    fn should_insert_after(&self, node: Node<'_>) -> bool {
        let statement = statement_of(node);
        if !(self.blocks_have_no_empty_lines && is_inside_block(statement)) {
            return true;
        }
        let last = statement.parent().and_then(|parent| parent.slots().last());
        !matches!(last, Some(Slot::Node(last)) if last.same_code(statement))
    }
}

/// The class or module that came last, which need not be around the modifier.
#[derive(Default)]
struct LastModule(Option<NodeId>);

struct Modifier<'a> {
    node: Node<'a>,
    first_line: u32,
    last_line: u32,
    /// It is right below the first line of the block or class that came last.
    opens_body: bool,
    /// The last line of that class.
    module_end: Option<u32>,
}

impl<'a> Modifier<'a> {
    fn new(node: Node<'a>, (first_line, last_line): (u32, u32), cx: &mut Cx<'a>) -> Self {
        let module = cx.state::<LastModule>().0;
        let module = module.map(|id| cx.node(id));
        let opening = module.map(|module| match module.kind() {
            Kind::Class => module.parent_class().unwrap_or(module).first_line(),
            Kind::Sclass => module.first_child().unwrap_or(module).first_line(),
            _ => module.first_line(),
        });
        let opens_module = opening.is_some_and(|line| line + 1 == first_line);
        Self {
            node,
            first_line,
            last_line,
            opens_body: opens_module || follows_block_start(node, first_line, cx),
            module_end: module.map(Node::last_line),
        }
    }

    /// Passes over comments.
    fn is_previous_line_empty(&self, cx: &Cx<'_>) -> bool {
        if self.opens_body {
            return true;
        }
        // From the first line, RuboCop's index of the line before is the last line's.
        let before = match self.first_line {
            1 => cx.source().code_line_count(),
            line => line - 1,
        };
        let mut lines = (1..=before).rev().filter_map(|line| code_line(cx, line));
        lines
            .find(|line| !looks_like_comment(line))
            .is_none_or(is_blank)
    }

    fn is_next_line_empty(&self, cx: &Cx<'_>) -> bool {
        self.module_end == Some(self.last_line + 1) || is_blank(self.next_line(cx))
    }

    fn next_line<'s>(&self, cx: &Cx<'s>) -> &'s str {
        // RuboCop fails too on a modifier that ends the file.
        code_line(cx, self.last_line + 1).expect("a line below the modifier")
    }
}

/// The last block that starts before the node does so on the line above, even if it
/// has ended since.
fn follows_block_start(node: Node<'_>, line: u32, cx: &Cx<'_>) -> bool {
    if line == 1 {
        return false;
    }
    let above = cx.source().line_span(line - 1);
    let is_above = |block: Node<'_>| above.contains(block.span().at_start());
    let mut current = node;
    loop {
        if let Some(sibling) = current.left_sibling() {
            if sibling.has_span() && sibling.span().end < above.start {
                return false;
            }
            let blocks = sibling.each_node().filter(|n| n.kind().is_any_block());
            if let Some(last) = blocks.last() {
                return is_above(last);
            }
            current = sibling;
            continue;
        }
        let Some(parent) = current.parent() else {
            return false;
        };
        if parent.kind().is_any_block() {
            return is_above(parent);
        }
        if parent.span().start < above.start {
            return false;
        }
        current = parent;
    }
}

/// `right_sibling`, which is `nil` too if the next child is missing.
fn next_in_place(node: Node<'_>) -> Option<Node<'_>> {
    let next = node.sibling_index()? + 1;
    match node.parent()?.slots().nth(next) {
        Some(Slot::Node(next)) => Some(next),
        _ => None,
    }
}

/// With a modifier, a ternary or parentheses around it.
fn statement_of(mut node: Node<'_>) -> Node<'_> {
    while let Some(parent) = node.parent()
        && wraps_on_the_same_line(parent)
    {
        node = parent;
    }
    node
}

fn wraps_on_the_same_line(parent: Node<'_>) -> bool {
    match parent.kind() {
        Kind::If => parent.is_modifier_form() || parent.is_ternary(),
        Kind::Begin | Kind::Kwbegin => parent.loc(Part::Begin).is_some() && parent.is_single_line(),
        _ => false,
    }
}

fn is_inside_block(node: Node<'_>) -> bool {
    let is_block = |node: Option<Node<'_>>| node.is_some_and(|node| node.kind().is_any_block());
    let parent = node.parent();
    is_block(parent)
        || parent.is_some_and(|parent| parent.kind() == Kind::Begin && is_block(parent.parent()))
}
