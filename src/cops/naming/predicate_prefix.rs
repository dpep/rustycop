//! Adapted from RuboCop's `naming/predicate_prefix.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::allowed_methods::AllowedMethods;
use crate::plugin::{ConfigError, Cop, CopDef, Cx, Interests, Kind, Node, Part, RubyRegex, Span};

pub(crate) fn def() -> CopDef {
    CopDef::new("Naming/PredicatePrefix", |config| {
        let prefixes = config.names("NamePrefix");
        let forbidden = config.names("ForbiddenPrefixes");
        if let Some(prefix) = forbidden.iter().find(|prefix| !prefixes.contains(prefix)) {
            return Err(ConfigError(format!(
                "The `Naming/PredicatePrefix` cop is misconfigured. Prefix {prefix} must be \
                 included in NamePrefix because it is included in ForbiddenPrefixes."
            )));
        }
        let prefixes = prefixes.into_iter().map(|text| {
            let pattern = RubyRegex::new(&format!("^{text}[^0-9]")).map_err(ConfigError)?;
            Ok(Prefix {
                is_forbidden: forbidden.contains(&text),
                pattern,
                text,
            })
        });
        Ok(PredicatePrefix {
            prefixes: prefixes.collect::<Result<_, ConfigError>>()?,
            allowed: AllowedMethods::new(config),
            macros: config.names("MethodDefinitionMacros"),
            needs_sig: config.is_on("UseSorbetSigs"),
        })
    })
}

struct PredicatePrefix {
    prefixes: Vec<Prefix>,
    allowed: AllowedMethods,
    macros: Vec<String>,
    /// Only methods that a Sorbet signature calls predicates.
    needs_sig: bool,
}

struct Prefix {
    text: String,
    pattern: RubyRegex,
    is_forbidden: bool,
}

impl Cop for PredicatePrefix {
    fn interests(&self) -> Interests {
        Interests::new().kinds(Kind::ANY_DEF).sends(&self.macros)
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Send {
            let name = node
                .first_argument()
                .filter(|name| name.kind() == Kind::Sym);
            if let Some(name) = name.filter(|_| node.receiver().is_none()) {
                self.check(name.name().unwrap_or_default(), name.span(), None, cx);
            }
        } else if let Some(name) = node.name()
            && self.prefixes.iter().any(|it| name.starts_with(&it.text))
            && let Some(at) = node.loc(Part::Name)
        {
            self.check(name, at, Some(node), cx);
        }
    }
}

impl PredicatePrefix {
    fn check<'a>(&self, name: &str, at: Span, method: Option<Node<'a>>, cx: &mut Cx<'a>) {
        for prefix in &self.prefixes {
            let Some(rest) = name.strip_prefix(&prefix.text) else {
                continue;
            };
            let mut expected = if prefix.is_forbidden { rest } else { name }.to_owned();
            if !name.ends_with('?') {
                expected.push('?');
            }
            if expected == name
                || name.ends_with('=')
                || self.allowed.allow(name)
                || !prefix.pattern.is_match(name)
                || self.needs_sig && !method.is_none_or(returns_boolean)
            {
                continue;
            }
            cx.offense(at, format!("Rename `{name}` to `{expected}`."));
        }
    }
}

/// `sig { returns(T::Boolean) }` is before it.
fn returns_boolean(method: Node<'_>) -> bool {
    let Some(block) = method.left_sibling().filter(|it| it.kind() == Kind::Block) else {
        return false;
    };
    let is_sig = |call: Node<'_>| {
        call.kind() == Kind::Send && call.is_command("sig") && !call.has_arguments()
    };
    let is_boolean = |body: Node<'_>| {
        body.kind() == Kind::Send
            && body.is_method("returns")
            && body.arguments().count() == 1
            && body
                .first_argument()
                .is_some_and(|it| it.source() == "T::Boolean")
    };
    block.send_node().is_some_and(is_sig) && block.body().is_some_and(is_boolean)
}
