//! Adapted from RuboCop's `lint/useless_setter_call.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};
use std::collections::HashMap;

const ASSIGNMENTS: [Kind; 4] = [Kind::Lvasgn, Kind::Ivasgn, Kind::Cvasgn, Kind::Gvasgn];
const VARIABLES: [Kind; 4] = [Kind::Lvar, Kind::Ivar, Kind::Cvar, Kind::Gvar];

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/UselessSetterCall", |_config| Ok(UselessSetterCall))
}

struct UselessSetterCall;

impl Cop for UselessSetterCall {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body() else {
            return;
        };
        let last = match body.kind() {
            Kind::Begin => body.children().last(),
            _ => Some(body),
        };
        let Some(last) = last.filter(|it| it.kind() == Kind::Send && it.is_setter_method()) else {
            return;
        };
        let Some(variable) = last.receiver().filter(|it| it.kind() == Kind::Lvar) else {
            return;
        };
        let is_initialize = node.kind() == Kind::Def && node.is_method("initialize");
        if is_initialize || node.is_assignment_method() {
            return;
        }
        let name = variable.name().unwrap_or_default();
        let mut locals = Locals::default();
        locals.scan(body);
        if !locals.is_local(name) {
            return;
        }
        let message = format!("Useless setter call to local variable `{name}`.");
        cx.offense_with_fix(variable, message, |fixer, cx| {
            let indent = " ".repeat(cx.column(last.span().start) as usize);
            fixer.insert_after(last, format!("\n{indent}{name}"));
        });
    }
}

/// Whether each variable has an object that the method made: `MethodVariableTracker`.
#[derive(Default)]
struct Locals<'a>(HashMap<&'a str, bool>);

impl<'a> Locals<'a> {
    fn is_local(&self, name: &str) -> bool {
        self.0.get(name).copied().unwrap_or(false)
    }

    fn scan(&mut self, node: Node<'a>) {
        let to_variable = |node: Node<'a>| node.lhs().filter(|lhs| lhs.is_any(&ASSIGNMENTS));
        match node.kind() {
            Kind::Masgn => {
                self.assign_several(node);
                return;
            }
            Kind::OrAsgn | Kind::AndAsgn => {
                if let Some(variable) = to_variable(node) {
                    self.assign(variable, node.rhs());
                    return;
                }
            }
            Kind::OpAsgn => {
                if let Some(variable) = to_variable(node) {
                    self.set(variable, true);
                    return;
                }
            }
            kind if ASSIGNMENTS.contains(&kind) => {
                if let Some(value) = node.rhs() {
                    self.assign(node, Some(value));
                }
            }
            _ => {}
        }
        for child in node.children() {
            self.scan(child);
        }
    }

    fn assign_several(&mut self, node: Node<'a>) {
        let values = node.rhs().filter(|rhs| rhs.kind() == Kind::Array);
        for (place, variable) in node.lhs().into_iter().flat_map(Node::children).enumerate() {
            if !variable.is_any(&ASSIGNMENTS) {
                continue;
            }
            match values.and_then(|values| values.child(place)) {
                Some(value) => self.assign(variable, Some(value)),
                None => self.set(variable, true),
            }
        }
    }

    fn assign(&mut self, variable: Node<'a>, value: Option<Node<'a>>) {
        let is_local = value.is_some_and(|value| {
            if value.is_any(&VARIABLES) {
                self.is_local(value.name().unwrap_or_default())
            } else {
                value.is_literal() || value.kind() == Kind::Send && value.is_method("new")
            }
        });
        self.set(variable, is_local);
    }

    fn set(&mut self, variable: Node<'a>, is_local: bool) {
        self.0.insert(variable.name().unwrap_or_default(), is_local);
    }
}
