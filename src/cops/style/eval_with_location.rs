//! Adapted from RuboCop's `style/eval_with_location.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Literal, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/EvalWithLocation", |_config| Ok(EvalWithLocation))
}

struct EvalWithLocation;

impl Cop for EvalWithLocation {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["eval", "class_eval", "module_eval", "instance_eval"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let is_eval = node.is_method("eval");
        let is_kernel = |it: Node<'_>| it.is_global_const("Kernel");
        if is_eval && !node.receiver().is_none_or(is_kernel) {
            return;
        }
        let code = node.first_argument();
        let Some(code) = code.filter(|it| it.is_any(&[Kind::Str, Kind::Dstr])) else {
            return;
        };
        let Some(last) = node.last_argument() else {
            return;
        };
        let code_line = match code.loc(Part::HeredocBody) {
            Some(body) => cx.line(body.start),
            None => code.first_line(),
        };
        let difference = i64::from(code_line) - i64::from(last.first_line());
        let expected = expected_line(difference);
        let method = node.method_name().unwrap_or_default();
        let missing = match is_eval {
            true => "Pass a binding, `__FILE__`, and `__LINE__` to `eval`.".to_owned(),
            false => format!("Pass `__FILE__` and `__LINE__` to `{method}`."),
        };
        let mut location = node.arguments().skip(if is_eval { 2 } else { 1 });
        let Some(file) = location.next() else {
            if is_eval && node.arguments().count() < 2 {
                cx.offense(node, missing);
                return;
            }
            cx.offense_with_fix(node, missing, |fixer, _| {
                fixer.insert_after(last, format!(", __FILE__, {expected}"));
            });
            return;
        };
        if !(file.kind() == Kind::Str && file.source() == "__FILE__") {
            let message = format!(
                "Incorrect file for `{method}`; use `__FILE__` instead of `{}`.",
                file.source()
            );
            cx.offense_with_fix(file, message, |fixer, _| fixer.replace(file, "__FILE__"));
        }
        if location.next().is_none() {
            cx.offense_with_fix(node, missing, |fixer, _| {
                fixer.insert_after(last, format!(", {expected}"));
            });
            return;
        }
        if is_unknown(last) || is_line(last, difference) {
            return;
        }
        let message = format!(
            "Incorrect line number for `{method}`; use `{expected}` instead of `{}`.",
            last.source()
        );
        cx.offense_with_fix(last, message, |fixer, _| fixer.replace(last, expected));
    }
}

fn expected_line(difference: i64) -> String {
    match difference {
        0 => "__LINE__".to_owned(),
        1.. => format!("__LINE__ + {difference}"),
        _ => format!("__LINE__ - {}", -difference),
    }
}

fn is_unknown(line: Node<'_>) -> bool {
    use Kind::*;
    line.is_any(&[Lvar, Ivar, Gvar, Cvar]) || line.kind() == Send && !line.is_method("+")
}

fn is_line(line: Node<'_>, difference: i64) -> bool {
    let is_keyword = |it: Node<'_>| it.kind() == Kind::Int && it.source() == "__LINE__";
    if difference == 0 {
        return is_keyword(line);
    }
    let sign = if difference > 0 { "+" } else { "-" };
    let is_offset = |it: Node<'_>| it.value() == Some(Literal::Int(difference.abs()));
    let mut arguments = line.arguments();
    let (Some(left), Some(right), None) = (line.receiver(), arguments.next(), arguments.next())
    else {
        return false;
    };
    line.kind() == Kind::Send
        && line.is_method(sign)
        && (is_keyword(left) && is_offset(right) || is_offset(left) && is_keyword(right))
}
