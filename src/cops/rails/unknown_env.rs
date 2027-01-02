//! Adapted from rubocop-rails' `rails/unknown_env.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::name_similarity::KnownNames;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Rails/UnknownEnv", |config| {
        let environments = config.get("Environments").map(Value::strings);
        Ok(UnknownEnv {
            environments: environments.into_iter().flatten().map(Into::into).collect(),
            has_local: config.target_rails() >= 7.1,
        })
    })
}

struct UnknownEnv {
    environments: Vec<String>,
    /// `Rails.env.local?` is for development and test.
    has_local: bool,
}

impl Cop for UnknownEnv {
    fn interests(&self) -> Interests {
        Interests::new().sends(&["env"])
    }

    fn on_node<'a>(&self, env: Node<'a>, cx: &mut Cx<'a>) {
        let is_rails = |on: Node<'_>| on.is_global_const("Rails");
        if env.has_arguments() || !env.receiver().is_some_and(is_rails) {
            return;
        }
        let Some(parent) = env.parent() else {
            return;
        };
        match parent.kind() {
            Kind::Send => self.check_call(env, parent, cx),
            Kind::Case if parent.condition().is_some_and(|it| it.is(env)) => {
                for condition in parent.when_branches().flat_map(Node::conditions) {
                    self.check_name(condition, cx);
                }
            }
            _ => {}
        }
    }
}

impl UnknownEnv {
    fn check_call<'a>(&self, env: Node<'a>, call: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(receiver), Some(method)) = (call.receiver(), call.method_name()) else {
            return;
        };
        if matches!(method, "==" | "===" | "!=") {
            let mut arguments = call.arguments();
            if let (Some(argument), None) = (arguments.next(), arguments.next()) {
                let other = if receiver.is(env) { argument } else { receiver };
                self.check_name(other, cx);
            }
            return;
        }
        let Some(name) = method.strip_suffix('?').filter(|_| receiver.is(env)) else {
            return;
        };
        if call.has_arguments() || self.is_known(name) || self.has_local && name == "local" {
            return;
        }
        if let Some(selector) = call.selector() {
            cx.offense(selector, self.message(name));
        }
    }

    fn check_name<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() != Kind::Str {
            return;
        }
        let Some(name) = node.str_value() else {
            return cx.hand_over("the name of an environment isn't UTF-8");
        };
        if !self.is_known(name) {
            cx.offense(node, self.message(name.strip_suffix('?').unwrap_or(name)));
        }
    }

    fn is_known(&self, name: &str) -> bool {
        self.environments.iter().any(|known| known == name)
    }

    fn message(&self, name: &str) -> String {
        let known = KnownNames::new(self.environments.iter().map(String::as_str));
        let similar = known.like(name).collect::<Vec<_>>().join(", ");
        match similar.is_empty() {
            true => format!("Unknown environment `{name}`."),
            false => format!("Unknown environment `{name}`. Did you mean `{similar}`?"),
        }
    }
}
