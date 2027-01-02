//! Adapted from RuboCop's `naming/block_forwarding.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::util::add_parentheses;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/BlockForwarding", |config| {
        let styles = [("anonymous", true), ("explicit", false)];
        let name = config.get("BlockForwardingName").and_then(Value::as_str);
        Ok(BlockForwarding {
            is_anonymous: EnforcedStyle::new(config, &styles)?.chosen(),
            name: name.unwrap_or("block").to_owned(),
            forwards_in_blocks: config.target_ruby() > (3, 3),
        })
    })
    .min_ruby(3, 1)
}

struct BlockForwarding {
    is_anonymous: bool,
    /// For a block that has to get a name.
    name: String,
    /// `a { b(&) }` is a syntax error before Ruby 3.4.
    forwards_in_blocks: bool,
}

impl Cop for BlockForwarding {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let last = node.last_argument();
        let Some(parameter) = last.filter(|it| it.kind() == Kind::Blockarg) else {
            return;
        };
        let source = parameter.source();
        if parameter.name().is_some() != self.is_anonymous
            || self.is_anonymous && (takes_keywords(node) || uses(node, &source[1..]))
        {
            return;
        }
        let mut forwarded = Vec::new();
        for pass in node.descendants().filter(|it| it.kind() == Kind::BlockPass) {
            let is_in_block = || pass.ancestors().any(|it| it.kind().is_any_block());
            if !self.forwards_in_blocks && is_in_block() {
                return;
            }
            let is_symbol = pass.first_child().is_some_and(|it| it.kind() == Kind::Sym);
            if !is_symbol && pass.source() == source {
                forwarded.push(pass);
            }
        }
        for block in forwarded.into_iter().chain([parameter]) {
            self.report(block, node, cx);
        }
    }
}

impl BlockForwarding {
    fn report<'a>(&self, block: Node<'a>, method: Node<'a>, cx: &mut Cx<'a>) {
        if !self.is_anonymous {
            cx.offense_with_fix(block, "Use explicit block forwarding.", |fixer, _| {
                if !uses(method, &self.name) {
                    fixer.replace(block, format!("&{}", self.name));
                }
            });
            return;
        }
        cx.offense_with_fix(block, "Use anonymous block forwarding.", |fixer, cx| {
            fixer.replace(block, "&");
            if let Some(list) = block.parent().filter(|it| needs_parentheses(*it)) {
                add_parentheses(fixer, list, cx);
            }
        });
    }
}

fn takes_keywords(method: Node<'_>) -> bool {
    let mut parameters = method.arguments();
    parameters.any(|it| it.is_any(&[Kind::Kwarg, Kind::Kwoptarg]))
}

/// `use_block_argument_as_local_variable?`: other than to pass it on
fn uses(method: Node<'_>, name: &str) -> bool {
    let nodes = method.body().into_iter().flat_map(Node::each_node);
    let mut variables = nodes.filter(|it| it.is_any(&[Kind::Lvar, Kind::Lvasgn]));
    variables.any(|it| {
        let is_passed = it.parent().is_some_and(|it| it.kind() == Kind::BlockPass);
        !is_passed && it.name() == Some(name)
    })
}

fn needs_parentheses(list: Node<'_>) -> bool {
    let is_index = list.kind() == Kind::Send
        && (list.is_method("[]") || list.is_method("[]="))
        && list.loc(Part::Dot).is_none();
    !list.loc_is(Part::Begin, "(") && !is_index
}
