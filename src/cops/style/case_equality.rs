//! Adapted from RuboCop's `style/case_equality.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/CaseEquality", |config| {
        Ok(CaseEquality {
            allows_constant: config.is_on("AllowOnConstant"),
            allows_self_class: config.is_on("AllowOnSelfClass"),
            has_cover: config.target_ruby() >= (2, 7),
        })
    })
}

struct CaseEquality {
    allows_constant: bool,
    allows_self_class: bool,
    /// `Range#===` is `cover?`.
    has_cover: bool,
}

impl Cop for CaseEquality {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["==="])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(left), Some(right)) = (node.receiver(), node.first_argument()) else {
            return;
        };
        let is_allowed = match left.kind() {
            Kind::Regexp => true,
            Kind::Const => self.allows_constant || !is_module_name(left),
            _ => self.allows_self_class && is_self_class(left),
        };
        let Some(selector) = node.selector().filter(|_| !is_allowed) else {
            return;
        };
        if right.right_sibling().is_some() {
            return;
        }
        let message = "Avoid the use of the case equality operator `===`.";
        cx.offense_with_fix(selector, message, |fixer, _| {
            if let Some(code) = self.replacement(left, right) {
                fixer.replace(node, code);
            }
        });
    }
}

impl CaseEquality {
    fn replacement(&self, left: Node<'_>, right: Node<'_>) -> Option<String> {
        use Kind::*;
        match left.kind() {
            Begin => {
                let range = left
                    .first_child()
                    .filter(|it| it.is_any(&[Irange, Erange]))?;
                let is_number = |it: Node<'_>| it.is_any(&[Int, Float, Rational, Complex]);
                let method = match self.has_cover && !range.children().all(is_number) {
                    true => "cover?",
                    false => "include?",
                };
                Some(format!("{}.{method}({})", left.source(), right.source()))
            }
            Const => Some(is_a(left, right)),
            _ => is_self_class(left).then(|| is_a(left, right)),
        }
    }
}

/// `module_name?`: a constant that isn't all in capitals.
fn is_module_name(constant: Node<'_>) -> bool {
    let name = constant.name();
    name.is_some_and(|name| name.chars().any(char::is_lowercase))
}

/// `self.class`
fn is_self_class(node: Node<'_>) -> bool {
    node.kind() == Kind::Send
        && node.is_method("class")
        && !node.has_arguments()
        && node.receiver().is_some_and(|it| it.kind() == Kind::SelfRef)
}

fn is_a(class: Node<'_>, object: Node<'_>) -> String {
    use Kind::*;
    let needs_parentheses = object.is_any(&[And, Or, If, Irange, Erange])
        || object.is_assignment()
        || object.kind() == Send && object.is_operator_method();
    let (object, class) = (object.source(), class.source());
    if needs_parentheses {
        format!("({object}).is_a?({class})")
    } else {
        format!("{object}.is_a?({class})")
    }
}
