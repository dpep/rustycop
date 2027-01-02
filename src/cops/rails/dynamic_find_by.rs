//! Adapted from rubocop-rails' `rails/dynamic_find_by.rb` (MIT, Copyright (c) 2012-26 Bozhidar Batsov).

use crate::cops::support::active_record_helper::inherits_active_record_base;
use crate::plugin::{Cop, CopConfig, CopDef, Cx, Interests, Kind, Node, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Rails/DynamicFindBy", |config| {
        let mut methods = strings(config, "AllowedMethods");
        methods.extend(strings(config, "Whitelist"));
        Ok(DynamicFindBy {
            methods,
            receivers: strings(config, "AllowedReceivers"),
        })
    })
}

fn strings(config: &CopConfig, option: &str) -> Vec<String> {
    let list = config.get(option).map(Value::strings);
    list.into_iter().flatten().map(Into::into).collect()
}

struct DynamicFindBy {
    /// Allowed, as the receivers are.
    methods: Vec<String>,
    receivers: Vec<String>,
}

impl Cop for DynamicFindBy {
    fn interests(&self) -> Interests {
        Interests::new().calls_starting_with("find_by_")
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(method) = node.method_name() else {
            return;
        };
        let Some(columns) = method.strip_prefix("find_by_").filter(|it| !it.is_empty()) else {
            return;
        };
        let (columns, replacement) = match columns.strip_suffix('!') {
            Some(columns) if !columns.is_empty() => (columns, "find_by!"),
            _ => (columns, "find_by"),
        };
        if self.methods.iter().any(|allowed| allowed == method) {
            return;
        }
        let is_model = match node.receiver() {
            Some(on) => self.receivers.iter().all(|allowed| allowed != on.source()),
            None => inherits_active_record_base(node),
        };
        let columns = split(columns);
        let is_ignored = |argument: Node<'_>| argument.is_any(&[Kind::Hash, Kind::Splat]);
        if !is_model
            || node.arguments().count() != columns.len()
            || node.arguments().any(is_ignored)
        {
            return;
        }
        let message = format!("Use `{replacement}` instead of dynamic `{method}`.");
        cx.offense_with_fix(node, message, |fixer, _| {
            let Some(selector) = node.selector() else {
                return;
            };
            fixer.replace(selector, replacement);
            for (argument, column) in node.arguments().zip(&columns) {
                fixer.insert_before(argument, format!("{column}: "));
            }
        });
    }
}

/// Ruby's `split`, which drops empty strings at the end.
fn split(columns: &str) -> Vec<&str> {
    let mut columns: Vec<&str> = columns.split("_and_").collect();
    while columns.last().is_some_and(|last| last.is_empty()) {
        columns.pop();
    }
    columns
}
