//! Adapted from RuboCop's `style/yoda_condition.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::cops::support::recursive_literal::is_literal_throughout;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/YodaCondition", |config| {
        // Whether the constant goes first, and whether only equality counts.
        let styles = [
            ("forbid_for_all_comparison_operators", (false, false)),
            ("forbid_for_equality_operators_only", (false, true)),
            ("require_for_all_comparison_operators", (true, false)),
            ("require_for_equality_operators_only", (true, true)),
        ];
        let (wants_yoda, only_equality) = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(YodaCondition {
            wants_yoda,
            only_equality,
        })
    })
}

struct YodaCondition {
    wants_yoda: bool,
    only_equality: bool,
}

impl Cop for YodaCondition {
    fn interests(&self) -> Interests {
        let equality = Interests::new().sends(&["==", "!="]);
        if self.only_equality {
            return equality;
        }
        equality.sends(&["<", "<=", ">", ">="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(left), Some(right)) = (node.receiver(), node.first_argument()) else {
            return;
        };
        let is_constant = is_constant(right);
        if is_constant != self.wants_yoda
            || self::is_constant(left) == is_constant
            || is_interpolated(left)
            || is_script_check(node, left, right)
        {
            return;
        }
        let message = format!("Reverse the order of the operands `{}`.", node.source());
        cx.offense_with_fix(node, message, |fixer, _| {
            let operator = match node.method_name().unwrap_or_default() {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                ">=" => "<=",
                same => same,
            };
            let (at, left_at, right_at) = (node.span(), left.span(), right.span());
            if is_constant {
                fixer.insert_before(left, format!("{} {operator} ", right.source()));
                fixer.remove(Span::new(left_at.end, at.end));
            } else {
                fixer.remove(Span::new(at.start, right_at.start));
                fixer.insert_after(right, format!(" {operator} {}", left.source()));
            }
        });
    }
}

/// `constant_portion?`
fn is_constant(node: Node<'_>) -> bool {
    node.kind() == Kind::Const || is_literal_throughout(node, Kind::is_literal)
}

fn is_interpolated(node: Node<'_>) -> bool {
    node.kind() == Kind::Dstr || node.kind() == Kind::Regexp && node.has_interpolation()
}

/// `__FILE__ == $0`
fn is_script_check(node: Node<'_>, left: Node<'_>, right: Node<'_>) -> bool {
    left.source() == "__FILE__"
        && matches!(node.method_name(), Some("==" | "!="))
        && right.right_sibling().is_none()
        && right.kind() == Kind::Gvar
        && matches!(right.name(), Some("$0" | "$PROGRAM_NAME"))
}
