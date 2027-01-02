//! Adapted from rubocop-performance's `performance/flat_map.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::range_help::from_selector;
use crate::plugin::{Cop, CopDef, Cx, Interests, Literal, Node, Pattern, Slot, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Performance/FlatMap", |config| {
        Ok(FlatMap {
            covers_all_levels: config.is_on("EnabledForFlattenWithoutParams"),
        })
    })
}

static MAP: Pattern = Pattern::new(
    "{(block $(call _ {:collect :map}) ...) $(call _ {:collect :map} (block_pass _))}",
);

struct FlatMap {
    covers_all_levels: bool,
}

impl Cop for FlatMap {
    fn interests(&self) -> Interests {
        Interests::new().calls(&["flatten", "flatten!"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let levels = node.first_argument().and_then(|it| it.slots().next());
        let is_one = match levels {
            None | Some(Slot::Nil) => false,
            Some(Slot::Value(Literal::Int(1))) => true,
            Some(Slot::Value(Literal::Float(1.0))) => true,
            Some(Slot::Value(Literal::Rational(levels))) => {
                let number = levels.trim_end_matches('r').replace('_', "");
                match number.parse::<f64>() {
                    Ok(1.0) => true,
                    Ok(_) => return,
                    Err(_) => return cx.hand_over("a rational number that isn't decimal"),
                }
            }
            _ => return,
        };
        if !is_one && !self.covers_all_levels {
            return;
        }
        let Some(receiver) = node.receiver() else {
            return;
        };
        let Some(map) = MAP.captures::<Node>(receiver) else {
            return;
        };
        let (Some(at), Some(selector)) = (from_selector(map, node), map.selector()) else {
            return;
        };
        let (first, flatten) = (map.method_name(), node.method_name());
        let message = format!(
            "Use `flat_map` instead of `{}...{}`.{}",
            first.unwrap_or_default(),
            flatten.unwrap_or_default(),
            match is_one {
                true => "",
                false =>
                    " Beware, `flat_map` only flattens 1 level and `flatten` can be used to flatten multiple levels.",
            }
        );
        cx.offense_with_fix(at, message, |fixer, _| {
            if is_one {
                fixer.remove(Span::new(receiver.span().end, node.span().end));
                fixer.replace(selector, "flat_map");
            }
        });
    }
}
