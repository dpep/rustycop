//! Adapted from RuboCop's `naming/rescued_exceptions_variable_name.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::plugin::{Cop, CopDef, Cx, Fixer, Interests, Kind, Node, Part, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/RescuedExceptionsVariableName", |config| {
        let preferred = config.get("PreferredName").and_then(Value::as_str);
        Ok(RescuedExceptionsVariableName {
            preferred: preferred.unwrap_or("e").to_owned(),
        })
    })
}

struct RescuedExceptionsVariableName {
    preferred: String,
}

impl Cop for RescuedExceptionsVariableName {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Resbody])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        use Kind::*;
        let variable = node.exception_variable();
        let variable = variable.filter(|it| it.is_any(&[Lvasgn, Ivasgn, Cvasgn, Gvasgn, Casgn]));
        let Some((variable, name)) = variable.and_then(|it| Some((it, it.name()?))) else {
            return;
        };
        let has_preferred =
            |it: Node<'_>| it.kind() == Lvar && it.name() == Some(self.preferred.as_str());
        let preferred = match name.starts_with('_') {
            true => format!("_{}", self.preferred),
            false => self.preferred.clone(),
        };
        if preferred == name
            || node.ancestors().any(|it| it.kind() == Resbody)
            || node.descendants().any(has_preferred)
        {
            return;
        }
        let message = format!("Use `{preferred}` instead of `{name}`.");
        cx.offense_with_fix(variable, message, |fixer, _| {
            let mut around = node.ancestors().skip(1);
            let begin = around.find(|it| it.kind() == Kwbegin);
            let parent = begin.and_then(Node::parent);
            if parent.is_some_and(|parent| parent.kind().is_call()) {
                return;
            }
            fixer.replace(variable, preferred.as_str());
            let renaming = Renaming {
                from: name,
                to: &preferred,
            };
            // After a `begin` with an `end`, the variable is still there.
            let after = begin.into_iter().flat_map(Node::right_siblings);
            for scope in node.body().into_iter().chain(after) {
                if renaming.rename(fixer, Some(scope)) {
                    break;
                }
            }
        });
    }
}

struct Renaming<'n> {
    from: &'n str,
    to: &'n str,
}

impl Renaming<'_> {
    /// `correct_node`: returns whether the variable is assigned to, after which it is
    /// about something else.
    fn rename(&self, fixer: &mut Fixer, scope: Option<Node<'_>>) -> bool {
        for node in scope.into_iter().flat_map(Node::each_node) {
            match node.kind() {
                Kind::Lvar if node.name() == Some(self.from) => {
                    let pair = node.parent().filter(|pair| pair.is_value_omission());
                    match pair.and_then(|pair| pair.loc(Part::Operator)) {
                        Some(colon) => fixer.replace(colon, format!(": {}", self.to)),
                        None => fixer.replace(node, self.to),
                    }
                }
                Kind::Lvasgn | Kind::Masgn if self.is_assigned(node) => {
                    self.rename(fixer, node.rhs());
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn is_assigned(&self, node: Node<'_>) -> bool {
        let is_it = |it: Node<'_>| it.kind() == Kind::Lvasgn && it.name() == Some(self.from);
        match node.kind() {
            Kind::Masgn => node.descendants().any(is_it),
            _ => is_it(node),
        }
    }
}
