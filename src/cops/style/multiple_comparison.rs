//! Adapted from RuboCop's `style/multiple_comparison.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/MultipleComparison", |config| {
        Ok(MultipleComparison {
            allows_methods: config.is_on("AllowMethodComparison"),
            min: config.minimum("ComparisonsThreshold")?,
        })
    })
}

struct MultipleComparison {
    /// `a == b.c`
    allows_methods: bool,
    min: i64,
}

/// What a chain of `||` compares.
#[derive(Default)]
struct Comparisons<'a> {
    /// The first, and whether there are others.
    variable: Option<Node<'a>>,
    has_more: bool,
    values: Vec<Node<'a>>,
    /// Comparisons with the result of a method.
    skipped: Vec<Node<'a>>,
}

impl Cop for MultipleComparison {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Or])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_part = node.parent().is_some_and(|it| it.kind() == Kind::Or);
        if is_part || !self.has_only_comparisons(node) {
            return;
        }
        let mut found = Comparisons::default();
        self.collect(node, &mut found);
        let Some(variable) = found.variable else {
            return;
        };
        if (found.values.len() as i64) < self.min {
            return;
        }
        let ends = (found.values.first(), found.values.last());
        let (Some(first), Some(last)) = ends else {
            return;
        };
        let comparison = |value: &Node<'a>| value.parent().unwrap_or(*value).span();
        let at = comparison(first).join(comparison(last));
        if found.skipped.iter().any(|it| at.contains(it.span())) {
            return;
        }
        let message = "Avoid comparing a variable with multiple items in a conditional, use \
                       `Array#include?` instead.";
        cx.offense_with_fix(at, message, |fixer, _| {
            let values: Vec<&str> = found.values.iter().map(|it| it.source()).collect();
            let values = values.join(", ");
            fixer.replace(at, format!("[{values}].include?({})", variable.source()));
        });
    }
}

impl MultipleComparison {
    /// `nested_comparison?`
    fn has_only_comparisons(&self, node: Node<'_>) -> bool {
        node.children().all(|side| {
            self.comparison(side).is_some()
                || side.kind() == Kind::Or && self.has_only_comparisons(side)
        })
    }

    /// The variable and what it is compared with.
    fn comparison<'a>(&self, node: Node<'a>) -> Option<(Node<'a>, Node<'a>)> {
        if node.kind() != Kind::Send || !node.is_method("==") {
            return None;
        }
        let (left, right) = (node.receiver()?, node.first_argument()?);
        let is_variable = |it: Node<'_>| it.kind() == Kind::Lvar || it.kind().is_call();
        let (variable, value) = match (is_variable(left), is_variable(right)) {
            _ if right.right_sibling().is_some() => return None,
            (true, _) => (left, right),
            (_, true) => (right, left),
            _ => return None,
        };
        (self.allows_methods || variable.kind() == Kind::Lvar).then_some((variable, value))
    }

    /// `find_offending_var`
    fn collect<'a>(&self, node: Node<'a>, found: &mut Comparisons<'a>) {
        if node.kind() == Kind::Or {
            for side in node.children() {
                self.collect(side, found);
            }
            return;
        }
        let Some((variable, value)) = self.comparison(node) else {
            return;
        };
        if variable.kind() == Kind::Lvar && value.kind() == Kind::Lvar {
            return;
        }
        if self.allows_methods && value.kind().is_call() {
            found.skipped.push(node);
            return;
        }
        let first = *found.variable.get_or_insert(variable);
        found.has_more |= !first.same_code(variable);
        if !found.has_more {
            found.values.push(value);
        }
    }
}
