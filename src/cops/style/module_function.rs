//! Adapted from RuboCop's `style/module_function.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/ModuleFunction", |config| {
        let styles = [Style::ModuleFunction, Style::ExtendSelf, Style::Forbidden];
        let styles = styles.map(|style| (style.option(), style));
        let style = EnforcedStyle::new(config, &styles)?;
        Ok(ModuleFunction { style })
    })
}

struct ModuleFunction {
    style: EnforcedStyle<Style>,
}

impl Cop for ModuleFunction {
    fn interests(&self) -> Interests {
        Interests::new().kinds(&[Kind::Module])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let Some(body) = node.body() else {
            return;
        };
        let statements = match body.kind() {
            Kind::Begin => body.children().collect(),
            _ => vec![body],
        };
        let style = self.style.chosen();
        let is_private = |it: &Node<'_>| it.is_command("private");
        if style == Style::ModuleFunction && statements.iter().any(is_private) {
            return;
        }
        for statement in statements {
            let is_self = |it: Node<'_>| it.kind() == Kind::SelfRef;
            let (other, better) = if statement.is_command("extend")
                && statement.arguments().count() == 1
                && statement.first_argument().is_some_and(is_self)
            {
                (Style::ExtendSelf, "module_function")
            } else if statement.is_command("module_function") && !statement.has_arguments() {
                (Style::ModuleFunction, "extend self")
            } else {
                continue;
            };
            if style == Style::Forbidden {
                cx.offense(statement, "Do not use `module_function` or `extend self`.");
            } else if style != other {
                let message = format!("Use `{better}` instead of `{}`.", other.name());
                cx.offense_with_fix(statement, message, |fixer, _| {
                    fixer.replace(statement, better);
                });
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    ModuleFunction,
    ExtendSelf,
    Forbidden,
}

impl Style {
    fn option(self) -> &'static str {
        match self {
            Self::ModuleFunction => "module_function",
            Self::ExtendSelf => "extend_self",
            Self::Forbidden => "forbidden",
        }
    }

    /// As it is written in a module.
    fn name(self) -> &'static str {
        match self {
            Self::ExtendSelf => "extend self",
            _ => self.option(),
        }
    }
}
