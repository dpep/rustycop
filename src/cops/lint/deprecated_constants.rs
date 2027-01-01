//! Adapted from RuboCop's `lint/deprecated_constants.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::plugin::{Cop, CopDef, Cx, Interests, Node, Value};
use std::collections::HashMap;

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/DeprecatedConstants", |config| {
        let target = config.target_ruby();
        let target = f64::from(target.0) + f64::from(target.1) / 10.0;
        let all = config.get("DeprecatedConstants").and_then(Value::as_map);
        let all = all.into_iter().flat_map(|all| all.iter());
        let constants = all.filter_map(|(name, about)| {
            let about = about.as_map()?;
            let text = |key| about.get(key).filter(|value| value.is_truthy());
            let version = text("DeprecatedVersion");
            if version.is_some_and(|version| target < version.to_f()) {
                return None;
            }
            let deprecated = Deprecated {
                alternative: text("Alternative").map(Value::to_string),
                since: version.map(Value::to_string),
            };
            Some((name.to_owned(), deprecated))
        });
        Ok(DeprecatedConstants {
            constants: constants.collect(),
        })
    })
}

struct DeprecatedConstants {
    /// By the name in full, without a `::` at the start.
    constants: HashMap<String, Deprecated>,
}

struct Deprecated {
    alternative: Option<String>,
    since: Option<String>,
}

impl Cop for DeprecatedConstants {
    fn interests(&self) -> Interests {
        let names = self.constants.keys();
        let names = names.filter_map(|name| name.rsplit("::").next());
        Interests::new().consts(&names.collect::<Vec<_>>())
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let bad = node.source();
        let Some(found) = self.constants.get(bad.strip_prefix("::").unwrap_or(bad)) else {
            return;
        };
        let mut message = match &found.alternative {
            Some(good) => format!("Use `{good}` instead of `{bad}`"),
            None => format!("Do not use `{bad}`"),
        };
        if let Some(version) = &found.since {
            message += &format!(", deprecated since Ruby {version}");
        }
        message.push('.');
        cx.offense_with_fix(node, message, |fixer, _| {
            if let Some(good) = &found.alternative {
                fixer.replace(node, good);
            }
        });
    }
}
