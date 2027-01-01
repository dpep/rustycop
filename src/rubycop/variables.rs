//! What a cop that joins RuboCop's `VariableForce` gets, out of `crate::scopes`.

use super::methods::{Args, Method};
use super::run::{Flow, Run};
use super::value::{Dict, Value};
use crate::scopes::{Assignment, Reference, Scope, Variable};
use std::rc::Rc;

/// The hook for a cop that joins. The others are called before all is known.
pub(super) const HOOK: &str = "after_leaving_scope";
pub(super) const OTHER_HOOKS: [&str; 5] = [
    "before_entering_scope",
    "after_entering_scope",
    "before_leaving_scope",
    "before_declaring_variable",
    "after_declaring_variable",
];

#[derive(Clone, Copy)]
pub(super) enum Part<'r> {
    Scope(Scope<'r>),
    Variable(Variable<'r>),
    Assignment(Assignment<'r>),
    Reference(Reference<'r>),
}

impl Part<'_> {
    /// Questions that nodes have as well.
    pub(super) fn ask(&self, name: &str) -> Option<bool> {
        match (self, name) {
            (Part::Variable(variable), "argument?") => Some(variable.is_argument()),
            _ => None,
        }
    }
}

impl<'r> Value<'r> {
    pub(super) fn part(part: Part<'r>) -> Self {
        Value::Part(Rc::new(part))
    }
}

impl<'r> Run<'r, '_, '_> {
    /// What the cop's hook gets for the scope that ends as number `n`.
    pub(super) fn ended_scope(&self, n: usize) -> Vec<Value<'r>> {
        let scope = self.ast.and_then(|ast| crate::scopes::scopes(ast).nth(n));
        let scope = scope.map_or(Value::Nil, |scope| Value::part(Part::Scope(scope)));
        vec![scope, Value::Opaque("the table of variables")]
    }

    pub(super) fn of_part(
        &self,
        method: Method,
        part: &Part<'r>,
        x: &Args<'_, 'r>,
    ) -> Flow<'r, Option<Value<'r>>> {
        if !x.is_bare() {
            return Ok(None);
        }
        let all = |parts: Vec<Part<'r>>| Value::array(parts.into_iter().map(Value::part));
        Ok(Some(match (part, method) {
            (Part::Scope(scope), Method::ScopedNode) => Value::Node(scope.node()),
            (Part::Scope(scope), Method::Variables) => {
                let pair = |variable: Variable<'r>| {
                    let name = Value::sym(variable.name());
                    (name, Value::part(Part::Variable(variable)))
                };
                Value::Hash(Dict::new(scope.variables().map(pair).collect()))
            }
            (Part::Variable(variable), Method::Name) => Value::sym(variable.name()),
            (Part::Variable(variable), Method::DeclarationNode) => {
                Value::Node(variable.declaration())
            }
            (Part::Variable(variable), Method::Scope) => Value::part(Part::Scope(variable.scope())),
            (Part::Variable(variable), Method::Assignments) => {
                all(variable.assignments().map(Part::Assignment).collect())
            }
            (Part::Variable(variable), Method::References) => {
                all(variable.references().map(Part::Reference).collect())
            }
            (Part::Variable(variable), Method::IsReferenced) => {
                Value::Bool(variable.is_referenced())
            }
            (Part::Variable(variable), Method::IsUsed) => Value::Bool(variable.is_used()),
            (Part::Variable(variable), Method::IsCapturedByBlock) => {
                Value::Bool(variable.is_captured_by_block())
            }
            (Part::Assignment(assignment), Method::ScopedNode) => Value::Node(assignment.node()),
            (Part::Assignment(assignment), Method::Variable) => {
                Value::part(Part::Variable(assignment.variable()))
            }
            (Part::Assignment(assignment), Method::References) => {
                if assignment.has_repeated_references() {
                    return self.escape(x.call.at, "a loop that reads a variable in several ways");
                }
                Value::array(assignment.references().map(Value::Node))
            }
            (Part::Assignment(assignment), Method::IsReferenced) => {
                Value::Bool(assignment.is_referenced())
            }
            (Part::Assignment(assignment), Method::IsReassigned) => {
                Value::Bool(assignment.is_reassigned())
            }
            (Part::Assignment(assignment), Method::IsUsed) => Value::Bool(assignment.is_used()),
            (Part::Reference(reference), Method::ScopedNode) => Value::Node(reference.node()),
            (Part::Reference(reference), Method::IsExplicit) => {
                Value::Bool(reference.is_explicit())
            }
            _ => return Ok(None),
        }))
    }
}
