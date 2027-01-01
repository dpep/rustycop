//! Adapted from RuboCop's `style/single_line_methods.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::alignment::Alignment;
use crate::cops::support::endless_method_body_help::EndlessBody;
use crate::cops::support::ignored_node::{ignore_node, is_part_of_ignored_node};
use crate::cops::support::line_break::{break_line_before, move_comment};
use crate::cops::support::util::{is_space, same_line};
use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Span, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/SingleLineMethods", |config| {
        const ENDLESS: &str = "Style/EndlessMethod";
        let endless = config.for_cop(ENDLESS);
        let style = endless.get("EnforcedStyle").and_then(Value::as_str);
        Ok(SingleLineMethods {
            allows_empty: config.is_on("AllowIfMethodIsEmpty"),
            may_be_endless: config.target_ruby() >= (3, 0)
                && config.is_enabled(ENDLESS)
                && style != Some("disallow"),
            allows_command_in_argument: config.target_ruby() >= (4, 0),
            alignment: Alignment::new(config),
        })
    })
}

struct SingleLineMethods {
    allows_empty: bool,
    may_be_endless: bool,
    allows_command_in_argument: bool,
    alignment: Alignment,
}

impl Cop for SingleLineMethods {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let body = node.body();
        if !node.is_single_line() || node.is_endless() || self.allows_empty && body.is_none() {
            return;
        }
        cx.offense_with_fix(
            node,
            "Avoid single-line method definitions.",
            |fixer, cx| {
                if is_part_of_ignored_node(cx, node) {
                    return;
                }
                if let Some(body) = body.filter(|body| self.can_be_endless(node, *body, cx)) {
                    correct_to_endless(fixer, node, body, cx);
                    ignore_node(cx, node);
                } else {
                    self.correct_to_multiline(fixer, node, cx);
                }
            },
        );
    }
}

impl SingleLineMethods {
    /// `correct_to_endless?`
    fn can_be_endless<'a>(&self, node: Node<'a>, body: Node<'a>, cx: &Cx<'a>) -> bool {
        use Kind::*;
        self.may_be_endless
            && !node.is_assignment_method()
            && !captures_following_code(node, cx)
            && !body.is_any(&[If, While, Until, Return, Break, Next])
            && EndlessBody {
                allows_command_in_argument: self.allows_command_in_argument,
                adds_parentheses: requires_parentheses(body),
            }
            .fits(body)
    }

    fn correct_to_multiline<'a>(&self, fixer: &mut Fixer, node: Node<'a>, cx: &Cx<'a>) {
        let width = self.alignment.width;
        match node.body() {
            Some(body) if body.kind() == Kind::Begin && body.loc(Part::Begin).is_none() => {
                for statement in body.children() {
                    break_line_before(fixer, statement, node, width, cx);
                }
            }
            Some(body) => break_line_before(fixer, body, node, width, cx),
            None => {}
        }
        if let Some(end) = node.loc(Part::End) {
            break_line_before(fixer, end, node, 0, cx);
        }
        move_comment(fixer, node, cx);
    }
}

/// `def a = b` takes along what follows the `end`, as in `def a() b end.c`.
fn captures_following_code<'a>(node: Node<'a>, cx: &Cx<'a>) -> bool {
    use Kind::*;
    let Some(parent) = node.parent() else {
        return false;
    };
    if parent.span().end == node.span().end {
        return captures_following_code(parent, cx);
    }
    parent.first_child().is_some_and(|first| first.is(node))
        && match parent.kind() {
            And | Or => parent.is_logical_operator(),
            If => parent.is_ternary(),
            Rescue => {
                let rescue = parent.resbody_branches().next();
                rescue.is_some_and(|rescue| same_line(cx, node, rescue))
            }
            Send | Csend => parent.receiver().is_some(),
            Irange | Erange => parent.range_begin().is_some(),
            _ => false,
        }
}

fn correct_to_endless<'a>(fixer: &mut Fixer, node: Node<'a>, body: Node<'a>, cx: &Cx<'a>) {
    let (Some(keyword), Some(name), Some(method)) = (
        node.loc(Part::Keyword),
        node.loc(Part::Name),
        node.method_name(),
    ) else {
        return;
    };
    let on = match node.receiver() {
        Some(_) => cx
            .text(Span::new(keyword.end, name.start))
            .trim_start_matches(is_space),
        None => "",
    };
    let args = node.args().filter(|args| args.first_child().is_some());
    let parameters = match args {
        None => "()".to_owned(),
        Some(args) if args.loc(Part::Begin).is_some() => args.source().to_owned(),
        Some(args) => format!("({})", args.source()),
    };
    let body = body_source(body);
    fixer.replace(node, format!("def {on}{method}{parameters} = {body}"));
}

fn body_source(body: Node<'_>) -> String {
    let Some(name) = body.method_name().filter(|_| requires_parentheses(body)) else {
        return body.source().to_owned();
    };
    let arguments: Vec<&str> = body.arguments().map(Node::source).collect();
    let on = body.receiver();
    let on = on.map_or(String::new(), |on| format!("{}.", on.source()));
    format!("{on}{name}({})", arguments.join(", "))
}

fn requires_parentheses(body: Node<'_>) -> bool {
    body.kind() == Kind::Send
        && !body.is_arithmetic_operation()
        && body.has_arguments()
        && !body.is_comparison_method()
}
