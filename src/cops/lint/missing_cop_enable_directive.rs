//! Adapted from RuboCop's `lint/missing_cop_enable_directive.rb` (MIT, Copyright (c)
//! Bozhidar Batsov).

use crate::plugin::{ConfigError, Cop, CopDef, Cx, DisabledLines, Interests, Mode, Value};

pub(crate) fn def() -> CopDef {
    CopDef::new("Lint/MissingCopEnableDirective", |config| {
        let (max, written) = match config.get("MaxRangeSize") {
            Some(Value::Int(max)) => (*max as f64, max.to_string()),
            Some(Value::Float(max)) => (*max, Value::Float(*max).inspect()),
            _ => return Err(ConfigError("MaxRangeSize is not a number".into())),
        };
        Ok(MissingCopEnableDirective { max, written })
    })
}

struct MissingCopEnableDirective {
    max: f64,
    written: String,
}

impl Cop for MissingCopEnableDirective {
    fn interests(&self) -> Interests {
        Interests::new().directives()
    }

    fn on_start<'a>(&self, cx: &mut Cx<'a>) {
        let directives = cx.directives();
        for lines in directives.disabled_lines() {
            let Some(directive) = lines.directive else {
                continue;
            };
            let is_for_statement = matches!(directive.mode, Mode::DisableNext | Mode::Next);
            if is_for_statement || self.is_acceptable(&lines, cx) {
                continue;
            }
            if !directives.is_cop(lines.cop) {
                if directives.may_lack_cops() {
                    cx.hand_over("the cop may be one that only Ruby knows");
                    return;
                }
                continue;
            }
            let names = directive.raw_names();
            let mut departments = names.iter().filter(|name| directives.is_department(name));
            let (name, kind) = if departments.any(|name| lines.cop.starts_with(name)) {
                (
                    lines.cop.split('/').next().unwrap_or_default(),
                    "department",
                )
            } else {
                (lines.cop, "cop")
            };
            let message = if self.max == f64::INFINITY {
                let by = match directive.mode {
                    Mode::Push => "pop",
                    _ => "enable",
                };
                format!("Re-enable {name} {kind} with `# rubocop:{by}` after disabling it.")
            } else {
                let max = &self.written;
                format!("Re-enable {name} {kind} within {max} lines after disabling it.")
            };
            cx.offense(directive.comment, message);
        }
    }
}

impl MissingCopEnableDirective {
    fn is_acceptable(&self, lines: &DisabledLines<'_>, cx: &Cx<'_>) -> bool {
        let Some(first) = lines.first else {
            return true;
        };
        let last = lines.last.map_or(f64::INFINITY, f64::from);
        let directives = cx.directives();
        last - f64::from(first) < self.max + 2.0
            || (lines.last.is_none() && !directives.is_enabled(lines.cop))
    }
}
