//! Adapted from RuboCop's `naming/variable_number.rb` (MIT, Copyright (c) Bozhidar
//! Batsov).

use crate::cops::support::configurable_formatting::{NUMBERING, NameFormat};
use crate::cops::support::identifiers::Identifiers;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/VariableNumber", |config| {
        Ok(VariableNumber {
            format: NameFormat::new(config, &NUMBERING)?,
            allowed: Identifiers::allowed(config),
            checks_methods: config.is_on("CheckMethodNames"),
            checks_symbols: config.is_on("CheckSymbols"),
        })
    })
}

struct VariableNumber {
    format: NameFormat,
    allowed: Identifiers,
    checks_methods: bool,
    checks_symbols: bool,
}

impl Cop for VariableNumber {
    fn interests(&self) -> Interests {
        use Kind::*;
        let mut kinds = vec![Arg, Lvasgn, Ivasgn, Cvasgn, Gvasgn];
        if self.checks_methods {
            kinds.extend([Def, Defs]);
        }
        if self.checks_symbols {
            kinds.push(Sym);
        }
        Interests::new().kinds(&kinds)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let what = || match node.kind() {
            Kind::Def | Kind::Defs => "method name",
            Kind::Sym => "symbol",
            _ => "variable",
        };
        let Some(name) = node.name().filter(|name| !name.is_empty()) else {
            return;
        };
        if self.allowed.has(name) {
            return;
        }
        let at = || node.loc(Part::Name).unwrap_or(node.span());
        let message = |style: &str| format!("Use {style} for {} numbers.", what()).into();
        self.format.check(node, name, at, message, cx);
    }
}
