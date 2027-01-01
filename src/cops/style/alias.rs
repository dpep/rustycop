//! Adapted from RuboCop's `style/alias.rb` (MIT, Copyright (c) Bozhidar Batsov).

use crate::cops::support::configurable_enforced_style::EnforcedStyle;
use crate::plugin::{Cop, CopDef, Cx, Interests, Kind, Node, Part};

pub(crate) fn def() -> CopDef {
    CopDef::new("Style/Alias", |config| {
        let styles = [("prefer_alias", true), ("prefer_alias_method", false)];
        let prefers_keyword = EnforcedStyle::new(config, &styles)?.chosen();
        Ok(Alias { prefers_keyword })
    })
}

struct Alias {
    /// `alias`, and not `alias_method`.
    prefers_keyword: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    /// `self` is what it seems to be.
    Lexical,
    Dynamic,
    InstanceEval,
}

impl Cop for Alias {
    fn interests(&self) -> Interests {
        Interests::new()
            .kinds(&[Kind::Alias])
            .sends(&["alias_method"])
    }

    fn on_node<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        if node.kind() == Kind::Alias {
            self.check_alias(node, cx);
        } else if self.prefers_keyword {
            check_alias_method(node, cx);
        }
    }
}

impl Alias {
    fn check_alias<'a>(&self, node: Node<'a>, cx: &mut Cx<'a>) {
        let (Some(new), Some(old), Some(keyword)) =
            (node.child(0), node.child(1), node.loc(Part::Keyword))
        else {
            return;
        };
        let scope = scope(node);
        if scope == Scope::InstanceEval
            || new.kind() == Kind::Gvar
            || old.kind() == Kind::Gvar
            || node.ancestors().any(|it| it.kind() == Kind::Def)
        {
            return;
        }
        if scope == Scope::Dynamic || !self.prefers_keyword {
            let message = "Use `alias_method` instead of `alias`.";
            cx.offense_with_fix(keyword, message, |fixer, _| {
                let (new, old) = (identifier(new), identifier(old));
                fixer.replace(node, format!("alias_method {new}, {old}"));
            });
            return;
        }
        let word = |it: Node<'a>| it.name().filter(|_| is_symbol_for_word(it));
        let (Some(new_word), Some(old_word)) = (word(new), word(old)) else {
            return;
        };
        if [new, old].iter().any(|it| !it.source().starts_with(':')) {
            return;
        }
        let message = format!(
            "Use `alias {new_word} {old_word}` instead of `alias {} {}`.",
            new.source(),
            old.source()
        );
        cx.offense_with_fix(new.span().join(old.span()), message, |fixer, _| {
            fixer.replace(new, new_word);
            fixer.replace(old, old_word);
        });
    }
}

fn check_alias_method<'a>(node: Node<'a>, cx: &mut Cx<'a>) {
    let names: Vec<Node<'_>> = node.arguments().collect();
    let (&[new, old], None) = (&names[..], node.receiver()) else {
        return;
    };
    let is_used = node.is_argument() || node.parent().is_some_and(Node::is_assignment);
    let are_symbols = new.kind() == Kind::Sym && old.kind() == Kind::Sym;
    if is_used || !are_symbols || scope(node) == Scope::Dynamic {
        return;
    }
    let mut around = node.ancestors();
    let place = match around.find(|it| it.is_any(&[Kind::Class, Kind::Module])) {
        None => "at the top level",
        Some(class) if class.kind() == Kind::Class => "in a class body",
        Some(_) => "in a module body",
    };
    let Some(selector) = node.selector() else {
        return;
    };
    let message = format!("Use `alias` instead of `alias_method` {place}.");
    cx.offense_with_fix(selector, message, |fixer, _| {
        let (new, old) = (identifier(new), identifier(old));
        fixer.replace(node, format!("alias {new} {old}"));
    });
}

/// `scope_type`
fn scope(node: Node<'_>) -> Scope {
    let scopes = node.ancestors().find_map(|it| match it.kind() {
        Kind::Class | Kind::Module => Some(Scope::Lexical),
        Kind::Def | Kind::Defs => Some(Scope::Dynamic),
        kind if kind.is_any_block() => Some(match it.is_method("instance_eval") {
            true => Scope::InstanceEval,
            false => Scope::Dynamic,
        }),
        _ => None,
    });
    scopes.unwrap_or(Scope::Lexical)
}

/// `bareword_symbol?`: it could be written without the `:`, or the quotes.
fn is_symbol_for_word(node: Node<'_>) -> bool {
    let Some(name) = node.name().filter(|_| node.kind() == Kind::Sym) else {
        return false;
    };
    let word = name.strip_suffix(['?', '!', '=']).unwrap_or(name);
    let is_word = word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let is_quoted = [":\"", ":'"].iter().any(|it| node.source().starts_with(it));
    is_word || !is_quoted && !name.starts_with(['@', '$'])
}

fn identifier(node: Node<'_>) -> String {
    match node.name().filter(|_| is_symbol_for_word(node)) {
        Some(name) => format!(":{name}"),
        None => node.source().to_owned(),
    }
}
