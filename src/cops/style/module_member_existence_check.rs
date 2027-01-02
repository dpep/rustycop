//! Adapted from RuboCop's `style/module_member_existence_check.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ModuleMemberExistenceCheck", |_| {
        Ok(ModuleMemberExistenceCheck)
    })
}

struct ModuleMemberExistenceCheck;

impl Cop for ModuleMemberExistenceCheck {
    fn interests(&self) -> Interests {
        Interests::new().calls(&[
            "class_variables",
            "instance_methods",
            "private_instance_methods",
            "protected_instance_methods",
            "public_instance_methods",
        ])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let check = node.parent().filter(|it| is_member_check(*it));
        let Some(check) = check.filter(|it| has_simple_argument(node) && has_simple_argument(*it))
        else {
            return;
        };
        let predicate = node.method_name().and_then(predicate);
        let (Some(member), Some(name), Some(predicate)) =
            (check.first_argument(), node.selector(), predicate)
        else {
            return;
        };
        // Whether to look at ancestors too, which is the default.
        let inherit = node
            .first_argument()
            .filter(|it| it.kind() != Kind::True && predicate != "class_variable_defined?");
        let replacement = match inherit {
            Some(inherit) => format!("{predicate}({}, {})", member.source(), inherit.source()),
            None => format!("{predicate}({})", member.source()),
        };
        let at = name.to(check.span());
        cx.offense_with_fix(at, format!("Use `{replacement}` instead."), |fixer, _| {
            fixer.replace(at, replacement);
        });
    }
}

fn predicate(method: &str) -> Option<&'static str> {
    Some(match method {
        "class_variables" => "class_variable_defined?",
        "instance_methods" => "method_defined?",
        "private_instance_methods" => "private_method_defined?",
        "protected_instance_methods" => "protected_method_defined?",
        "public_instance_methods" => "public_method_defined?",
        _ => return None,
    })
}

/// `module_member_inclusion?`: `a.instance_methods.include?(name)`
fn is_member_check(check: Node<'_>) -> bool {
    let lists_members = |it: Node<'_>| {
        let max = if it.is_method("class_variables") {
            0
        } else {
            1
        };
        it.kind().is_call()
            && it.method_name().and_then(predicate).is_some()
            && it.arguments().count() <= max
    };
    check.kind().is_call()
        && (check.is_method("include?") || check.is_method("member?"))
        && check.arguments().count() == 1
        && check.receiver().is_some_and(lists_members)
}

fn has_simple_argument(call: Node<'_>) -> bool {
    let first = call.first_argument();
    !call.has_splat_argument()
        && !call.has_block_argument()
        && !first.is_some_and(|it| it.kind() == Kind::Hash)
}
