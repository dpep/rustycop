//! Adapted from rubocop-performance's `performance/sum.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{
    Cop, CopConfig, CopDef, Cx, Interests, Kind, Literal, Node, Part, Pattern, Span, Value,
};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/Sum", |config: &CopConfig| {
        let is_safe = |option| config.get(option).is_none_or(Value::is_truthy);
        Ok(Sum {
            needs_initial_value: config.is_on("OnlySumOrWithInitialValue"),
            is_safe: is_safe("Safe") && is_safe("SafeAutoCorrect"),
        })
    })
    .min_ruby(2, 4)
}

static PLUS: Pattern = Pattern::new("(call _ _ $_ ? ${(sym :+) (block_pass (sym :+))})");

static MAP: Pattern = Pattern::new(
    "(call {(block $(call _ {:map :collect}) ...) $(call _ {:map :collect} (block_pass _))} _ $_ ?)",
);

static BLOCK: Pattern =
    Pattern::new("(block $(call _ _ $_ ?) (args (arg $_a) (arg $_b)) $(send lvar :+ lvar))");

struct Sum {
    needs_initial_value: bool,
    /// Code without an initial value stays as it is then.
    is_safe: bool,
}

impl Cop for Sum {
    fn interests(&self) -> Interests {
        Interests::new()
            .calls(&["inject", "reduce", "sum"])
            .plain_blocks_of(&["inject", "reduce"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Block {
            return self.check_block(node, cx);
        }
        let array = node.receiver().filter(|it| it.kind() == Kind::Array);
        if array.is_some_and(|it| it.first_child().is_none()) {
            return;
        }
        if node.is_method("sum") {
            check_map(node, cx);
        } else {
            self.check_reduce(node, array.is_some(), cx);
        }
    }
}

impl Sum {
    fn check_reduce<'a>(&self, node: Node<'a>, is_on_array: bool, cx: &mut Cx<'a>) {
        let Some((initial, plus)) = PLUS.captures::<(Vec<Node>, Node)>(node) else {
            return;
        };
        let initial = initial.first().copied();
        if self.needs_initial_value && initial.is_none() {
            return;
        }
        let Some(at) = from_selector(node, node) else {
            return;
        };
        let first = initial.map(|it| format!("{}, ", it.source()));
        let amp = if plus.kind() == Kind::BlockPass {
            "&"
        } else {
            ""
        };
        let name = node.method_name().unwrap_or_default();
        let bad = format!("{name}({}{amp}:+)", first.unwrap_or_default());
        let message = format!("Use `{}` instead of `{bad}`", good_method(initial, None));
        let message = match initial.is_none() && !is_on_array {
            true => format!("{message}, unless calling `{bad}` on an empty array."),
            false => message + ".",
        };
        self.report(at, message, initial, cx);
    }

    fn check_block<'a>(&self, block: Node<'a>, cx: &mut Cx<'a>) {
        let Some((call, initial, sum, item, body)) =
            BLOCK.captures::<(Node, Vec<Node>, &str, &str, Node)>(block)
        else {
            return;
        };
        let added = body.receiver().and_then(Node::name);
        let added = (added, body.first_argument().and_then(Node::name));
        if added != (Some(sum), Some(item)) && added != (Some(item), Some(sum)) {
            return;
        }
        let Some(at) = from_selector(call, block) else {
            return;
        };
        let initial = initial.first().copied();
        let message = format!(
            "Use `{}` instead of `{}{} {{ |{sum}, {item}| {} }}`.",
            good_method(initial, None),
            call.method_name().unwrap_or_default(),
            initial.map_or(String::new(), |it| format!("({})", it.source())),
            body.source()
        );
        self.report(at, message, initial, cx);
    }

    fn report<'a>(&self, at: Span, message: String, initial: Option<Node<'a>>, cx: &mut Cx<'a>) {
        cx.offense_with_fix(at, message, |fixer, _| {
            if initial.is_some() || !self.is_safe {
                fixer.replace(at, good_method(initial, None));
            }
        });
    }
}

/// `handle_sum_map_candidate`
fn check_map<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let Some((map, initial)) = MAP.captures::<(Node, Vec<Node>)>(node) else {
        return;
    };
    let Some(at) = from_selector(map, node).filter(|_| !node.has_block()) else {
        return;
    };
    let initial = initial.first().copied();
    if initial.is_some_and(|it| it.kind() == Kind::BlockPass) {
        return;
    }
    let sum = good_method(initial, None);
    let name = map.method_name().unwrap_or_default();
    let dot = map.loc(Part::Dot);
    let message = format!(
        "Use `{sum} {{ ... }}` instead of `{name} {{ ... }}{}{sum}`.",
        dot.map_or(".", |dot| cx.text(dot))
    );
    cx.offense_with_fix(at, message, |fixer, cx| {
        let Some(receiver) = node.receiver() else {
            return;
        };
        fixer.remove(Span::new(receiver.span().end, node.span().end));
        let start = map.receiver().map_or(map.span().start, |it| it.span().end);
        let pass = map.last_argument();
        let code = good_method(initial, pass.filter(|it| it.kind() == Kind::BlockPass));
        let dot = dot.map_or("", |dot| cx.text(dot));
        fixer.replace(Span::new(start, map.span().end), format!("{dot}{code}"));
    });
}

/// `sum`, with the initial value unless that is the default, and with a block argument.
fn good_method(initial: Option<Node<'_>>, pass: Option<Node<'_>>) -> String {
    let is_zero = |it: &Node<'_>| matches!(it.value(), Some(Literal::Int(0)));
    let initial = initial.filter(|it| !is_zero(it));
    let arguments: Vec<&str> = [initial, pass]
        .into_iter()
        .flatten()
        .map(Node::source)
        .collect();
    match arguments.is_empty() {
        true => "sum".to_owned(),
        false => format!("sum({})", arguments.join(", ")),
    }
}
